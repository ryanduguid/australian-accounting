// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Reads named members from a release archive as Python's tarfile and zipfile
//! did, refusing the formats a release archive never uses (PORTING.md lists
//! them).

use std::io::Read;
use std::path::Path;

use flate2::read::MultiGzDecoder;
use flate2::{Crc, Decompress, FlushDecompress, Status};

const BLOCK: usize = 512;
const END: &[u8] = b"PK\x05\x06";
/// The most a tar or a zip member may expand to: over 10 times a release
/// archive, which holds about 21 MB.
const LIMIT: usize = 256 << 20;

/// The data of each of `names` in `archive`, a .zip when `zip` is set and a
/// .tar.gz otherwise. A name held twice is refused (Python took the last).
pub(super) fn members(archive: &Path, zip: bool, names: [&str; 3]) -> Result<[Vec<u8>; 3], String> {
    let bytes = std::fs::read(archive).map_err(|why| why.to_string())?;
    let [a, b, c] = if zip {
        let (entries, start) = directory(&bytes)?;
        names.map(|name| {
            let entry = only(&entries, name, |e| &e.name)?;
            extract(&bytes, entry, &entries, start)
        })
    } else {
        let mut tar = Vec::new();
        MultiGzDecoder::new(&bytes[..])
            .take(LIMIT as u64 + 1)
            .read_to_end(&mut tar)
            .map_err(|why| format!("not a gzip file: {why}"))?;
        if tar.len() > LIMIT {
            return Err("the tar is larger than 256 MiB".into());
        }
        let members = tar_members(&tar)?;
        names.map(|name| only(&members, name, |m| &m.name)?.data(&tar))
    };
    Ok([a?, b?, c?])
}

/// The one item of `items` named `name`.
fn only<'a, T>(items: &'a [T], name: &str, of: impl Fn(&T) -> &[u8]) -> Result<&'a T, String> {
    let mut found = items.iter().filter(|item| of(item) == name.as_bytes());
    let item = found
        .next()
        .ok_or_else(|| format!("no member named {name}"))?;
    if found.next().is_some() {
        return Err(format!("more than one member named {name}"));
    }
    Ok(item)
}

/// Refuses an absolute name or one with a `..` part. No path is built from a
/// member name, but a release archive never holds one.
fn safe(name: &[u8]) -> Result<(), String> {
    let absolute = name.starts_with(b"/") || name.starts_with(b"\\") || name.get(1) == Some(&b':');
    if absolute
        || name
            .split(|&b| b == b'/' || b == b'\\')
            .any(|part| part == b"..")
    {
        return Err(format!(
            "unsafe member name {}",
            String::from_utf8_lossy(name)
        ));
    }
    Ok(())
}

struct Member {
    name: Vec<u8>,
    kind: u8,
    start: usize,
    size: u64,
}

impl Member {
    fn data(&self, tar: &[u8]) -> Result<Vec<u8>, String> {
        match self.kind {
            b'1' | b'2' => Err(format!("{} is a link", String::from_utf8_lossy(&self.name))),
            b'3'..=b'6' => Err(format!(
                "{} holds no data",
                String::from_utf8_lossy(&self.name)
            )),
            // `tar_members` refused data that runs past the end.
            _ => Ok(tar[self.start..][..self.size as usize].to_vec()),
        }
    }
}

/// The members of a tar archive. As in Python, a bad header after the first
/// ends the archive and data or padding that runs past its end refuses it.
/// Long-name, PAX and sparse headers and unsafe names are refused.
fn tar_members(tar: &[u8]) -> Result<Vec<Member>, String> {
    let mut members = Vec::new();
    let mut pos = 0;
    loop {
        let (name, kind, size) = match header(tar, pos) {
            Ok(Some(header)) => header,
            Err(why) if pos == 0 => return Err(why),
            Ok(None) | Err(_) => return Ok(members),
        };
        if b"LKSxXg".contains(&kind) {
            return Err(format!(
                "unsupported tar header type {:?}",
                char::from(kind)
            ));
        }
        let start = pos + BLOCK;
        pos = start;
        // Python skips the data of regular files and of unknown types only.
        if !(b'1'..=b'6').contains(&kind) {
            let blocks = size.div_ceil(BLOCK as u64).saturating_mul(BLOCK as u64);
            pos = pos.saturating_add(usize::try_from(blocks).unwrap_or(usize::MAX));
        }
        // Python reads the byte before the next header, so the last member's
        // data and padding must be whole.
        if pos > tar.len() {
            return Err("unexpected end of data".into());
        }
        safe(&name)?;
        members.push(Member {
            name,
            kind,
            start,
            size,
        });
    }
}

/// The name, type and size in the header at `pos`, or `None` at an end block.
fn header(tar: &[u8], pos: usize) -> Result<Option<(Vec<u8>, u8, u64)>, String> {
    let block = tar
        .get(pos..pos.saturating_add(BLOCK))
        .ok_or("empty or truncated tar header")?;
    if block.iter().all(|&b| b == 0) {
        return Ok(None);
    }
    let sum = |signed: bool| -> i64 {
        let byte = |(i, &b): (usize, &u8)| match i {
            148..156 => 32,
            _ if signed => i64::from(b as i8),
            _ => i64::from(b),
        };
        block.iter().enumerate().map(byte).sum()
    };
    let checksum = number(&block[148..156])?;
    if checksum != sum(false) as u64 && checksum != sum(true) as u64 {
        return Err("bad tar header checksum".into());
    }
    for field in [100..108, 108..116, 116..124, 136..148, 329..337, 337..345] {
        number(&block[field])?;
    }
    let size = number(&block[124..136])?;
    let mut name = text(&block[..100]).to_vec();
    let mut kind = block[156];
    if kind == 0 && name.ends_with(b"/") {
        kind = b'5';
    }
    if kind == b'5' {
        name.truncate(name.iter().rposition(|&b| b != b'/').map_or(0, |i| i + 1));
    }
    let prefix = text(&block[345..500]);
    if !prefix.is_empty() {
        name = [prefix, b"/", &name].concat();
    }
    Ok(Some((name, kind, size)))
}

/// The bytes of a header field before its first NUL.
fn text(field: &[u8]) -> &[u8] {
    field.split(|&b| b == 0).next().unwrap_or(field)
}

/// A header number: octal digits padded with spaces or NULs, or positive
/// base-256. Python's other spellings (underscores, `0o`, a sign) are refused.
fn number(field: &[u8]) -> Result<u64, String> {
    let bad = || "invalid tar header number".to_string();
    if field[0] == 0o200 {
        return field[1..]
            .iter()
            .try_fold(0u64, |n, &b| n.checked_mul(256).map(|n| n | u64::from(b)))
            .ok_or_else(bad);
    }
    let digits = std::str::from_utf8(text(field)).map_err(|_| bad())?;
    let digits = digits.trim_matches(|c| matches!(c, ' ' | '\t'..='\r' | '\x1c'..='\x1f'));
    if digits.is_empty() {
        return Ok(0);
    }
    if !digits.bytes().all(|b| (b'0'..=b'7').contains(&b)) {
        return Err(bad());
    }
    // At most 12 octal digits: no overflow.
    Ok(digits.bytes().fold(0, |n, b| n * 8 + u64::from(b - b'0')))
}

struct Entry {
    /// The name as Python's ZipInfo keeps it: cut at the first NUL.
    name: Vec<u8>,
    raw: Vec<u8>,
    flags: u16,
    method: u16,
    crc: u32,
    packed: u64,
    size: u64,
    offset: i64,
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// Up to `len` bytes of `bytes` from `at`, as a short read gives them.
fn take(bytes: &[u8], at: usize, len: usize) -> &[u8] {
    let at = at.min(bytes.len());
    &bytes[at..at.saturating_add(len).min(bytes.len())]
}

/// The end record's position, found as Python's `_EndRecData` finds it.
fn end_record(bytes: &[u8]) -> Option<usize> {
    let tail = bytes.len().checked_sub(22)?;
    if bytes[tail..].starts_with(END) && bytes[tail..].ends_with(&[0, 0]) {
        return Some(tail);
    }
    let from = bytes.len().saturating_sub((1 << 16) + 22);
    let at = from + bytes[from..].windows(4).rposition(|w| w == END)?;
    (at <= tail).then_some(at)
}

/// The central directory's entries and where it starts.
fn directory(bytes: &[u8]) -> Result<(Vec<Entry>, i64), String> {
    let end = end_record(bytes).ok_or("File is not a zip file")?;
    if end >= 20 && bytes[end - 20..].starts_with(b"PK\x06\x07") {
        return Err("ZIP64 archives are not read".into());
    }
    let size = u32_at(bytes, end + 12) as usize;
    let start = end
        .checked_sub(size)
        .ok_or("Bad offset for central directory")?;
    let concat = start as i64 - i64::from(u32_at(bytes, end + 16));
    let directory = &bytes[start..end];
    let mut entries = Vec::new();
    let mut pos = 0;
    while pos < size {
        let fixed = take(directory, pos, 46);
        if fixed.len() != 46 {
            return Err("Truncated central directory".into());
        }
        if !fixed.starts_with(b"PK\x01\x02") {
            return Err("Bad magic number for central directory".into());
        }
        let [name, extra, comment] = [28, 30, 32].map(|at| u16_at(fixed, at) as usize);
        let raw = take(directory, pos + 46, name).to_vec();
        let flags = u16_at(fixed, 8);
        if fixed[6] > 63 || !take(directory, pos + 46 + name, extra).is_empty() {
            return Err("zip version or extra field not read".into());
        }
        if flags & 0x800 != 0 && std::str::from_utf8(&raw).is_err() {
            return Err("a member name is not UTF-8".into());
        }
        safe(text(&raw))?;
        entries.push(Entry {
            name: text(&raw).to_vec(),
            raw,
            flags,
            method: u16_at(fixed, 10),
            crc: u32_at(fixed, 16),
            packed: u64::from(u32_at(fixed, 20)),
            size: u64::from(u32_at(fixed, 24)),
            offset: i64::from(u32_at(fixed, 42)) + concat,
        });
        pos += 46 + name + extra + comment;
    }
    Ok((entries, start as i64))
}

/// The data of `entry`, read and checked as Python's `ZipFile.read` did.
/// A member whose header another record shares, or that is declared or
/// expands past `LIMIT`, is refused.
fn extract(bytes: &[u8], entry: &Entry, entries: &[Entry], start: i64) -> Result<Vec<u8>, String> {
    if entries.iter().filter(|e| e.offset == entry.offset).count() > 1 {
        return Err("two directory records share one member header".into());
    }
    let size = entry.size as usize;
    if size > LIMIT {
        return Err("a member is larger than 256 MiB".into());
    }
    let data = local_data(bytes, entry)?;
    let next = entries
        .iter()
        .map(|e| e.offset)
        .filter(|&o| o > entry.offset)
        .min();
    // Python 3.12 and later refuse a member that runs into the next one.
    if data as i64 + entry.packed as i64 > next.unwrap_or(start) {
        return Err("Overlapped entries (possible zip bomb)".into());
    }
    let packed = usize::try_from(entry.packed).unwrap_or(usize::MAX);
    let available = take(bytes, data, packed);
    let short = available.len() < packed;
    if packed > 0 && available.is_empty() {
        return Err("unexpected end of data".into());
    }
    let (mut out, ended) = match entry.method {
        0 => (available.to_vec(), false),
        8 => inflate(available)?,
        _ => return Err(format!("compression method {} is not read", entry.method)),
    };
    if out.len() > LIMIT {
        return Err("a member is larger than 256 MiB".into());
    }
    // Python reads a short member on until its stream or its declared size ends.
    if short && !ended && out.len() < size {
        return Err("unexpected end of data".into());
    }
    out.truncate(size);
    let mut crc = Crc::new();
    crc.update(&out);
    if crc.sum() != entry.crc {
        return Err(format!(
            "Bad CRC-32 for file {}",
            String::from_utf8_lossy(&entry.name)
        ));
    }
    Ok(out)
}

/// Where `entry`'s data starts, once its local header matches its record.
fn local_data(bytes: &[u8], entry: &Entry) -> Result<usize, String> {
    let at = usize::try_from(entry.offset).map_err(|_| "negative member offset")?;
    let header = take(bytes, at, 30);
    if header.len() != 30 {
        return Err("Truncated file header".into());
    }
    if !header.starts_with(b"PK\x03\x04") {
        return Err("Bad magic number for file header".into());
    }
    let (name, extra) = (u16_at(header, 26) as usize, u16_at(header, 28) as usize);
    let local = take(bytes, at + 30, name);
    let local_utf8 = u16_at(header, 6) & 0x800 != 0;
    if local_utf8 && std::str::from_utf8(local).is_err() {
        return Err("the member's header name is not UTF-8".into());
    }
    let same_decoding = entry.raw.is_ascii() || local_utf8 == (entry.flags & 0x800 != 0);
    if local != entry.raw || !same_decoding {
        return Err("File name in directory and header differ".into());
    }
    if entry.flags & 0x61 != 0 {
        return Err("encrypted or patched members are not read".into());
    }
    Ok(at + 30 + name + extra)
}

/// Raw deflate `data`: the output and whether the stream ended. As Python
/// did, it inflates the whole stream whatever size the member declares, so a
/// fault anywhere refuses it; it stops only once the output passes `LIMIT`.
fn inflate(data: &[u8]) -> Result<(Vec<u8>, bool), String> {
    let mut inflater = Decompress::new(false);
    let mut out = Vec::new();
    loop {
        out.reserve(1 << 16);
        let before = (inflater.total_in(), inflater.total_out());
        let input = &data[inflater.total_in() as usize..];
        let status = inflater
            .decompress_vec(input, &mut out, FlushDecompress::None)
            .map_err(|why| format!("Error -3 while decompressing data: {why}"))?;
        if status == Status::StreamEnd {
            return Ok((out, true));
        }
        if out.len() > LIMIT || (inflater.total_in(), inflater.total_out()) == before {
            return Ok((out, false));
        }
    }
}
