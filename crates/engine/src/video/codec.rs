//! H.264 encode/decode (OpenH264) with fast color conversion and scaling.

use anyhow::{Result, anyhow, bail};
use fast_image_resize::images::Image;
use fast_image_resize::{PixelType, ResizeAlg, ResizeOptions, Resizer};
use openh264::OpenH264API;
use openh264::decoder::Decoder;
use openh264::encoder::{
    BitRate, Complexity, Encoder, EncoderConfig, FrameRate, FrameType, IntraFramePeriod, RateControlMode, UsageType,
};
use openh264::formats::{YUVSlices, YUVSource};
use openh264_sys2::{
    ENCODER_OPTION_BITRATE, ENCODER_OPTION_FRAME_RATE, ENCODER_OPTION_MAX_BITRATE, ENCODER_OPTION_SVC_ENCODE_PARAM_EXT, PRO_HIGH, SBitrateInfo,
    SEncParamExt, SM_FIXEDSLCNUM_SLICE, SPATIAL_LAYER_0, SPATIAL_LAYER_ALL,
};
use std::ptr::addr_of_mut;
use std::time::{Duration, Instant};
use yuv::{BufferStoreMut, YuvChromaSubsampling, YuvConversionMode, YuvPlanarImage, YuvPlanarImageMut, YuvRange, YuvStandardMatrix};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat {
    Rgba,
    Bgra,
    Rgb,
}

/// A captured frame, tightly packed.
#[derive(Clone)]
pub struct RawFrame {
    pub width: u32,
    pub height: u32,
    pub format: PixelFormat,
    pub data: Vec<u8>,
}

impl RawFrame {
    pub fn bytes_per_pixel(&self) -> usize {
        match self.format {
            PixelFormat::Rgb => 3,
            _ => 4,
        }
    }
}

/// Size to encode at: fit within `max_w` x `max_h`, keep aspect, even dimensions.
pub fn fit_size(w: u32, h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    let scale = (max_w as f64 / w as f64).min(max_h as f64 / h as f64).min(1.0);
    let ew = ((w as f64 * scale).round() as u32).max(16) & !1;
    let eh = ((h as f64 * scale).round() as u32).max(16) & !1;
    (ew.min(3840), eh.min(2160))
}

pub struct Scaler {
    resizer: Resizer,
    /// Text made smaller (a 1440p or 4K screen shared at 1080p) is kept crisp: Catmull-Rom
    /// instead of bilinear (0.13.21; `PYR_AB=sharp`: bilinear always).
    pub sharp: bool,
}

impl Default for Scaler {
    fn default() -> Self {
        Scaler { resizer: Resizer::new(), sharp: false }
    }
}

impl Scaler {
    /// Resize to exactly `w` x `h` (same pixel format). Returns `None` when no resize is needed.
    pub fn scale(&mut self, frame: &mut RawFrame, w: u32, h: u32) -> Result<Option<RawFrame>> {
        if frame.width == w && frame.height == h {
            return Ok(None);
        }
        let pt = if frame.format == PixelFormat::Rgb { PixelType::U8x3 } else { PixelType::U8x4 };
        let (fw, fh, fmt) = (frame.width, frame.height, frame.format);
        let src = Image::from_slice_u8(fw, fh, &mut frame.data, pt).map_err(|e| anyhow!("bad frame buffer: {e:?}"))?;
        let mut dst = Image::new(w, h, pt);
        let filter = if self.sharp { fast_image_resize::FilterType::CatmullRom } else { fast_image_resize::FilterType::Bilinear };
        let opts = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(filter)).use_alpha(false);
        self.resizer.resize(&src, &mut dst, &opts).map_err(|e| anyhow!("resize failed: {e:?}"))?;
        Ok(Some(RawFrame { width: w, height: h, format: fmt, data: dst.into_vec() }))
    }
}

/// A small RGBA copy of a frame for self-view tiles.
pub fn preview_rgba(scaler: &mut Scaler, frame: &mut RawFrame, max_w: u32, max_h: u32) -> Option<(u32, u32, Vec<u8>)> {
    let (w, h) = fit_size(frame.width, frame.height, max_w, max_h);
    let scaled = scaler.scale(frame, w, h).ok()?;
    let f = scaled.as_ref().unwrap_or(&*frame);
    let px = (f.width * f.height) as usize;
    let mut out = vec![0u8; px * 4];
    match f.format {
        PixelFormat::Rgba => out.copy_from_slice(&f.data[..px * 4]),
        PixelFormat::Bgra => {
            for (o, i) in out.chunks_exact_mut(4).zip(f.data.chunks_exact(4)) {
                o[0] = i[2];
                o[1] = i[1];
                o[2] = i[0];
                o[3] = 255;
            }
        }
        PixelFormat::Rgb => {
            for (o, i) in out.chunks_exact_mut(4).zip(f.data.chunks_exact(3)) {
                o[0] = i[0];
                o[1] = i[1];
                o[2] = i[2];
                o[3] = 255;
            }
        }
    }
    Some((f.width, f.height, out))
}

/// I420 planes with their strides.
pub struct I420 {
    pub width: u32,
    pub height: u32,
    pub y: Vec<u8>,
    pub u: Vec<u8>,
    pub v: Vec<u8>,
}

pub fn to_i420(frame: &RawFrame) -> Result<I420> {
    let (w, h) = (frame.width, frame.height);
    let mut img = YuvPlanarImageMut::<u8>::alloc(w, h, YuvChromaSubsampling::Yuv420);
    let stride = w * frame.bytes_per_pixel() as u32;
    let r = YuvRange::Limited;
    let m = YuvStandardMatrix::Bt601;
    let mode = YuvConversionMode::Balanced;
    match frame.format {
        PixelFormat::Rgba => yuv::rgba_to_yuv420(&mut img, &frame.data, stride, r, m, mode),
        PixelFormat::Bgra => yuv::bgra_to_yuv420(&mut img, &frame.data, stride, r, m, mode),
        PixelFormat::Rgb => yuv::rgb_to_yuv420(&mut img, &frame.data, stride, r, m, mode),
    }
    .map_err(|e| anyhow!("color conversion failed: {e:?}"))?;
    // (Its own three planes, as they are: they were copied, three megabytes a picture.)
    let own = |b: BufferStoreMut<'_, u8>| match b {
        BufferStoreMut::Owned(v) => v,
        BufferStoreMut::Borrowed(v) => v.to_vec(),
    };
    Ok(I420 { width: w, height: h, y: own(img.y_plane), u: own(img.u_plane), v: own(img.v_plane) })
}

pub struct EncodedFrame {
    pub data: Vec<u8>,
    pub keyframe: bool,
}

pub struct H264Encoder {
    /// Made for each picture size (see `encode`).
    enc: Option<Encoder>,
    screen: bool,
    /// A screen share showing motion (a game, a video): encoded the way a camera is (see
    /// `set_motion`).
    motion: bool,
    /// Made again for the next frame (what's shared changed kind).
    remake: bool,
    /// What it's asked to do now (see `set_rates`), and what the encoder in use was last set to.
    bitrate: u32,
    fps: f32,
    applied: (u32, f32),
    /// The encoder in use hasn't encoded anything yet (OpenH264 sets itself up on the first
    /// frame, and can't be changed before).
    fresh: bool,
    /// A keyframe at least every this many frames.
    intra_frames: u32,
    force_key: bool,
    pub width: u32,
    pub height: u32,
    /// Frames OpenH264 skipped to keep to its bitrate (what it's asked for is too much for it).
    pub skipped: u64,
    /// H.264's High profile with CABAC (0.13.21: 1 to 3.5 dB better for the same bitrate, far
    /// fewer frames skipped on slow roads; `PYR_AB=cabac`: Baseline's CAVLC, as before).
    cabac: bool,
    /// The slices each picture's made in, every one on a processor core of its own (0.16.23): one
    /// till a single core can't keep up with the frame rate (see `timed`), so a fast enough PC's
    /// shares are as they were.
    pub slices: u32,
    /// How long the last pictures took altogether, and how many they were.
    took: (Duration, u32),
}

/// Pictures timed before a share's given more cores, after the first few (a new encoder's first
/// ones take longer).
const TIMED: u32 = 30;
const WARMS_UP: u32 = 10;
/// Cores a share's pictures are made on, at most (half the PC's, up to this many).
const MOST_SLICES: u32 = 8;

/// Slices for pictures that take `each` in `now` of them, at `fps`: when they take most of the time
/// there is (over six tenths), as many as bring that to under half of it.
fn slices_for(now: u32, each: Duration, fps: f32, cores: u32) -> u32 {
    let most = (cores / 2).clamp(1, MOST_SLICES);
    let part = each.as_secs_f64() * fps.max(1.0) as f64;
    if part > 0.6 { ((now as f64 * part / 0.45).ceil() as u32).clamp(now + 1, most.max(now + 1)).min(most).max(now) } else { now }
}

impl H264Encoder {
    pub fn new(screen: bool, bitrate_bps: u32, fps: u32) -> Result<H264Encoder> {
        // A keyframe every minute by itself, as a safety net: keyframes are big, and viewers who
        // lose something ask for one anyway. (Before 0.8.0, `PYR_AB=adapt`: every 10 s.)
        let every = if pyr_proto::ab::old("adapt") { 10 } else { 60 };
        let mut e = H264Encoder {
            enc: None,
            screen,
            motion: false,
            remake: false,
            bitrate: bitrate_bps,
            fps: fps.max(1) as f32,
            applied: (0, 0.0),
            fresh: true,
            intra_frames: fps.max(1) * every,
            force_key: true,
            width: 0,
            height: 0,
            skipped: 0,
            cabac: !pyr_proto::ab::old("cabac"),
            slices: 1,
            took: (Duration::ZERO, 0),
        };
        // (Checked now, so a broken encoder shows when the share starts.)
        e.enc = Some(e.make()?);
        Ok(e)
    }

    fn make(&self) -> Result<Encoder> {
        let cfg = EncoderConfig::new()
            .bitrate(BitRate::from_bps(self.bitrate))
            .max_frame_rate(FrameRate::from_hz(self.fps))
            .rate_control_mode(RateControlMode::Bitrate)
            .usage_type(if self.screen && !self.motion { UsageType::ScreenContentRealTime } else { UsageType::CameraVideoRealTime })
            .skip_frames(true)
            .complexity(if self.screen && !self.motion { Complexity::Low } else { Complexity::Medium })
            // A keyframe whenever the picture changes a lot (a fast pan in a game, at a few
            // frames a second) made shares on slow connections worse: each is several times a
            // normal frame's size. (`PYR_AB=scenecut` puts it back.)
            .scene_change_detect(pyr_proto::ab::old("scenecut"))
            .intra_frame_period(IntraFramePeriod::from_num_frames(self.intra_frames))
            .num_threads(0);
        Ok(Encoder::with_api_config(OpenH264API::from_source(), cfg)?)
    }

    pub fn request_keyframe(&mut self) {
        self.force_key = true;
    }

    /// A screen share showing motion (a game, a video) is encoded the way a camera is: in
    /// OpenH264's screen mode, every frame that changes a lot from the last becomes a keyframe
    /// (it can't be turned off there), which at a few frames a second is nearly all of them;
    /// and it may only lower the quality so far, skipping frames instead. Text and desktops
    /// stay in screen mode, which keeps them sharp. (Changing costs a keyframe.)
    pub fn set_motion(&mut self, motion: bool) {
        if self.screen && motion != self.motion {
            self.motion = motion;
            self.remake = true;
        }
    }

    /// The bitrate and frame rate to encode at from the next frame on (the network's and the
    /// share's, see `video::adapt`).
    pub fn set_rates(&mut self, bitrate_bps: u32, fps: f32) {
        self.bitrate = bitrate_bps.max(50_000);
        self.fps = fps.clamp(1.0, 60.0);
    }

    /// Tells OpenH264 the new bitrate and frame rate without starting over.
    fn apply_rates(&mut self) {
        let Some(enc) = self.enc.as_mut() else { return };
        let (bitrate, fps) = (self.bitrate as i32, self.fps);
        let raising = self.bitrate > self.applied.0;
        // SAFETY: the options and their argument types are OpenH264's (codec_app_def.h); the
        // encoder is set up (it has encoded a frame).
        unsafe {
            let api = enc.raw_api();
            let mut target = SBitrateInfo { iLayer: SPATIAL_LAYER_ALL, iBitrate: bitrate };
            // (It won't take a bitrate above its most, so that goes up first, or down after.)
            let mut most = SBitrateInfo { iLayer: SPATIAL_LAYER_0, iBitrate: bitrate.saturating_mul(3) / 2 };
            if raising {
                api.set_option(ENCODER_OPTION_MAX_BITRATE, addr_of_mut!(most).cast());
            }
            api.set_option(ENCODER_OPTION_BITRATE, addr_of_mut!(target).cast());
            if !raising {
                api.set_option(ENCODER_OPTION_MAX_BITRATE, addr_of_mut!(most).cast());
            }
            let mut f = fps;
            api.set_option(ENCODER_OPTION_FRAME_RATE, addr_of_mut!(f).cast());
        }
        self.applied = (self.bitrate, self.fps);
    }

    /// Turns a new encoder over to the High profile with CABAC. OpenH264 sets itself up on its
    /// first frame (with the crate's settings: Baseline, CAVLC), so it's given a black one at
    /// the size wanted first (what comes out of it is thrown away), then its settings changed
    /// (which sets it up again), and the next frame is made a keyframe.
    fn to_cabac(&mut self) {
        let Some(enc) = self.enc.as_mut() else { return };
        let (w, h) = (self.width as usize, self.height as usize);
        let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
        let (y, u, v) = (vec![16u8; w * h], vec![128u8; cw * ch], vec![128u8; cw * ch]);
        let black = YUVSlices::new((&y, &u, &v), (w, h), (w, cw, cw));
        if let Err(e) = enc.encode(&black) {
            tracing::warn!("video: couldn't set the encoder up for CABAC ({e}); carrying on without it");
            return;
        }
        // SAFETY: OpenH264's own option and its parameter struct (codec_app_def.h); the encoder
        // is set up (it has encoded a frame).
        let took = unsafe {
            let api = enc.raw_api();
            let mut p: SEncParamExt = std::mem::zeroed();
            api.get_option(ENCODER_OPTION_SVC_ENCODE_PARAM_EXT, addr_of_mut!(p).cast()) == 0 && {
                p.iEntropyCodingModeFlag = 1;
                p.sSpatialLayers[0].uiProfileIdc = PRO_HIGH;
                if self.slices > 1 {
                    p.sSpatialLayers[0].sSliceArgument.uiSliceMode = SM_FIXEDSLCNUM_SLICE;
                    p.sSpatialLayers[0].sSliceArgument.uiSliceNum = self.slices;
                    p.iMultipleThreadIdc = self.slices as _;
                }
                api.set_option(ENCODER_OPTION_SVC_ENCODE_PARAM_EXT, addr_of_mut!(p).cast()) == 0
            }
        };
        if !took {
            tracing::warn!("video: OpenH264 wouldn't take CABAC; carrying on without");
        }
        self.fresh = false;
        self.force_key = true;
    }

    pub fn encode(&mut self, img: &I420) -> Result<Option<EncodedFrame>> {
        if self.width != img.width || self.height != img.height || self.enc.is_none() || self.remake {
            // A new size: a new encoder, made for the bitrate and frame rate wanted now (set up
            // again for a new size, OpenH264 would go back to the ones it started with). Its
            // first frame is a keyframe.
            if self.width != 0 || self.enc.is_none() || self.remake {
                self.enc = Some(self.make()?);
            }
            self.remake = false;
            self.width = img.width;
            self.height = img.height;
            self.applied = (self.bitrate, self.fps);
            self.fresh = true;
            self.force_key = false;
            if self.cabac {
                self.to_cabac();
            }
        }
        if !self.fresh && (self.bitrate, self.fps) != self.applied {
            self.apply_rates();
        }
        let enc = self.enc.as_mut().expect("made above");
        if self.force_key && !self.fresh {
            enc.force_intra_frame();
        }
        self.force_key = false;
        let w = img.width as usize;
        let h = img.height as usize;
        let src = YUVSlices::new((&img.y, &img.u, &img.v), (w, h), (w, w.div_ceil(2), w.div_ceil(2)));
        let began = Instant::now();
        let bs = enc.encode(&src)?;
        self.took = (if self.took.1 < WARMS_UP { Duration::ZERO } else { self.took.0 + began.elapsed() }, self.took.1 + 1);
        self.fresh = false;
        let kind = bs.frame_type();
        if matches!(kind, FrameType::Skip | FrameType::Invalid) {
            self.skipped += 1;
            return Ok(None);
        }
        let data = bs.to_vec();
        self.timed();
        if data.is_empty() {
            return Ok(None);
        }
        Ok(Some(EncodedFrame { data, keyframe: matches!(kind, FrameType::IDR | FrameType::I) }))
    }

    /// More cores for the next pictures, when the last few took most of the time there is for them
    /// (0.16.23: 1080p at 60 frames a second is more than one core of most PCs can do, and the rest of
    /// the frames never went out). It costs a keyframe, once or twice in a share.
    fn timed(&mut self) {
        if self.took.1 < WARMS_UP + TIMED || !self.cabac {
            return;
        }
        let each = self.took.0 / TIMED;
        self.took = (Duration::ZERO, WARMS_UP);
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
        let slices = slices_for(self.slices, each, self.fps, cores);
        if slices != self.slices {
            tracing::info!("video: a picture took {:.1} ms on {} of the processor's cores; {slices} from now on", each.as_secs_f64() * 1000.0, self.slices);
            self.slices = slices;
            self.remake = true;
            self.took = (Duration::ZERO, 0);
        }
    }
}

/// A frame as it was decoded (see `state::VideoFrame`).
pub struct DecodedFrame {
    pub width: u32,
    pub height: u32,
    pub i420: Vec<u8>,
}

impl DecodedFrame {
    /// Its picture (for trying things: what shows a video never needs it).
    pub fn rgba(self) -> Vec<u8> {
        crate::state::VideoFrame { width: self.width, height: self.height, pixels: crate::state::Pixels::I420(self.i420), colors: Default::default(), generation: 0 }.rgba()
    }
}

pub struct H264Decoder {
    dec: Decoder,
    /// Room for the next frame: an old one's, given back (see `reuse`).
    spare: Vec<u8>,
}

impl H264Decoder {
    pub fn new() -> Result<H264Decoder> {
        Ok(H264Decoder { dec: Decoder::new()?, spare: Vec::new() })
    }

    /// A frame nobody shows any more: its room's used for the next (sixty times a second, for a share).
    pub fn reuse(&mut self, i420: Vec<u8>) {
        self.spare = i420;
    }

    /// Decodes a frame; with `show`, the picture comes back too (without, it's only decoded,
    /// for catching up: the next frame's here already).
    pub fn decode(&mut self, data: &[u8], show: bool) -> Result<Option<DecodedFrame>> {
        let Some(yuvf) = self.dec.decode(data)? else { return Ok(None) };
        if !show {
            return Ok(None);
        }
        let (w, h) = yuvf.dimensions();
        // Pyr never sends more than 1440p; anything past 4K is junk (or someone trying to
        // make us allocate huge pictures).
        if w == 0 || h == 0 || w > 4096 || h > 2304 {
            bail!("video frame of {w}x{h} is too large");
        }
        // As the decoder made it, but for the edges it keeps around it.
        let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
        let mut i420 = std::mem::take(&mut self.spare);
        i420.clear();
        i420.reserve_exact(w * h + 2 * cw * ch);
        let (ys, us, vs) = yuvf.strides();
        for (plane, stride, w, h) in [(yuvf.y(), ys, w, h), (yuvf.u(), us, cw, ch), (yuvf.v(), vs, cw, ch)] {
            for row in plane.chunks(stride).take(h) {
                i420.extend_from_slice(row.get(..w).ok_or_else(|| anyhow!("a row of a video frame is cut short"))?);
            }
        }
        if i420.len() != w * h + 2 * cw * ch {
            bail!("a video frame is cut short");
        }
        Ok(Some(DecodedFrame { width: w as u32, height: h as u32, i420 }))
    }
}

/// The picture a frame's brightness and colors make (see `VideoFrame::planes`): red, green, blue and
/// opacity for each pixel. What shows a video has the graphics card do these sums (eframe's `video`).
pub fn rgba(planes: [&[u8]; 3], width: u32, height: u32, colors: crate::state::Colors) -> Vec<u8> {
    let color = width.div_ceil(2);
    let planar = YuvPlanarImage {
        y_plane: planes[0],
        y_stride: width,
        u_plane: planes[1],
        u_stride: color,
        v_plane: planes[2],
        v_stride: color,
        width,
        height,
    };
    let mut rgba = vec![0u8; (width * height * 4) as usize];
    let range = if colors.full { YuvRange::Full } else { YuvRange::Limited };
    let matrix = if colors.hd { YuvStandardMatrix::Bt709 } else { YuvStandardMatrix::Bt601 };
    if let Err(e) = yuv::yuv420_to_rgba(&planar, &mut rgba, width * 4, range, matrix) {
        tracing::warn!("a video frame's colors couldn't be worked out: {e:?}");
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::capture::test_pattern;

    #[test]
    fn encode_decode_roundtrip_keeps_the_picture() {
        let mut enc = H264Encoder::new(false, 2_000_000, 30).unwrap();
        let mut dec = H264Decoder::new().unwrap();
        let mut decoded = 0;
        let mut first_key = None;
        for i in 0..20u64 {
            let frame = test_pattern(640, 360, i);
            let yuv = to_i420(&frame).unwrap();
            let Some(e) = enc.encode(&yuv).unwrap() else { continue };
            if first_key.is_none() {
                first_key = Some(e.keyframe);
            }
            if let Some(d) = dec.decode(&e.data, true).unwrap() {
                assert_eq!((d.width, d.height), (640, 360));
                let rgba = d.rgba();
                // Compare the color of a flat region with the source.
                let px = |buf: &[u8], x: usize, y: usize, bpp: usize| {
                    let o = (y * 640 + x) * bpp;
                    [buf[o] as i32, buf[o + 1] as i32, buf[o + 2] as i32]
                };
                let a = px(&frame.data, 40, 300, 4);
                let b = px(&rgba, 40, 300, 4);
                for c in 0..3 {
                    assert!((a[c] - b[c]).abs() < 24, "pixel drift {a:?} vs {b:?}");
                }
                decoded += 1;
            }
        }
        assert_eq!(first_key, Some(true), "first frame must be a keyframe");
        assert!(decoded >= 15, "decoded only {decoded}");
    }

    /// (0.16.24) OpenH264's decoder is changed to take less memory (vendor/openh264-sys2/PYR.md): what
    /// it makes of a share from the processor's encoder and of one from NVIDIA's is what it made of them
    /// before, to the bit (0.16.23's own words on them, from examples/h264_sample.rs).
    #[test]
    fn the_decoder_makes_the_pictures_it_always_did() {
        for (what, stream, pictures, before) in [
            ("the processor's", &include_bytes!("../../assets/video/processor.h264")[..], 59, "82aff5c066151a86973fb4d7bc0ab3551cd0b24606f75c918992097729ec86f6"),
            ("NVIDIA's", &include_bytes!("../../assets/video/card.h264")[..], 60, "a51f2f7e2a8c94bb91d59cd2786c7d1e5daad47e29839f3b1437806871327038"),
        ] {
            let mut dec = H264Decoder::new().unwrap();
            let (mut left, mut made, mut n) = (stream, Vec::new(), 0);
            while let Some((len, rest)) = left.split_first_chunk::<4>() {
                let (frame, on) = rest.split_at(u32::from_le_bytes(*len) as usize);
                left = on;
                let Some(d) = dec.decode(frame, true).unwrap() else { continue };
                // (With room used again from frame to frame, as a share's is.)
                let f = crate::state::VideoFrame { width: d.width, height: d.height, pixels: crate::state::Pixels::I420(d.i420), colors: Default::default(), generation: 0 };
                made.extend_from_slice(pyr_proto::release::sha256_hex(&f.rgba()).as_bytes());
                n += 1;
                let crate::state::Pixels::I420(room) = f.pixels else { unreachable!() };
                dec.reuse(room);
            }
            assert_eq!((n, pyr_proto::release::sha256_hex(&made).as_str()), (pictures, before), "{what}");
        }
    }

    #[test]
    fn a_share_gets_more_cores_only_when_it_needs_them() {
        let ms = Duration::from_millis;
        // A sixtieth of a second's 16.7 ms: 13 is too near it, 9 isn't. As many as it needs, at once.
        assert_eq!(slices_for(1, ms(11), 60.0, 16), 2);
        assert_eq!(slices_for(1, ms(13), 60.0, 16), 2);
        assert_eq!(slices_for(1, ms(25), 60.0, 16), 4);
        assert_eq!(slices_for(1, ms(50), 60.0, 16), 7);
        assert_eq!(slices_for(2, ms(13), 60.0, 16), 4);
        assert_eq!(slices_for(1, ms(9), 60.0, 16), 1);
        assert_eq!(slices_for(4, ms(2), 60.0, 16), 4);
        // At 30 a second there's twice the time; and half the PC's cores at most, one at least, never
        // fewer than it has.
        assert_eq!(slices_for(1, ms(13), 30.0, 16), 1);
        assert_eq!(slices_for(1, ms(30), 60.0, 2), 1);
        assert_eq!(slices_for(6, ms(40), 60.0, 12), 6);
        assert_eq!(slices_for(8, ms(30), 60.0, 64), 8);
    }

    /// In slices, on several cores: every picture's there, whole, right down to the edges between
    /// the slices, and plays in the decoder everyone has.
    #[test]
    fn a_share_made_on_several_cores_plays_as_one_made_on_one() {
        let mut worst = Vec::new();
        for slices in [1, 2, 4, 8] {
            let mut enc = H264Encoder::new(true, 6_000_000, 60).unwrap();
            enc.set_motion(true);
            enc.slices = slices;
            let mut dec = H264Decoder::new().unwrap();
            let (mut shown, mut off) = (0, 0u64);
            for i in 0..40u64 {
                let frame = test_pattern(1280, 720, i);
                let Some(e) = enc.encode(&to_i420(&frame).unwrap()).unwrap() else { continue };
                assert_eq!(enc.slices, slices.max(enc.slices), "it only ever gets more");
                // The picture's slices are really there: as many NAL units as slices.
                let nals = e.data.windows(4).filter(|w| w[..3] == [0, 0, 1] && matches!(w[3] & 0x1f, 1 | 5)).count() as u32;
                assert!(nals >= slices, "{nals} slices of {slices}");
                let d = dec.decode(&e.data, true).unwrap().expect("it plays");
                assert_eq!((d.width, d.height), (1280, 720));
                shown += 1;
                off = off.max(d.rgba().chunks_exact(4).zip(frame.data.chunks_exact(4)).map(|(a, b)| a[1].abs_diff(b[1]) as u64).sum::<u64>() / (1280 * 720));
            }
            assert!(shown >= 35, "{shown} shown in {slices}");
            worst.push(off);
        }
        assert!(worst.iter().all(|w| *w <= worst[0] + 2), "the green's off by {worst:?} on average, by slices");
    }

    #[test]
    fn scaling_and_fit() {
        assert_eq!(fit_size(2560, 1440, 1920, 1080), (1920, 1080));
        assert_eq!(fit_size(1001, 601, 4000, 4000), (1000, 600));
        let mut f = test_pattern(320, 180, 0);
        let mut s = Scaler::default();
        let g = s.scale(&mut f, 160, 90).unwrap().unwrap();
        assert_eq!(g.data.len(), 160 * 90 * 4);
        assert!(s.scale(&mut f, 320, 180).unwrap().is_none());
        let (w, h, px) = preview_rgba(&mut s, &mut f, 64, 64).unwrap();
        assert_eq!((w, h, px.len()), (64, 36, 64 * 36 * 4));
    }
}
