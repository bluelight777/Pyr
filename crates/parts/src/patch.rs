//! A patch: what makes a new file out of an old one.
//!
//! The way of Colin Percival's bsdiff: the new file is stretches of the old one with small differences
//! added to them, byte by byte, and new bytes between them. A program changes so from one version to the
//! next: its code moves along, and the addresses in it all over change by the same few numbers. Of a new
//! pyr.exe's 114 MB nearly all of the differences are zero, and what's left packs into 5.
//!
//! ```text
//! "pyrpatch"        8 bytes
//! the new file's size, and how long each of the first two parts is packed: 3 u64, little endian
//! the steps         (.lzma) for each: how much of the old file, how many new bytes, how far to move on in the
//!                   old file after them; numbers of 7 bits a byte, the last one's sign in its lowest bit
//! the differences   (.lzma) a byte for each byte taken from the old file
//! the new bytes     (.lzma)
//! ```

use std::io::{self, Read, Write};

use lzma_rust2::LzmaReader;

pub(crate) const MAGIC: &[u8; 8] = b"pyrpatch";
pub(crate) const HEADER: usize = 32;
/// What unpacking may take in memory (KiB): a patch is packed with a window of 64 MB at the most.
const MOST_MEMORY: u32 = 80 * 1024;
/// How much is worked on at a time.
const CHUNK: usize = 64 * 1024;

fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("the patch isn't right: {what}"))
}

fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().expect("eight bytes"))
}

/// How big the file it makes is, as the patch says.
pub fn new_size(patch: &[u8]) -> io::Result<u64> {
    if patch.len() < HEADER || &patch[..8] != MAGIC {
        return Err(bad("it doesn't start as one"));
    }
    Ok(u64_at(patch, 8))
}

/// Makes the new file out of `old`, into `out`. `most`: the new file's size at the most (a patch that would
/// make more is refused before anything's written). Whether it's the right file is for the caller to see, by
/// its SHA-256.
pub fn apply(old: &[u8], patch: &[u8], most: u64, out: &mut impl Write) -> io::Result<u64> {
    let size = new_size(patch)?;
    if size > most {
        return Err(bad("it makes a bigger file than it should"));
    }
    let rest = &patch[HEADER..];
    let steps_end = usize::try_from(u64_at(patch, 16)).ok().filter(|n| *n <= rest.len()).ok_or_else(|| bad("it's cut short"))?;
    let diff_end = usize::try_from(u64_at(patch, 24)).ok().and_then(|n| n.checked_add(steps_end)).filter(|n| *n <= rest.len()).ok_or_else(|| bad("it's cut short"))?;
    let mut steps = Numbers(io::BufReader::with_capacity(16 * 1024, unpacked(&rest[..steps_end])?));
    let mut diff = unpacked(&rest[steps_end..diff_end])?;
    let mut fresh = unpacked(&rest[diff_end..])?;
    let mut buf = vec![0u8; CHUNK];
    let (mut made, mut at) = (0u64, 0u64);
    while made < size {
        let (take, new, on) = (steps.next()?, steps.next()?, steps.next()?);
        // (One that makes nothing only moves on. They can't go on for ever: the steps run out.)
        if take.checked_add(new).is_none_or(|n| n > size - made) {
            return Err(bad("a step goes past the new file's end"));
        }
        // A stretch of the old file, with the differences added.
        let stretch = usize::try_from(at).ok().zip(usize::try_from(take).ok()).and_then(|(a, n)| old.get(a..a.checked_add(n)?)).ok_or_else(|| bad("a step goes past the old file's end"))?;
        for part in stretch.chunks(CHUNK) {
            let b = &mut buf[..part.len()];
            diff.read_exact(b)?;
            for (d, o) in b.iter_mut().zip(part) {
                *d = d.wrapping_add(*o);
            }
            out.write_all(b)?;
        }
        // The new bytes.
        let mut left = new;
        while left > 0 {
            let b = &mut buf[..left.min(CHUNK as u64) as usize];
            fresh.read_exact(b)?;
            out.write_all(b)?;
            left -= b.len() as u64;
        }
        made += take + new;
        at = (at + take).checked_add_signed(signed(on)).ok_or_else(|| bad("a step goes before the old file's start"))?;
    }
    Ok(made)
}

/// A packed part (.lzma), unpacked as it's read.
pub(crate) fn unpacked(packed: &[u8]) -> io::Result<LzmaReader<&[u8]>> {
    LzmaReader::new_mem_limit(packed, MOST_MEMORY, None)
}

/// The steps' numbers: 7 bits a byte, the lowest first, a byte's top bit saying there's another.
struct Numbers<R>(R);

impl<R: Read> Numbers<R> {
    fn next(&mut self) -> io::Result<u64> {
        let mut n = 0u64;
        for shift in (0..64).step_by(7) {
            let mut b = [0u8];
            self.0.read_exact(&mut b)?;
            let bits = u64::from(b[0] & 0x7f);
            if shift == 63 && bits > 1 {
                break;
            }
            n |= bits << shift;
            if b[0] & 0x80 == 0 {
                return Ok(n);
            }
        }
        Err(bad("a step's number is too long"))
    }
}

/// A number whose sign is in its lowest bit.
fn signed(n: u64) -> i64 {
    (n >> 1) as i64 ^ -((n & 1) as i64)
}

#[cfg(feature = "make")]
pub(crate) fn unsigned(n: i64) -> u64 {
    ((n << 1) ^ (n >> 63)) as u64
}

#[cfg(feature = "make")]
pub(crate) fn put(out: &mut Vec<u8>, mut n: u64) {
    while n >= 0x80 {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

#[cfg(all(test, feature = "make"))]
mod tests {
    use super::*;
    use crate::make;

    /// Bytes like any other, the same every time.
    pub(crate) fn bytes(n: usize, mut seed: u64) -> Vec<u8> {
        (0..n)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                (seed >> 24) as u8
            })
            .collect()
    }

    fn there_and_back(old: &[u8], new: &[u8]) -> usize {
        let patch = make::patch(old, new).unwrap();
        assert_eq!(new_size(&patch).unwrap(), new.len() as u64);
        let mut out = Vec::new();
        assert_eq!(apply(old, &patch, new.len() as u64, &mut out).unwrap(), new.len() as u64);
        assert!(out == new, "{} bytes from {}", new.len(), old.len());
        patch.len()
    }

    #[test]
    fn numbers_go_there_and_back() {
        let all = [0u64, 1, 127, 128, 300, 16_383, 16_384, u32::MAX as u64, 1 << 62, u64::MAX];
        let mut b = Vec::new();
        for n in all {
            put(&mut b, n);
        }
        let mut r = Numbers(&b[..]);
        for n in all {
            assert_eq!(r.next().unwrap(), n);
        }
        assert!(r.next().is_err(), "nothing left");
        // Eleven bytes that go on, and one more bit than there's room for.
        assert!(Numbers(&[0xffu8; 12][..]).next().is_err());
        assert!(Numbers(&[0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x02][..]).next().is_err());
        for n in [0i64, 1, -1, 2, -2, 1_000_000, -1_000_000, i64::MAX, i64::MIN] {
            assert_eq!(signed(unsigned(n)), n);
        }
    }

    /// A program changed as programs are: bytes put in here and there, some gone, addresses all over off by
    /// the same few numbers, a stretch moved. The patch is a small part of it.
    #[test]
    fn a_program_from_the_last_one() {
        let old = bytes(400_000, 7);
        let mut new = old.clone();
        for i in (1_000..390_000).step_by(97) {
            new[i] = new[i].wrapping_add(0x20);
        }
        new.splice(50_000..50_000, bytes(700, 8));
        new.drain(200_000..201_000);
        let moved: Vec<u8> = new.drain(300_000..320_000).collect();
        new.splice(100_000..100_000, moved);
        let n = there_and_back(&old, &new);
        assert!(n < 12_000, "{n} bytes");
    }

    #[test]
    fn any_two_files() {
        let (a, b) = (bytes(5_000, 1), bytes(9_000, 2));
        there_and_back(&a, &a);
        there_and_back(&a, &b);
        there_and_back(&b, &a);
        there_and_back(&[], &a);
        there_and_back(&a, &[]);
        there_and_back(&[], &[]);
        there_and_back(b"x", b"y");
        there_and_back(&vec![0; 200_000], &vec![0; 300_001]);
        for i in 0..40 {
            let old = bytes(1 + i * 37, 100 + i as u64);
            let mut new = old.clone();
            let at = i * 11 % old.len();
            new.splice(at..(at + i).min(old.len()), bytes(i * 5, 200 + i as u64));
            there_and_back(&old, &new);
        }
    }

    /// A patch that's damaged, cut short, or of another file: an error or another file (which its SHA-256
    /// shows), never a panic, never more than was asked for, never without end.
    #[test]
    fn a_damaged_patch_does_no_harm() {
        let old = bytes(60_000, 3);
        let mut new = old.clone();
        new.splice(20_000..20_500, bytes(3_000, 4));
        for i in (0..new.len()).step_by(331) {
            new[i] ^= 5;
        }
        let good = make::patch(&old, &new).unwrap();
        let most = new.len() as u64;
        let run = |p: &[u8]| {
            let mut out = Vec::new();
            let done = apply(&old, p, most, &mut out);
            assert!(out.len() as u64 <= most);
            done.is_ok() && out == new
        };
        assert!(run(&good));
        for cut in (0..good.len()).step_by(13) {
            assert!(!run(&good[..cut]), "cut at {cut}");
        }
        let mut same = 0;
        for i in 0..good.len() {
            for flip in [0x01u8, 0x80, 0xff] {
                let mut p = good.clone();
                p[i] ^= flip;
                same += run(&p) as usize;
            }
        }
        // (A few bits don't matter: how big a window it was packed in, and what's past the last byte that counts.)
        assert!(same * 100 < good.len() * 3, "{same} damaged patches of {} made the right file", good.len() * 3);
        // Of another file: not this one.
        let mut out = Vec::new();
        assert!(apply(&old[..30_000], &good, most, &mut out).is_err());
        // More than was asked for: refused before anything's written.
        let mut out = Vec::new();
        assert!(apply(&old, &good, most - 1, &mut out).is_err() && out.is_empty());
    }
}
