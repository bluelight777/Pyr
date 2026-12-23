//! Making a release's patches (examples/parts.rs): on the machine that builds it, never in Pyr.

use std::io::{self, Cursor, Read, Write};

use lzma_rust2::{LzmaOptions, LzmaWriter};
use qbsdiff::Bsdiff;

use crate::patch::{HEADER, MAGIC, put, unpacked, unsigned};

/// Packs `bytes` as a file of the list comes (.lzma, in a window of 64 MB at the most).
pub fn pack(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let mut o = LzmaOptions::with_preset(9);
    o.dict_size = (bytes.len() as u32).clamp(4096, 64 << 20);
    o.nice_len = LzmaOptions::NICE_LEN_MAX;
    let mut w = LzmaWriter::new_use_header(Vec::new(), &o, Some(bytes.len() as u64))?;
    w.write_all(bytes)?;
    Ok(w.finish()?)
}

/// Unpacks what [`pack`] packed.
pub fn unpack(packed: &[u8]) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    unpacked(packed)?.read_to_end(&mut out)?;
    Ok(out)
}

/// The patch that makes `new` out of `old` (see `patch`).
pub fn patch(old: &[u8], new: &[u8]) -> io::Result<Vec<u8>> {
    // bsdiff finds what's kept; its three streams are taken out of its own format (packed with bzip2, its
    // numbers eight bytes each) and packed better.
    let mut raw = Vec::new();
    Bsdiff::new(old, new).compare(Cursor::new(&mut raw))?;
    let (ctrl, diff, extra) = bsdiff_streams(&raw)?;
    let mut steps = Vec::new();
    for t in ctrl.as_chunks::<24>().0 {
        let n = |i: usize| off_t(t[i * 8..i * 8 + 8].try_into().expect("eight bytes"));
        let (take, new, on) = (n(0), n(1), n(2));
        if take < 0 || new < 0 {
            return Err(io::Error::other("bsdiff's step goes backwards"));
        }
        put(&mut steps, take as u64);
        put(&mut steps, new as u64);
        put(&mut steps, unsigned(on));
    }
    let (steps, diff, extra) = (pack(&steps)?, pack(&diff)?, pack(&extra)?);
    let mut out = Vec::with_capacity(HEADER + steps.len() + diff.len() + extra.len());
    out.extend_from_slice(MAGIC);
    for n in [new.len(), steps.len(), diff.len()] {
        out.extend_from_slice(&(n as u64).to_le_bytes());
    }
    out.extend_from_slice(&steps);
    out.extend_from_slice(&diff);
    out.extend_from_slice(&extra);
    Ok(out)
}

/// bsdiff's numbers: eight bytes, the sign in the top bit.
fn off_t(b: [u8; 8]) -> i64 {
    let n = (u64::from_le_bytes(b) & !(1 << 63)) as i64;
    if b[7] & 0x80 != 0 { -n } else { n }
}

/// "BSDIFF40", how long the first two streams are packed, the new file's size, then the three.
fn bsdiff_streams(raw: &[u8]) -> io::Result<(Vec<u8>, Vec<u8>, Vec<u8>)> {
    let odd = || io::Error::other("bsdiff's patch isn't in its format");
    if raw.len() < 32 || &raw[..8] != b"BSDIFF40" {
        return Err(odd());
    }
    let n = |at: usize| usize::try_from(off_t(raw[at..at + 8].try_into().expect("eight bytes"))).map_err(|_| odd());
    let (c, d) = (n(8)?, n(16)?);
    let rest = &raw[32..];
    if c.checked_add(d).is_none_or(|n| n > rest.len()) {
        return Err(odd());
    }
    let un = |b: &[u8]| -> io::Result<Vec<u8>> {
        let mut v = Vec::new();
        bzip2::read::BzDecoder::new(b).read_to_end(&mut v)?;
        Ok(v)
    };
    Ok((un(&rest[..c])?, un(&rest[c..c + d])?, un(&rest[c + d..])?))
}
