//! What a screen share says about itself to whoever's watching (0.16.24).
//!
//! "8 fps" on Gonz's share could have been a window sitting still or a capture that couldn't keep up,
//! and nothing on the watcher's side could tell which: finding out took commands run on his PC. So once
//! a second a share's sender puts a few words of how it's going in the video itself, where H.264 has a
//! place for a program's own notes (an SEI message, which every decoder passes over: older Pyrs show the
//! share as they always did). It's in the picture's own bytes, so it's encrypted with them, and only who's
//! watching can read it.

use serde::{Deserialize, Serialize};

/// Why a share sends fewer pictures than it's asked to.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// It doesn't: it's as it should be.
    #[default]
    Fine,
    /// Little moves on what's shared.
    Still,
    /// The screen shows more than can be captured of it (its graphics card is busy).
    Capture,
    /// What's captured can't be encoded in time.
    Encoder,
    /// The sharer's connection, or a watcher's, can't take more.
    Road,
    /// Something a newer Pyr has a word for.
    #[serde(other)]
    Else,
}

/// A second of a share, as its sender had it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Note {
    /// The sender's Pyr.
    pub pyr: String,
    pub why: Why,
    /// Pictures a second: captured, sent, asked for; and how many the monitor showed, if that was counted.
    pub came: u32,
    pub sent: u32,
    pub fps: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown: Option<u32>,
    /// What captures it ("windows", or "copy": `dupl`), what encodes it ("AMD"), and how that's asked.
    pub eyes: String,
    pub by: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub way: String,
    /// The size of what's shared.
    pub size: (u32, u32),
    /// The bitrate it's sent at and the one it's set to, kbit/s.
    pub kbps: u32,
    pub of_kbps: u32,
    /// What it's under that for (`adapt::RateControl::held_by`), and whose road that is (their session).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub road: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub whose: Option<u32>,
}

/// Pyr's own mark on such a note (a UUID).
const MARK: [u8; 16] = [0x50, 0x79, 0x72, 0x20, 0x73, 0x68, 0x61, 0x72, 0x65, 0x20, 0x6e, 0x6f, 0x74, 0x65, 0x20, 0x31];
/// A program's own note: SEI payload 5, in a NAL unit of type 6.
const OWN: u8 = 5;
const SEI: u8 = 6;
/// Longer than this isn't one of ours.
const MOST: usize = 2048;

/// Where each NAL unit in `data` (H.264, Annex B) is: (where its start code begins, where its first byte
/// is), up to the first that's part of a picture.
fn units(data: &[u8]) -> Vec<(usize, usize)> {
    let mut v = Vec::new();
    let mut i = 0;
    while i + 3 < data.len() {
        if data[i..i + 3] == [0, 0, 1] {
            v.push((if i > 0 && data[i - 1] == 0 { i - 1 } else { i }, i + 3));
            if matches!(data[i + 3] & 0x1f, 1..=5) {
                break;
            }
            i += 3;
        }
        i += 1;
    }
    v
}

impl Note {
    /// Puts it in `data`, a whole picture as it's sent, right before the picture itself.
    pub fn put_in(&self, data: &mut Vec<u8>) {
        let Ok(words) = serde_json::to_vec(self) else { return };
        let Some(at) = units(data).iter().find(|u| matches!(data[u.1] & 0x1f, 1..=5)).map(|u| u.0) else { return };
        let mut body = vec![OWN];
        let mut n = MARK.len() + words.len();
        while n >= 255 {
            body.push(255);
            n -= 255;
        }
        body.push(n as u8);
        body.extend_from_slice(&MARK);
        body.extend_from_slice(&words);
        body.push(0x80);
        // (Nothing in a NAL unit may look like the start of another.)
        let mut unit = vec![0, 0, 0, 1, SEI];
        let mut zeros = 0;
        for b in body {
            if zeros == 2 && b <= 3 {
                unit.push(3);
                zeros = 0;
            }
            zeros = if b == 0 { zeros + 1 } else { 0 };
            unit.push(b);
        }
        data.splice(at..at, unit);
    }

    /// The note in `data`, if there's one.
    pub fn read(data: &[u8]) -> Option<Note> {
        let all = units(data);
        for (i, (_, at)) in all.iter().enumerate() {
            let end = all.get(i + 1).map_or(data.len(), |n| n.0);
            if data[*at] & 0x1f != SEI || end - at > MOST {
                continue;
            }
            let (mut body, mut zeros) = (Vec::with_capacity(end - at), 0);
            for &b in &data[at + 1..end] {
                if zeros == 2 && b == 3 {
                    zeros = 0;
                    continue;
                }
                zeros = if b == 0 { zeros + 1 } else { 0 };
                body.push(b);
            }
            let Some((&OWN, mut rest)) = body.split_first() else { continue };
            let mut n = 0;
            while let Some((&b, on)) = rest.split_first() {
                (n, rest) = (n + b as usize, on);
                if b != 255 {
                    break;
                }
            }
            let Some(words) = rest.get(..n).and_then(|b| b.strip_prefix(&MARK)) else { continue };
            return serde_json::from_slice(words).ok();
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::codec::{H264Decoder, H264Encoder, to_i420};

    fn note() -> Note {
        Note {
            pyr: "0.16.24".into(),
            why: Why::Capture,
            came: 8,
            sent: 8,
            fps: 60,
            shown: Some(58),
            eyes: "windows".into(),
            by: "AMD".into(),
            way: "best".into(),
            size: (2560, 1440),
            kbps: 900,
            of_kbps: 6000,
            road: "viewer".into(),
            whose: Some(12),
        }
    }

    /// It's read back as it was written, and the video plays the same with it as without.
    #[test]
    fn a_shares_note_is_read_back_and_the_video_plays_the_same() {
        let mut enc = H264Encoder::new(true, 1_500_000, 30).unwrap();
        let (mut with, mut without) = (H264Decoder::new().unwrap(), H264Decoder::new().unwrap());
        let mut n = 0;
        for i in 0..20u64 {
            let Some(e) = enc.encode(&to_i420(&crate::video::capture::test_pattern(640, 360, i)).unwrap()).unwrap() else { continue };
            assert_eq!(Note::read(&e.data), None);
            let mut data = e.data.clone();
            // (In a keyframe, after what the decoder needs to start; and in the ones after it.)
            note().put_in(&mut data);
            assert!(data.len() > e.data.len() && data.len() < e.data.len() + 400);
            assert_eq!(Note::read(&data), Some(note()), "picture {i}");
            let (a, b) = (with.decode(&data, true).unwrap(), without.decode(&e.data, true).unwrap());
            assert_eq!(a.is_some(), b.is_some());
            if let (Some(a), Some(b)) = (a, b) {
                assert!(a.i420 == b.i420, "picture {i}");
                n += 1;
            }
        }
        assert!(n >= 15, "{n} shown");
    }

    #[test]
    fn a_note_from_a_newer_pyr_is_read_as_far_as_its_known() {
        let mut data = vec![0, 0, 0, 1, 0x65, 0x88, 0x84];
        let words = br#"{"pyr":"9.0.0","why":"the_moon","came":3,"new":[1,2]}"#;
        let mut unit = vec![0, 0, 0, 1, SEI, OWN, (MARK.len() + words.len()) as u8];
        unit.extend_from_slice(&MARK);
        unit.extend_from_slice(words);
        unit.push(0x80);
        data.splice(0..0, unit);
        let n = Note::read(&data).unwrap();
        assert_eq!((n.pyr.as_str(), n.why, n.came, n.sent), ("9.0.0", Why::Else, 3, 0));
    }

    /// Notes with zeros in them, other programs' notes, and bytes that are no note at all.
    #[test]
    fn only_pyrs_own_notes_are_read() {
        let mut n = note();
        n.by = "\0\0\0\u{1}\0\0\u{3} odd".into();
        let mut data = vec![0, 0, 1, 0x67, 1, 2, 0, 0, 1, 0x68, 3, 0, 0, 1, 0x41, 9, 9];
        n.put_in(&mut data);
        assert_eq!(Note::read(&data), Some(n));
        // (x264 writes one of these at the start of its videos.)
        let mut theirs = vec![0, 0, 0, 1, SEI, OWN, 20];
        theirs.extend_from_slice(&[7; 20]);
        theirs.extend_from_slice(&[0x80, 0, 0, 1, 0x65, 1]);
        assert_eq!(Note::read(&theirs), None);
        // Cut short anywhere, it's no note and no crash.
        for k in 0..data.len() {
            let _ = Note::read(&data[..k]);
        }
        assert_eq!(Note::read(&[]), None);
        // Nothing to put one in front of: left alone.
        let mut nothing = vec![0, 0, 0, 1, 0x67, 1];
        note().put_in(&mut nothing);
        assert_eq!(nothing, [0, 0, 0, 1, 0x67, 1]);
    }
}
