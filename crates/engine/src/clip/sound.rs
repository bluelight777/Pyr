//! A film's sound, decoded to what the speakers' stream takes: 48 kHz, stereo.
//!
//! AAC and MP3 by Symphonia (which the soundboard reads sound files with), Opus by the decoder calls use.
//! AAC in more channels than two is Windows' own to decode, on Windows.

use std::collections::VecDeque;

use symphonia::core::audio::{Channels, SampleBuffer};
use symphonia::core::codecs::{CODEC_TYPE_AAC, CODEC_TYPE_MP3, CodecParameters, Decoder, DecoderOptions};
use symphonia::core::errors::Error as SymErr;
use symphonia::core::formats::Packet;

use super::mp4::{Codec, Track};
use crate::audio::resample::Resampler;

pub struct Sound {
    how: How,
    track: Track,
    /// From its own rate to 48 kHz, each side (made with the first of it).
    rate: Option<(u32, Resampler, Resampler)>,
    /// What came of the last piece.
    out: Vec<f32>,
    sides: [Vec<f32>; 2],
    made: [Vec<f32>; 2],
    /// When the pieces it's been given and hasn't given back are heard.
    held: VecDeque<i64>,
    /// Pieces in a row that couldn't be read.
    bad: u32,
}

enum How {
    Symphonia(Box<dyn Decoder>),
    Opus(opus::Decoder, Vec<f32>),
    #[cfg(windows)]
    Media(super::media::Sounds),
}

impl Sound {
    /// For the sound of `track`, or why there won't be any.
    pub fn new(track: &Track) -> Result<Sound, String> {
        let head = Track { pieces: Vec::new(), ..track.clone() };
        Ok(Sound { how: how(track)?, track: head, rate: None, out: Vec::new(), sides: Default::default(), made: Default::default(), held: VecDeque::new(), bad: 0 })
    }

    /// The next piece, heard from `when` on, and what comes of it: when that's heard, and the sound itself,
    /// 48 kHz, left and right after one another. (Nothing, for one that's damaged. And Windows' decoder
    /// holds each back till the next one's come: what comes then is the one before.)
    pub fn push(&mut self, piece: &[u8], when: i64) -> Result<(i64, &[f32]), String> {
        self.out.clear();
        self.held.push_back(when);
        let (rate, got) = match self.decode(piece) {
            Ok(got) => got,
            Err(e) => {
                self.held.pop_back();
                self.bad += 1;
                return if self.bad > 50 { Err(e) } else { Ok((when, &self.out)) };
            }
        };
        if !got {
            if !self.holds_back() {
                self.held.clear();
            }
            return Ok((when, &self.out));
        }
        let when = self.held.pop_front().unwrap_or(when);
        // (Damaged too: brought to 48 kHz, a moment of a sound that says it's one a second would be a gigabyte.)
        if !(2_000..=768_000).contains(&rate) {
            self.bad += 1;
            return if self.bad > 50 { Err("it's at no rate sound comes at".into()) } else { Ok((when, &self.out)) };
        }
        self.bad = 0;
        if self.rate.as_ref().is_none_or(|r| r.0 != rate) {
            self.rate = Some((rate, Resampler::new(rate, 48_000), Resampler::new(rate, 48_000)));
        }
        let Some((_, l, r)) = &mut self.rate else { return Ok((when, &self.out)) };
        for (side, rs) in [l, r].into_iter().enumerate() {
            self.made[side].clear();
            rs.process(&self.sides[side], &mut self.made[side]);
        }
        let n = self.made[0].len().min(self.made[1].len());
        self.out.reserve(2 * n);
        for i in 0..n {
            self.out.push(self.made[0][i]);
            self.out.push(self.made[1][i]);
        }
        Ok((when, &self.out))
    }

    fn holds_back(&self) -> bool {
        #[cfg(windows)]
        return matches!(self.how, How::Media(_));
        #[cfg(not(windows))]
        false
    }

    /// A piece into its two sides at its own rate: that rate, and whether anything came.
    fn decode(&mut self, piece: &[u8]) -> Result<(u32, bool), String> {
        let [left, right] = &mut self.sides;
        left.clear();
        right.clear();
        match &mut self.how {
            How::Symphonia(d) => {
                let got = d.decode(&Packet::new_from_slice(0, 0, 0, piece)).map_err(|e| e.to_string())?;
                let spec = *got.spec();
                if got.frames() == 0 {
                    return Ok((spec.rate, false));
                }
                let mut b = SampleBuffer::<f32>::new(got.capacity() as u64, spec);
                b.copy_interleaved_ref(got);
                fold(b.samples(), spec.channels.count(), left, right);
                Ok((spec.rate, true))
            }
            How::Opus(d, room) => {
                let n = d.decode_float(piece, room, false).map_err(|e| e.to_string())?;
                fold(&room[..2 * n], 2, left, right);
                Ok((48_000, n > 0))
            }
            #[cfg(windows)]
            How::Media(m) => {
                let (rate, channels, all) = m.push(piece).map_err(|e| format!("{e:#}"))?;
                fold(&all, channels, left, right);
                Ok((rate, !all.is_empty()))
            }
        }
    }

    /// The next piece is from somewhere else in the film.
    pub fn reset(&mut self) {
        // (What's left in the last one mustn't run into it.)
        self.rate = None;
        self.held.clear();
        self.bad = 0;
        if let Ok(h) = how(&self.track) {
            self.how = h;
        }
    }
}

fn how(track: &Track) -> Result<How, String> {
    let aac = asc(&track.setup);
    match track.codec {
        Codec::Aac if aac.is_some_and(|a| a.2 <= 2 && a.2 > 0) || cfg!(not(windows)) => {
            let mut p = CodecParameters::new();
            p.for_codec(CODEC_TYPE_AAC).with_sample_rate(track.rate.max(1)).with_channels(sides(track.channels));
            if !track.setup.is_empty() {
                p.with_extra_data(track.setup.clone().into_boxed_slice());
            }
            make(&p, "AAC")
        }
        #[cfg(windows)]
        Codec::Aac => super::media::Sounds::new(track).map(How::Media).map_err(|e| format!("{e:#}")),
        Codec::Mp3 => {
            let mut p = CodecParameters::new();
            p.for_codec(CODEC_TYPE_MP3).with_sample_rate(track.rate.max(1)).with_channels(sides(track.channels));
            make(&p, "MP3")
        }
        // (Two channels at most: more are written another way.)
        Codec::Opus if track.setup.get(1).is_none_or(|c| *c <= 2) => {
            opus::Decoder::new(48_000, opus::Channels::Stereo).map(|d| How::Opus(d, vec![0.0; 2 * 5760])).map_err(|e| e.to_string())
        }
        c => Err(format!("{} sound can't be played here", c.name())),
    }
}

fn sides(n: u16) -> Channels {
    if n == 1 { Channels::FRONT_LEFT } else { Channels::FRONT_LEFT | Channels::FRONT_RIGHT }
}

fn make(p: &CodecParameters, what: &str) -> Result<How, String> {
    symphonia::default::get_codecs().make(p, &DecoderOptions::default()).map(How::Symphonia).map_err(|e| match e {
        SymErr::Unsupported(_) => format!("this kind of {what} sound can't be played here"),
        e => e.to_string(),
    })
}

/// An AAC stream's own few bytes: its kind, its rate, and how many channels it's in.
pub(crate) fn asc(b: &[u8]) -> Option<(u8, u32, u8)> {
    // (Before anything else: none at all would be moved up by all of its 64 bits. gorpnostic found that.)
    if b.len() < 2 {
        return None;
    }
    let bits = b.iter().take(8).fold(0u64, |n, x| (n << 8) | u64::from(*x)) << (8 * (8 - b.len().min(8)));
    let get = |at: u32, n: u32| (bits >> (64 - at - n)) & ((1 << n) - 1);
    let (kind, mut at) = if get(0, 5) == 31 { (32 + get(5, 6), 11) } else { (get(0, 5), 5) };
    const RATES: [u32; 13] = [96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 24_000, 22_050, 16_000, 12_000, 11_025, 8_000, 7_350];
    let i = get(at, 4);
    at += 4;
    let rate = if i == 15 {
        at += 24;
        get(at - 24, 24) as u32
    } else {
        *RATES.get(i as usize)?
    };
    // (7 means eight of them.)
    let channels = get(at, 4) as u8;
    Some((kind as u8, rate, if channels == 7 { 8 } else { channels }))
}

/// Samples of `n` channels, one after another, to left and right. (Middle and sides go into both a little
/// quieter, as every player does it, and the whole a little quieter for that, so it doesn't clip.)
pub(crate) fn fold(all: &[f32], n: usize, left: &mut Vec<f32>, right: &mut Vec<f32>) {
    const HALF: f32 = std::f32::consts::FRAC_1_SQRT_2;
    match n {
        0 => {}
        1 => {
            left.extend_from_slice(all);
            right.extend_from_slice(all);
        }
        2 => {
            for f in all.chunks_exact(2) {
                left.push(f[0]);
                right.push(f[1]);
            }
        }
        // (Front left and right, the middle, the low one, then pairs behind and beside.)
        n => {
            let full = 1.0 / (1.0 + HALF + if n > 4 { HALF } else { 0.0 });
            for f in all.chunks_exact(n) {
                let middle = f[2] * HALF;
                let (mut l, mut r) = (f[0] + middle, f[1] + middle);
                for pair in f.get(4..).unwrap_or(&[]).chunks_exact(2) {
                    l += pair[0] * HALF;
                    r += pair[1] * HALF;
                }
                left.push(l * full);
                right.push(r * full);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_aac_streams_few_bytes_say_what_it_is() {
        // As recorders write it: AAC-LC, 48 kHz, stereo; 44.1 kHz, one channel; 48 kHz, 5.1.
        assert_eq!(asc(&[0x11, 0x90]), Some((2, 48_000, 2)));
        assert_eq!(asc(&[0x12, 0x08]), Some((2, 44_100, 1)));
        assert_eq!(asc(&[0x11, 0xB0]), Some((2, 48_000, 6)));
        assert_eq!(asc(&[0x11]), None);
        assert_eq!(asc(&[]), None);
    }

    #[test]
    fn more_channels_fold_into_two() {
        let (mut l, mut r) = (Vec::new(), Vec::new());
        fold(&[0.5, -0.5, 0.25, 0.75], 1, &mut l, &mut r);
        assert!(l == r && l.len() == 4);
        (l, r) = Default::default();
        fold(&[0.1, 0.2, 0.3, 0.4], 2, &mut l, &mut r);
        assert_eq!((l.as_slice(), r.as_slice()), (&[0.1, 0.3][..], &[0.2, 0.4][..]));
        (l, r) = Default::default();
        // Everything at full: at full, and no louder. Only the left behind: only on the left.
        fold(&[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0], 6, &mut l, &mut r);
        assert!((l[0] - 1.0).abs() < 1e-6 && (r[0] - 1.0).abs() < 1e-6 && l[1] > 0.2 && r[1] == 0.0);
    }
}
