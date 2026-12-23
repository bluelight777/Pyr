//! Windows' own decoders (Media Foundation), for films in a conversation.
//!
//! Pictures are decoded on the graphics card where it can (as Windows' own player does it), and come back
//! to be shown as every other video in Pyr is. H.264 comes with Windows; HEVC (phones' films), AV1 and VP9
//! do on most PCs, and where they don't, the film says it can't be played here. Nothing's asked for of
//! anyone's: a decoder is there or it isn't.
//!
//! A decoder's made, used and let go on one thread (the one that decodes the film).

use std::mem::ManuallyDrop;

use anyhow::{Context, Result, anyhow, bail};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D10::ID3D10Multithread;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree};
use windows::core::{GUID, Interface, PWSTR};

use super::mp4::{Codec, Track};
use super::video::{Into, LATER, Picture};

fn started() -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_FULL).context("Media Foundation didn't start")
    }
}

/// Windows' decoders of this, best first.
fn decoders(category: GUID, major: GUID, sub: GUID) -> Result<Vec<IMFActivate>> {
    unsafe {
        let input = MFT_REGISTER_TYPE_INFO { guidMajorType: major, guidSubtype: sub };
        let flags = MFT_ENUM_FLAG(MFT_ENUM_FLAG_SYNCMFT.0 | MFT_ENUM_FLAG_LOCALMFT.0 | MFT_ENUM_FLAG_SORTANDFILTER.0);
        let mut list: *mut Option<IMFActivate> = std::ptr::null_mut();
        let mut count = 0u32;
        MFTEnumEx(category, flags, Some(&input), None, &mut list, &mut count)?;
        let mut out = Vec::new();
        if !list.is_null() {
            for i in 0..count as usize {
                out.extend(std::ptr::read(list.add(i)));
            }
            CoTaskMemFree(Some(list as *const _));
        }
        Ok(out)
    }
}

fn friendly(a: &IMFActivate) -> String {
    unsafe {
        let (mut p, mut len) = (PWSTR::null(), 0u32);
        if a.GetAllocatedString(&MFT_FRIENDLY_NAME_Attribute, &mut p, &mut len).is_err() || p.is_null() {
            return "a decoder".into();
        }
        let name = String::from_utf16_lossy(std::slice::from_raw_parts(p.0, len as usize));
        CoTaskMemFree(Some(p.0 as *const _));
        name
    }
}

/// A piece, for a decoder.
fn sample(piece: &[u8], when: i64, key: bool) -> Result<IMFSample> {
    unsafe {
        let b = MFCreateMemoryBuffer(piece.len() as u32)?;
        let mut p = std::ptr::null_mut();
        b.Lock(&mut p, None, None)?;
        std::ptr::copy_nonoverlapping(piece.as_ptr(), p, piece.len());
        b.Unlock()?;
        b.SetCurrentLength(piece.len() as u32)?;
        let s = MFCreateSample()?;
        s.AddBuffer(&b)?;
        s.SetSampleTime((when + LATER) * 10)?;
        if key {
            s.SetUINT32(&MFSampleExtension_CleanPoint, 1)?;
        }
        Ok(s)
    }
}

/// What a decoder gives back next.
enum Next {
    Made(IMFSample),
    /// It makes something else from here on (another size): it's to be asked how again.
    Changed,
    /// It needs more first.
    Hungry,
}

fn next(t: &IMFTransform, out_id: u32, provides: bool, room: (u32, u32)) -> Result<Next> {
    unsafe {
        let sample = if provides {
            None
        } else {
            let s = MFCreateSample()?;
            s.AddBuffer(&MFCreateAlignedMemoryBuffer(room.0.max(1), room.1.saturating_sub(1))?)?;
            Some(s)
        };
        let mut out = [MFT_OUTPUT_DATA_BUFFER { dwStreamID: out_id, pSample: ManuallyDrop::new(sample), dwStatus: 0, pEvents: ManuallyDrop::new(None) }];
        let mut status = 0u32;
        let r = t.ProcessOutput(0, &mut out, &mut status);
        let sample = ManuallyDrop::take(&mut out[0].pSample);
        drop(ManuallyDrop::take(&mut out[0].pEvents));
        match r {
            Ok(()) => Ok(sample.map_or(Next::Hungry, Next::Made)),
            Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => Ok(Next::Hungry),
            Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => Ok(Next::Changed),
            Err(e) => Err(anyhow::Error::from(e).context("it couldn't be decoded")),
        }
    }
}

// ------------------------------------------------------------------ pictures

pub struct Pictures {
    t: IMFTransform,
    card: Option<Card>,
    ids: (u32, u32),
    made: Made,
    name: String,
}

/// The graphics card it's decoded on.
struct Card {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    _manager: IMFDXGIDeviceManager,
    /// What a picture's read back through: (it, how big, how it's laid out).
    back: Option<(ID3D11Texture2D, u32, u32, DXGI_FORMAT)>,
}

/// What comes out of a decoder: how it's stored, and which part of that's the picture.
#[derive(Clone, Copy, Default)]
struct Made {
    /// As it's stored: how many rows (its colors come after them), and bytes to a row.
    rows: u32,
    stride: u32,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    /// Two bytes a pixel (10 bits).
    deep: bool,
    provides: bool,
    room: (u32, u32),
}

impl Card {
    fn new() -> Result<Card> {
        unsafe {
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
            let device: ID3D11Device = device.ok_or_else(|| anyhow!("no graphics device"))?;
            let context = context.ok_or_else(|| anyhow!("no graphics context"))?;
            // (The decoder works on it from threads of its own.)
            let _ = device.cast::<ID3D10Multithread>()?.SetMultithreadProtected(true);
            let (mut token, mut manager) = (0u32, None);
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = manager.ok_or_else(|| anyhow!("no device manager"))?;
            manager.ResetDevice(&device, token)?;
            Ok(Card { device, context, _manager: manager, back: None })
        }
    }

    /// A picture on the card, copied to where it can be read.
    fn read(&mut self, texture: &ID3D11Texture2D, index: u32, use_it: impl FnOnce(*const u8, usize, u32)) -> Result<()> {
        unsafe {
            let mut d = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&mut d);
            if self.back.as_ref().is_none_or(|b| (b.1, b.2, b.3) != (d.Width, d.Height, d.Format)) {
                let mine = D3D11_TEXTURE2D_DESC {
                    MipLevels: 1,
                    ArraySize: 1,
                    Usage: D3D11_USAGE_STAGING,
                    BindFlags: 0,
                    CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                    MiscFlags: 0,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    ..d
                };
                let mut t = None;
                self.device.CreateTexture2D(&mine, None, Some(&mut t))?;
                self.back = Some((t.ok_or_else(|| anyhow!("no texture made"))?, d.Width, d.Height, d.Format));
            }
            let Some((back, ..)) = &self.back else { bail!("no texture to read through") };
            self.context.CopySubresourceRegion(back, 0, 0, 0, 0, texture, index, None);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.context.Map(back, 0, D3D11_MAP_READ, 0, Some(&mut m)).context("a picture couldn't be read back")?;
            use_it(m.pData as *const u8, m.RowPitch as usize, d.Height);
            self.context.Unmap(back, 0);
            Ok(())
        }
    }
}

impl Pictures {
    /// Windows' decoder for `track`, on the graphics card if it can be. `sets`: its settings, as they go
    /// before a picture.
    pub fn new(track: &Track, sets: &[u8]) -> Result<Pictures> {
        started()?;
        let sub = match track.codec {
            Codec::H264 => MFVideoFormat_H264,
            Codec::Hevc => MFVideoFormat_HEVC,
            Codec::Av1 => MFVideoFormat_AV1,
            Codec::Vp9 => MFVideoFormat_VP90,
            c => bail!("Windows doesn't decode {}", c.name()),
        };
        let list = decoders(MFT_CATEGORY_VIDEO_DECODER, MFMediaType_Video, sub)?;
        if list.is_empty() {
            bail!("Windows has no decoder for {} here", track.codec.name());
        }
        let mut errors = Vec::new();
        for on_card in [true, false] {
            for a in &list {
                match Pictures::start(a, sub, track, sets, on_card) {
                    Ok(p) => return Ok(p),
                    Err(e) => errors.push(format!("{} ({}): {e:#}", friendly(a), if on_card { "card" } else { "processor" })),
                }
            }
        }
        bail!("none of Windows' decoders started: {}", errors.join("; "))
    }

    fn start(a: &IMFActivate, sub: GUID, track: &Track, sets: &[u8], on_card: bool) -> Result<Pictures> {
        unsafe {
            let t: IMFTransform = a.ActivateObject()?;
            let mut card = None;
            if on_card {
                let aware = t.GetAttributes().and_then(|x| x.GetUINT32(&MF_SA_D3D11_AWARE)).is_ok_and(|v| v != 0);
                if !aware {
                    bail!("it doesn't use the card");
                }
                let c = Card::new()?;
                t.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, c._manager.as_raw() as usize)?;
                card = Some(c);
            }
            let (mut i, mut o) = ([0u32], [0u32]);
            if t.GetStreamIDs(&mut i, &mut o).is_err() {
                (i, o) = ([0], [0]);
            }
            let ty = MFCreateMediaType()?;
            ty.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            ty.SetGUID(&MF_MT_SUBTYPE, &sub)?;
            ty.SetUINT64(&MF_MT_FRAME_SIZE, (u64::from(track.size.0) << 32) | u64::from(track.size.1))?;
            ty.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_MixedInterlaceOrProgressive.0 as u32)?;
            if !sets.is_empty() {
                ty.SetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, sets)?;
            }
            t.SetInputType(i[0], &ty, 0).context("it doesn't take this")?;
            let name = format!("{}{}", friendly(a), if card.is_some() { ", on the graphics card" } else { "" });
            let mut p = Pictures { t, card, ids: (i[0], o[0]), made: Made::default(), name };
            p.agree()?;
            p.t.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            p.t.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
            Ok(p)
        }
    }

    pub fn name(&self) -> String {
        self.name.clone()
    }

    /// Takes what it offers to make, of what can be shown: 8 bits, or else 10.
    fn agree(&mut self) -> Result<()> {
        unsafe {
            let mut offers = Vec::new();
            while let Ok(ty) = self.t.GetOutputAvailableType(self.ids.1, offers.len() as u32) {
                offers.push(ty);
                if offers.len() > 64 {
                    break;
                }
            }
            let is = |ty: &IMFMediaType, g: GUID| ty.GetGUID(&MF_MT_SUBTYPE).is_ok_and(|s| s == g);
            let (ty, deep) = offers
                .iter()
                .find(|ty| is(ty, MFVideoFormat_NV12))
                .map(|ty| (ty, false))
                .or_else(|| offers.iter().find(|ty| is(ty, MFVideoFormat_P010)).map(|ty| (ty, true)))
                .ok_or_else(|| anyhow!("it makes nothing that can be shown"))?;
            self.t.SetOutputType(self.ids.1, ty, 0).context("it won't make what it offered")?;
            let ty = self.t.GetOutputCurrentType(self.ids.1).unwrap_or_else(|_| ty.clone());
            let size = ty.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0);
            let (w, h) = ((size >> 32) as u32, size as u32);
            let stride = ty.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(0, |s| (s as i32).unsigned_abs());
            let info = self.t.GetOutputStreamInfo(self.ids.1)?;
            let mut m = Made {
                rows: h,
                stride: stride.max(w * if deep { 2 } else { 1 }),
                x: 0,
                y: 0,
                w,
                h,
                deep,
                provides: info.dwFlags & (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0) as u32 != 0,
                room: (info.cbSize, info.cbAlignment),
            };
            // (1080p is stored as 1088 rows: which of them are the picture.)
            let mut area = [0u8; 16];
            if ty.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, &mut area, None).is_ok() {
                let short = |i: usize| u32::from(u16::from_le_bytes([area[i], area[i + 1]]));
                let long = |i: usize| i32::from_le_bytes([area[i], area[i + 1], area[i + 2], area[i + 3]]).max(0) as u32;
                let (x, y, aw, ah) = (short(2) & !1, short(6) & !1, long(8), long(12));
                if aw > 0 && ah > 0 && x + aw <= w && y + ah <= h {
                    (m.x, m.y, m.w, m.h) = (x, y, aw, ah);
                }
            }
            self.made = m;
            Ok(())
        }
    }

    pub fn push(&mut self, piece: &[u8], when: i64, key: bool, into: &mut Into) -> Result<()> {
        if piece.is_empty() {
            return Ok(());
        }
        let s = sample(piece, when, key)?;
        for _ in 0..64 {
            match unsafe { self.t.ProcessInput(self.ids.0, &s, 0) } {
                Ok(()) => return self.take(into).map(|_| ()),
                // (It's full: what it's made is taken first.)
                Err(e) if e.code() == MF_E_NOTACCEPTING => {
                    if !self.take(into)? {
                        bail!("the decoder's stuck");
                    }
                }
                Err(e) => return Err(anyhow::Error::from(e).context("it couldn't be decoded")),
            }
        }
        bail!("the decoder's stuck")
    }

    /// Everything it's made. Whether there was any of it.
    fn take(&mut self, into: &mut Into) -> Result<bool> {
        let mut any = false;
        loop {
            match next(&self.t, self.ids.1, self.made.provides, self.made.room)? {
                Next::Hungry => return Ok(any),
                Next::Changed => self.agree()?,
                Next::Made(s) => {
                    any = true;
                    self.show(&s, into)?;
                }
            }
        }
    }

    fn show(&mut self, s: &IMFSample, into: &mut Into) -> Result<()> {
        let when = unsafe { s.GetSampleTime()? } / 10 - LATER;
        if !into.wanted(when) {
            return Ok(());
        }
        let m = self.made;
        let (cw, ch) = (m.w.div_ceil(2) as usize, m.h.div_ceil(2) as usize);
        let mut i420 = into.room((m.w * m.h) as usize + 2 * cw * ch);
        let buffer = unsafe { s.GetBufferByIndex(0)? };
        if let (Some(card), Ok(on_card)) = (&mut self.card, buffer.cast::<IMFDXGIBuffer>()) {
            let (texture, index) = unsafe {
                let mut t: Option<ID3D11Texture2D> = None;
                on_card.GetResource(&ID3D11Texture2D::IID, &mut t as *mut _ as *mut _)?;
                (t.ok_or_else(|| anyhow!("a picture with no texture"))?, on_card.GetSubresourceIndex()?)
            };
            card.read(&texture, index, |p, stride, rows| unsafe { planes(p, stride, rows as usize, &m, &mut i420) })?;
        } else {
            unsafe {
                match buffer.cast::<IMF2DBuffer>() {
                    Ok(b) => {
                        let (mut p, mut stride) = (std::ptr::null_mut(), 0i32);
                        b.Lock2D(&mut p, &mut stride)?;
                        if stride > 0 && !p.is_null() {
                            planes(p, stride as usize, m.rows as usize, &m, &mut i420);
                        }
                        b.Unlock2D()?;
                    }
                    Err(_) => {
                        let (mut p, mut len) = (std::ptr::null_mut(), 0u32);
                        buffer.Lock(&mut p, None, Some(&mut len))?;
                        if !p.is_null() && u64::from(len) >= u64::from(m.stride) * u64::from(m.rows) * 3 / 2 {
                            planes(p, m.stride as usize, m.rows as usize, &m, &mut i420);
                        }
                        buffer.Unlock()?;
                    }
                }
            }
        }
        if i420.len() == (m.w * m.h) as usize + 2 * cw * ch {
            into.put(Picture { when, width: m.w, height: m.h, i420 });
        }
        Ok(())
    }

    pub fn finish(&mut self, into: &mut Into) -> Result<()> {
        unsafe {
            self.t.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0)?;
            self.t.ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0)?;
        }
        self.take(into).map(|_| ())
    }

    pub fn reset(&mut self) -> Result<()> {
        unsafe {
            self.t.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0)?;
            self.t.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
        }
        Ok(())
    }
}

/// A picture as Windows makes them (its brightness, then both colors side by side, a pair for each four)
/// as Pyr shows them (each color by itself).
///
/// # Safety
/// `p` has `rows` rows of brightness and half as many of color, `stride` bytes each.
unsafe fn planes(p: *const u8, stride: usize, rows: usize, m: &Made, out: &mut Vec<u8>) {
    let (x, y, w, h) = (m.x as usize, m.y as usize, m.w as usize, m.h as usize);
    let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
    let each = if m.deep { 2 } else { 1 };
    if p.is_null() || (x + w) * each > stride || y + h > rows {
        return;
    }
    let row = |i: usize, from: usize, n: usize| unsafe { std::slice::from_raw_parts(p.add(i * stride + from * each), n * each) };
    for i in 0..h {
        let r = row(y + i, x, w);
        if m.deep {
            // (Ten bits in the top of sixteen: their upper eight.)
            out.extend(r.chunks_exact(2).map(|v| v[1]));
        } else {
            out.extend_from_slice(r);
        }
    }
    for which in 0..2 {
        for i in 0..ch {
            let r = row(rows + y / 2 + i, x, 2 * cw);
            if m.deep {
                out.extend(r.chunks_exact(4).map(|v| v[2 * which + 1]));
            } else {
                out.extend(r.chunks_exact(2).map(|v| v[which]));
            }
        }
    }
}

// ------------------------------------------------------------------ sound

/// AAC in more channels than two.
pub struct Sounds {
    t: IMFTransform,
    rate: u32,
    channels: usize,
    room: (u32, u32),
    provides: bool,
}

impl Sounds {
    pub fn new(track: &Track) -> Result<Sounds> {
        started()?;
        let (_, rate, channels) = super::sound::asc(&track.setup).ok_or_else(|| anyhow!("its sound doesn't say what it is"))?;
        let channels = if channels == 0 { track.channels.clamp(1, 8) as u8 } else { channels };
        let list = decoders(MFT_CATEGORY_AUDIO_DECODER, MFMediaType_Audio, MFAudioFormat_AAC)?;
        let mut last = anyhow!("Windows has no AAC decoder here");
        for a in &list {
            match Sounds::start(a, &track.setup, rate, channels) {
                Ok(s) => return Ok(s),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    fn start(a: &IMFActivate, asc: &[u8], rate: u32, channels: u8) -> Result<Sounds> {
        unsafe {
            let t: IMFTransform = a.ActivateObject()?;
            let ty = MFCreateMediaType()?;
            ty.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            ty.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_AAC)?;
            ty.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
            ty.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate)?;
            ty.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, channels.into())?;
            ty.SetUINT32(&MF_MT_AAC_PAYLOAD_TYPE, 0)?;
            // (The rest of the head Windows wants before the stream's own few bytes.)
            let mut user = vec![0u8; 12];
            user[2..4].copy_from_slice(&0xFEu16.to_le_bytes());
            user.extend_from_slice(asc);
            ty.SetBlob(&MF_MT_USER_DATA, &user)?;
            t.SetInputType(0, &ty, 0).context("it doesn't take this")?;
            let mut i = 0;
            let ty = loop {
                let ty = t.GetOutputAvailableType(0, i).context("it makes nothing that can be played")?;
                if ty.GetGUID(&MF_MT_SUBTYPE).is_ok_and(|g| g == MFAudioFormat_PCM) && ty.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).is_ok_and(|n| n == u32::from(channels)) {
                    break ty;
                }
                i += 1;
            };
            t.SetOutputType(0, &ty, 0)?;
            let info = t.GetOutputStreamInfo(0)?;
            t.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            t.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
            Ok(Sounds {
                t,
                rate: ty.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND).unwrap_or(rate),
                channels: channels.into(),
                room: (info.cbSize.max(8 * 2 * 2048 * 2), info.cbAlignment),
                provides: info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 != 0,
            })
        }
    }

    /// One piece's sound: its rate, how many channels, and the samples one after another.
    pub fn push(&mut self, piece: &[u8]) -> Result<(u32, usize, Vec<f32>)> {
        unsafe { self.t.ProcessInput(0, &sample(piece, 0, true)?, 0)? };
        let mut out = Vec::new();
        loop {
            match next(&self.t, 0, self.provides, self.room)? {
                Next::Hungry => break,
                Next::Changed => bail!("its sound changes part way"),
                Next::Made(s) => unsafe {
                    let b = s.ConvertToContiguousBuffer()?;
                    let (mut p, mut len) = (std::ptr::null_mut(), 0u32);
                    b.Lock(&mut p, None, Some(&mut len))?;
                    if !p.is_null() {
                        out.extend(std::slice::from_raw_parts(p, len as usize).chunks_exact(2).map(|v| f32::from(i16::from_le_bytes([v[0], v[1]])) / 32768.0));
                    }
                    b.Unlock()?;
                },
            }
        }
        Ok((self.rate, self.channels, out))
    }
}
