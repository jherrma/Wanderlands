//! The container of a save: a tar archive in the POSIX ustar layout
//! (IEEE Std 1003.1, "pax" utility, ustar interchange format), of plain
//! files only (`game-mechanics/SAVING.md`, Save file).
//!
//! Only what a save needs is written and read: regular files with names of
//! at most 100 bytes, no owner, no time (so the same world gives the same
//! bytes) and the archive's end of two empty blocks. Reading checks every
//! header's checksum, and a damaged header is skipped: the scan goes on at
//! the next block that is a whole, valid header, so the entries after it are
//! still found.

use std::io::{self, Read, Seek, SeekFrom, Write};

/// The size of one tar block. Headers take one block; data is padded to
/// whole blocks.
pub const BLOCK: u64 = 512;

/// The longest entry name the plain ustar name field holds.
const NAME_LEN: usize = 100;
/// The largest size the 11 octal digits of the size field hold.
const MAX_SIZE: u64 = 0o77_777_777_777;

/// Field offsets and lengths of the ustar header.
const MODE: (usize, usize) = (100, 8);
const UID: (usize, usize) = (108, 8);
const GID: (usize, usize) = (116, 8);
const SIZE: (usize, usize) = (124, 12);
const MTIME: (usize, usize) = (136, 12);
const CHECKSUM: (usize, usize) = (148, 8);
const TYPEFLAG: usize = 156;
const MAGIC: (usize, usize) = (257, 6);
const VERSION: (usize, usize) = (263, 2);

/// Writes one regular file entry: its header, its data and the padding to a
/// whole block.
pub fn write_entry(out: &mut impl Write, name: &str, data: &[u8]) -> io::Result<()> {
    let size = data.len() as u64;
    if name.is_empty() || name.len() > NAME_LEN || name.contains('\0') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("tar entry name {name:?} does not fit the header"),
        ));
    }
    if size > MAX_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("tar entry {name} is too large"),
        ));
    }
    let mut header = [0u8; BLOCK as usize];
    header[..name.len()].copy_from_slice(name.as_bytes());
    put_octal(&mut header, MODE, 0o644);
    put_octal(&mut header, UID, 0);
    put_octal(&mut header, GID, 0);
    put_octal(&mut header, SIZE, size);
    put_octal(&mut header, MTIME, 0);
    header[TYPEFLAG] = b'0';
    header[MAGIC.0..MAGIC.0 + MAGIC.1].copy_from_slice(b"ustar\0");
    header[VERSION.0..VERSION.0 + VERSION.1].copy_from_slice(b"00");
    let sum = checksum(&header);
    // Six octal digits, a NUL and a space, as the format gives it.
    let field = format!("{sum:06o}\0 ");
    header[CHECKSUM.0..CHECKSUM.0 + CHECKSUM.1].copy_from_slice(field.as_bytes());
    out.write_all(&header)?;
    out.write_all(data)?;
    out.write_all(&vec![0u8; padding(size) as usize])?;
    Ok(())
}

/// Writes the end of the archive: two empty blocks.
pub fn write_end(out: &mut impl Write) -> io::Result<()> {
    out.write_all(&[0u8; 2 * BLOCK as usize])
}

/// One entry found in an archive: its name and where its data lies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedEntry {
    pub name: String,
    /// Where the data starts, from the start of the archive.
    pub offset: u64,
    pub size: u64,
}

/// What a scan of an archive found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scan {
    /// The entries, in the order they lie in the archive.
    pub entries: Vec<ScannedEntry>,
    /// The offsets of blocks that should have been a header but were not a
    /// valid one. Each was skipped.
    pub bad_headers: Vec<u64>,
    /// Whether the archive ends inside an entry's data, or without its end
    /// blocks.
    pub cut_off: bool,
}

/// Lists the entries of an archive without reading their data: each
/// header is read and the data behind it is skipped.
pub fn scan<R: Read + Seek>(input: &mut R) -> io::Result<Scan> {
    let length = input.seek(SeekFrom::End(0))?;
    let mut scan = Scan::default();
    let mut at = 0u64;
    let mut block = [0u8; BLOCK as usize];
    loop {
        if at.saturating_add(BLOCK) > length {
            scan.cut_off = true;
            return Ok(scan);
        }
        input.seek(SeekFrom::Start(at))?;
        input.read_exact(&mut block)?;
        if block.iter().all(|&b| b == 0) {
            if scan.bad_headers.is_empty() {
                return Ok(scan);
            }
            // After a damaged header an empty block may be padding of the
            // lost entry; only the end of the file ends the search.
            at += BLOCK;
            continue;
        }
        let Some(header) = parse_header(&block) else {
            scan.bad_headers.push(at);
            at += BLOCK;
            continue;
        };
        let data = at + BLOCK;
        let end = data.saturating_add(header.size);
        if end > length {
            scan.cut_off = true;
            return Ok(scan);
        }
        if header.regular_file {
            scan.entries.push(ScannedEntry {
                name: header.name,
                offset: data,
                size: header.size,
            });
        }
        at = end.saturating_add(padding(header.size));
    }
}

/// Reads the data of a scanned entry.
pub fn read_data<R: Read + Seek>(input: &mut R, entry: &ScannedEntry) -> io::Result<Vec<u8>> {
    input.seek(SeekFrom::Start(entry.offset))?;
    let mut data = Vec::new();
    input.take(entry.size).read_to_end(&mut data)?;
    if data.len() as u64 != entry.size {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            format!("tar entry {} is cut off", entry.name),
        ));
    }
    Ok(data)
}

/// A valid header's fields that the save uses.
struct Header {
    name: String,
    size: u64,
    regular_file: bool,
}

fn parse_header(block: &[u8; BLOCK as usize]) -> Option<Header> {
    if &block[MAGIC.0..MAGIC.0 + 5] != b"ustar" {
        return None;
    }
    let stored = read_octal(field(block, CHECKSUM))?;
    if stored != u64::from(checksum(block)) {
        return None;
    }
    let size = read_octal(field(block, SIZE))?;
    let name_field = &block[..NAME_LEN];
    let name_len = name_field.iter().position(|&b| b == 0).unwrap_or(NAME_LEN);
    let name = std::str::from_utf8(&name_field[..name_len])
        .ok()?
        .to_owned();
    let regular_file = matches!(block[TYPEFLAG], b'0' | 0);
    Some(Header {
        name,
        size,
        regular_file,
    })
}

fn field(block: &[u8; BLOCK as usize], (start, len): (usize, usize)) -> &[u8] {
    &block[start..start + len]
}

/// The header checksum: the sum of every byte, with the checksum field
/// counted as spaces.
fn checksum(block: &[u8; BLOCK as usize]) -> u32 {
    block
        .iter()
        .enumerate()
        .map(|(i, &b)| {
            if (CHECKSUM.0..CHECKSUM.0 + CHECKSUM.1).contains(&i) {
                u32::from(b' ')
            } else {
                u32::from(b)
            }
        })
        .sum()
}

/// Writes `value` as octal digits filling the field, ending with a NUL.
fn put_octal(block: &mut [u8; BLOCK as usize], (start, len): (usize, usize), value: u64) {
    let digits = format!("{value:0width$o}", width = len - 1);
    let bytes = digits.as_bytes();
    // Every value written fits its field (checked by the caller for the
    // size); a longer one is cut to the field instead of overrunning it.
    let take = bytes.len().min(len - 1);
    block[start..start + take].copy_from_slice(&bytes[bytes.len() - take..]);
    block[start + len - 1] = 0;
}

/// Reads an octal field: leading spaces, digits, then NULs or spaces.
fn read_octal(field: &[u8]) -> Option<u64> {
    let text = std::str::from_utf8(field).ok()?;
    let digits = text.trim_matches(|c| c == ' ' || c == '\0');
    if digits.is_empty() || !digits.bytes().all(|b| (b'0'..=b'7').contains(&b)) {
        return None;
    }
    u64::from_str_radix(digits, 8).ok()
}

/// The zero bytes that pad data of `size` bytes to a whole block.
fn padding(size: u64) -> u64 {
    (BLOCK - size % BLOCK) % BLOCK
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    fn archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        for (name, data) in entries {
            assert!(
                write_entry(&mut out, name, data).is_ok(),
                "{name} is written"
            );
        }
        assert!(write_end(&mut out).is_ok());
        out
    }

    fn data_of(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
        let mut input = Cursor::new(bytes);
        let found = scan(&mut input).unwrap_or_default();
        found
            .entries
            .iter()
            .map(|e| (e.name.clone(), read_data(&mut input, e).unwrap_or_default()))
            .collect()
    }

    // Every entry written is found again, with its data, in order.
    #[test]
    fn entries_are_read_back_in_order() {
        let long = vec![7u8; 1500];
        let bytes = archive(&[("a", b"one"), ("dir/b", &long), ("c", b"")]);
        assert_eq!(bytes.len() % BLOCK as usize, 0, "whole blocks");
        assert_eq!(
            data_of(&bytes),
            vec![
                ("a".to_owned(), b"one".to_vec()),
                ("dir/b".to_owned(), long),
                ("c".to_owned(), Vec::new()),
            ]
        );
    }

    // A damaged header is skipped and the entries after it are still found.
    #[test]
    fn a_damaged_header_is_skipped() {
        let mut bytes = archive(&[("a", b"one"), ("b", b"two"), ("c", b"three")]);
        // The second header starts after the first header and its one block.
        bytes[2 * BLOCK as usize + 3] ^= 0xff;
        let mut input = Cursor::new(&bytes);
        let found = scan(&mut input).unwrap_or_default();
        let names: Vec<&str> = found.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["a", "c"]);
        // The lost entry's data block is no header either, so it is skipped
        // too.
        assert_eq!(found.bad_headers.first(), Some(&(2 * BLOCK)));
    }

    // An archive cut off in the middle of an entry is reported, not a crash.
    #[test]
    fn a_cut_off_archive_is_reported() {
        let long = vec![1u8; 3000];
        let bytes = archive(&[("a", b"one"), ("b", &long)]);
        for cut in [0, 100, 512, 1024, 1500, 2000] {
            let mut input = Cursor::new(&bytes[..cut]);
            let found = scan(&mut input);
            assert!(found.is_ok(), "cut at {cut} is read without an error");
            let found = found.unwrap_or_default();
            assert!(found.cut_off, "cut at {cut} is reported");
            assert!(found.entries.iter().all(|e| e.name == "a"), "cut at {cut}");
        }
    }

    // A name that does not fit the header is refused instead of cut.
    #[test]
    fn a_name_too_long_is_refused() {
        let mut out = Vec::new();
        assert!(write_entry(&mut out, &"n".repeat(101), b"").is_err());
        assert!(write_entry(&mut out, "", b"").is_err());
        assert!(out.is_empty(), "nothing is written");
    }
}
