//! The PC's own ffmpeg (its library, libavcodec), for films in a conversation on Linux.
//!
//! Nearly every Linux desktop has it, for its own player. It decodes on several threads at once, and more
//! kinds than H.264 (phones' HEVC, AV1, VP9). It's looked for when a film's first played, by the names it
//! goes by from ffmpeg 4 on; where it isn't, H.264 is decoded by OpenH264, and the rest can't be played.
//!
//! Only calls that are the same in all of those are made, and only the fields read that are where they've
//! been in all of them: a packet's bytes, and a picture's planes, rows, size and kind, which come first.
//! That they're there in the one this PC has is tried before it's used (`fits`): one that's newer than any
//! seen when this was written (Arch was at ffmpeg 9) is used if it's still so, and otherwise left alone.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

use super::mp4::{Codec, Track};
use super::video::{Into, Picture};

type Ptr = *mut c_void;

struct Lib {
    find: unsafe extern "C" fn(*const c_char) -> *const c_void,
    alloc: unsafe extern "C" fn(*const c_void) -> Ptr,
    free: unsafe extern "C" fn(*mut Ptr),
    open: unsafe extern "C" fn(Ptr, *const c_void, *mut Ptr) -> c_int,
    send: unsafe extern "C" fn(Ptr, *const c_void) -> c_int,
    receive: unsafe extern "C" fn(Ptr, Ptr) -> c_int,
    flush: unsafe extern "C" fn(Ptr),
    packet: unsafe extern "C" fn() -> Ptr,
    packet_free: unsafe extern "C" fn(*mut Ptr),
    packet_room: unsafe extern "C" fn(Ptr, c_int) -> c_int,
    packet_unref: unsafe extern "C" fn(Ptr),
    frame: unsafe extern "C" fn() -> Ptr,
    frame_free: unsafe extern "C" fn(*mut Ptr),
    set: unsafe extern "C" fn(Ptr, *const c_char, *const c_char, c_int) -> c_int,
    kind: unsafe extern "C" fn(c_int) -> *const c_char,
    frame_room: unsafe extern "C" fn(Ptr, c_int) -> c_int,
    name: String,
}

/// ffmpeg's library, if this PC has it.
fn lib() -> Option<&'static Lib> {
    static LIB: OnceLock<Option<Lib>> = OnceLock::new();
    LIB.get_or_init(|| {
        // (Development: as on a PC without it.)
        if std::env::var_os("PYR_DEV_NO_FFMPEG").is_some() {
            return None;
        }
        let l = (58..=75).rev().find_map(|v| load(&format!("libavcodec.so.{v}"))).filter(fits);
        tracing::info!("films are decoded by {}", l.as_ref().map_or("OpenH264: this PC has no ffmpeg", |l| &l.name));
        l
    })
    .as_ref()
}

fn load(name: &str) -> Option<Lib> {
    let c = std::ffi::CString::new(name).ok()?;
    // SAFETY: a system library, by its versioned name; it stays loaded.
    let h = unsafe { libc::dlopen(c.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL) };
    if h.is_null() {
        return None;
    }
    macro_rules! call {
        ($name:literal) => {{
            // (Its own library's too, libavutil: a handle finds what it's linked with.)
            // SAFETY: each is this shape in every version that's looked for.
            let p = unsafe { libc::dlsym(h, $name.as_ptr()) };
            if p.is_null() {
                return None;
            }
            unsafe { std::mem::transmute_copy::<Ptr, _>(&p) }
        }};
    }
    let quiet: unsafe extern "C" fn(c_int) = call!(c"av_log_set_level");
    // SAFETY: as above. (It says nothing on the terminal.)
    unsafe { quiet(-8) };
    Some(Lib {
        find: call!(c"avcodec_find_decoder_by_name"),
        alloc: call!(c"avcodec_alloc_context3"),
        free: call!(c"avcodec_free_context"),
        open: call!(c"avcodec_open2"),
        send: call!(c"avcodec_send_packet"),
        receive: call!(c"avcodec_receive_frame"),
        flush: call!(c"avcodec_flush_buffers"),
        packet: call!(c"av_packet_alloc"),
        packet_free: call!(c"av_packet_free"),
        packet_room: call!(c"av_new_packet"),
        packet_unref: call!(c"av_packet_unref"),
        frame: call!(c"av_frame_alloc"),
        frame_free: call!(c"av_frame_free"),
        set: call!(c"av_opt_set"),
        kind: call!(c"av_get_pix_fmt_name"),
        frame_room: call!(c"av_frame_get_buffer"),
        name: name.into(),
    })
}

/// The start of a packet (`AVPacket`), the same since ffmpeg 4.
#[repr(C)]
struct Packet {
    buf: Ptr,
    pts: i64,
    dts: i64,
    data: *mut u8,
    size: c_int,
}

/// The start of a picture (`AVFrame`), the same since ffmpeg 1.
#[repr(C)]
struct Frame {
    data: [*mut u8; 8],
    linesize: [c_int; 8],
    extended: Ptr,
    width: c_int,
    height: c_int,
    samples: c_int,
    format: c_int,
}

/// Whether this library's packets and pictures start as they're read here: a packet asked to be a size says
/// that size and has the room, and a picture that's told its size and kind gets the planes for them.
fn fits(l: &Lib) -> bool {
    // SAFETY: both are the library's own, much longer than what's touched of them, and let go of after.
    unsafe {
        let (mut packet, mut frame) = ((l.packet)(), (l.frame)());
        let mut good = !packet.is_null() && !frame.is_null();
        if good {
            let k = packet.cast::<Packet>();
            good = (l.packet_room)(packet, 12_345) == 0 && (*k).size == 12_345 && !(*k).data.is_null() && (*k).pts == i64::MIN;
            let kind = (l.kind)(0);
            good &= !kind.is_null() && CStr::from_ptr(kind) == c"yuv420p";
        }
        if good {
            let f = frame.cast::<Frame>();
            ((*f).width, (*f).height, (*f).format) = (322, 182, 0);
            good = (l.frame_room)(frame, 0) == 0 && (0..3).all(|i| !(*f).data[i].is_null()) && (*f).data[3].is_null();
            good &= (322..=1024).contains(&(*f).linesize[0]) && (161..=512).contains(&(*f).linesize[1]) && (*f).linesize[1] == (*f).linesize[2] && (*f).linesize[3] == 0;
        }
        (l.packet_free)(&mut packet);
        (l.frame_free)(&mut frame);
        if !good {
            tracing::warn!("{} isn't laid out as ffmpeg's has been: it's left alone", l.name);
        }
        good
    }
}

pub struct Pictures {
    lib: &'static Lib,
    ctx: Ptr,
    packet: Ptr,
    frame: Ptr,
    /// When the pictures it's holding are shown: they come out in that order.
    due: BinaryHeap<Reverse<i64>>,
    bad: u32,
}

/// Nothing yet: it wants more first (`EAGAIN`).
const MORE: c_int = -11;

impl Pictures {
    /// For `track`, if this PC's ffmpeg can.
    pub fn new(track: &Track) -> Result<Pictures, String> {
        let lib = lib().ok_or("this PC has no ffmpeg")?;
        let names: &[&CStr] = match track.codec {
            Codec::H264 => &[c"h264"],
            Codec::Hevc => &[c"hevc"],
            Codec::Av1 => &[c"libdav1d", c"av1"],
            Codec::Vp9 => &[c"vp9", c"libvpx-vp9"],
            c => return Err(format!("no name for {}", c.name())),
        };
        // SAFETY: each call as ffmpeg's own headers have it; what's allocated is let go of on drop.
        unsafe {
            let codec = names.iter().map(|n| (lib.find)(n.as_ptr())).find(|p| !p.is_null()).ok_or("this PC's ffmpeg doesn't know it")?;
            let mut p = Pictures { lib, ctx: (lib.alloc)(codec), packet: (lib.packet)(), frame: (lib.frame)(), due: BinaryHeap::new(), bad: 0 };
            if p.ctx.is_null() || p.packet.is_null() || p.frame.is_null() {
                return Err("no memory for it".into());
            }
            // (Four at once: more keep more pictures in memory, for nothing.)
            (lib.set)(p.ctx, c"threads".as_ptr(), c"4".as_ptr(), 0);
            if (lib.open)(p.ctx, codec, null_mut()) < 0 {
                return Err("ffmpeg wouldn't start on it".into());
            }
            p.bad = 0;
            Ok(p)
        }
    }

    pub fn name(&self) -> String {
        self.lib.name.clone()
    }

    pub fn push(&mut self, piece: &[u8], when: i64, into: &mut Into) -> Result<(), String> {
        if piece.is_empty() {
            return Ok(());
        }
        // SAFETY: the packet's room is as big as was asked for, and the library keeps what it needs of it.
        unsafe {
            if (self.lib.packet_room)(self.packet, piece.len() as c_int) < 0 {
                return Err("no memory for it".into());
            }
            let k = &mut *self.packet.cast::<Packet>();
            std::ptr::copy_nonoverlapping(piece.as_ptr(), k.data, piece.len());
            (k.pts, k.dts) = (when, i64::MIN);
            let mut r = (self.lib.send)(self.ctx, self.packet);
            if r == MORE {
                self.take(into)?;
                r = (self.lib.send)(self.ctx, self.packet);
            }
            (self.lib.packet_unref)(self.packet);
            if r < 0 {
                // (One it can't read is passed over, as it does itself; one after another, it's the film.)
                self.bad += 1;
                return if self.bad > 60 { Err("its pictures can't be read".into()) } else { Ok(()) };
            }
        }
        self.bad = 0;
        self.due.push(Reverse(when));
        self.take(into)
    }

    fn take(&mut self, into: &mut Into) -> Result<(), String> {
        loop {
            // SAFETY: as above; the picture's planes are read before the next call.
            unsafe {
                if (self.lib.receive)(self.ctx, self.frame) < 0 {
                    return Ok(());
                }
                let Some(Reverse(when)) = self.due.pop() else { continue };
                if into.wanted(when) {
                    self.show(when, into)?;
                }
            }
        }
    }

    /// # Safety
    /// The library just put a picture in `self.frame`.
    unsafe fn show(&mut self, when: i64, into: &mut Into) -> Result<(), String> {
        unsafe {
            let f = &*self.frame.cast::<Frame>();
            let kind = (self.lib.kind)(f.format);
            let kind = if kind.is_null() { "" } else { CStr::from_ptr(kind).to_str().unwrap_or("") };
            // How many bytes to each value, and how far down its upper eight bits are.
            let (each, down) = match kind {
                "yuv420p" | "yuvj420p" => (1, 0),
                "yuv420p10le" => (2, 2),
                k => return Err(format!("its pictures are stored as {k}")),
            };
            let (w, h) = (f.width.max(0) as usize, f.height.max(0) as usize);
            if w == 0 || h == 0 || w > 8192 || h > 8192 {
                return Err(format!("a picture of {w} by {h}"));
            }
            let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
            let mut i420 = into.room(w * h + 2 * cw * ch);
            for (p, w, h) in [(0, w, h), (1, cw, ch), (2, cw, ch)] {
                let (data, stride) = (f.data[p], f.linesize[p]);
                if data.is_null() || (stride.unsigned_abs() as usize) < w * each {
                    return Err("a picture that isn't whole".into());
                }
                for y in 0..h {
                    let row = std::slice::from_raw_parts(data.offset(y as isize * stride as isize), w * each);
                    if each == 1 {
                        i420.extend_from_slice(row);
                    } else {
                        i420.extend(row.chunks_exact(2).map(|v| (u16::from_le_bytes([v[0], v[1]]) >> down) as u8));
                    }
                }
            }
            into.put(Picture { when, width: w as u32, height: h as u32, i420 });
        }
        Ok(())
    }

    pub fn finish(&mut self, into: &mut Into) {
        // SAFETY: no packet: there are no more.
        unsafe { (self.lib.send)(self.ctx, null()) };
        let _ = self.take(into);
    }

    pub fn reset(&mut self) {
        // SAFETY: as above.
        unsafe { (self.lib.flush)(self.ctx) };
        self.due.clear();
        self.bad = 0;
    }
}

impl Drop for Pictures {
    fn drop(&mut self) {
        // SAFETY: each takes a null pointer as nothing to do.
        unsafe {
            (self.lib.free)(&mut self.ctx);
            (self.lib.packet_free)(&mut self.packet);
            (self.lib.frame_free)(&mut self.frame);
        }
    }
}
