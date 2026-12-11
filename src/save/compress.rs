//! Compressing one entry of a save on its own, and the checksum that shows
//! whether stored bytes are still whole (`game-mechanics/SAVING.md`, Save
//! file). Entries are zstd frames (RFC 8878) with the frame's own content
//! checksum; checksums of the save's parts are CRC-32 (ISO 3309).

use std::io::Write;

use zstd::stream::raw::{Decoder, InBuffer, Operation, OutBuffer};
use zstd::stream::write::Encoder;

/// The most bytes one entry may unpack to. An entry that claims more is
/// damaged, so a broken or hostile file cannot fill the memory. A chunk
/// entry, the largest kind, stays far below it.
pub const MAX_UNPACKED: u64 = 64 * 1024 * 1024;

/// The compression level: zstd's own default.
const LEVEL: i32 = 0;

/// The bytes compressed into one zstd frame that carries its own checksum.
pub fn compress(data: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut encoder = Encoder::new(Vec::new(), LEVEL)?;
    encoder.include_checksum(true)?;
    encoder.write_all(data)?;
    encoder.finish()
}

/// What unpacking an entry gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unpacked {
    /// Every byte that could be unpacked, in order.
    pub bytes: Vec<u8>,
    /// Whether the whole frame unpacked and its own checksum matched. When
    /// not, `bytes` holds what came before the damage.
    pub whole: bool,
}

/// Unpacks a compressed entry as far as it goes. A damaged frame gives the
/// bytes before the damage, so the parts of an entry that lie before it can
/// still be used.
pub fn decompress(data: &[u8]) -> Unpacked {
    let mut bytes: Vec<u8> = Vec::new();
    let Ok(mut decoder) = Decoder::new() else {
        return Unpacked {
            bytes,
            whole: false,
        };
    };
    // The frame is whole only when it reaches its end, its checksum matches
    // and no bytes follow it; a frame that simply stops is cut off.
    let mut input = InBuffer::around(data);
    let mut buffer = vec![0u8; CHUNK];
    let whole = loop {
        let in_before = input.pos();
        let mut output = OutBuffer::around(&mut buffer[..]);
        let result = decoder.run(&mut input, &mut output);
        let written = output.pos();
        bytes.extend_from_slice(buffer.get(..written).unwrap_or_default());
        match result {
            Ok(0) => break input.pos() == data.len(),
            Ok(_) if written == 0 && input.pos() == in_before => break false,
            Ok(_) => {}
            Err(_) => break false,
        }
        if bytes.len() as u64 > MAX_UNPACKED {
            bytes.truncate(MAX_UNPACKED as usize);
            break false;
        }
    };
    Unpacked { bytes, whole }
}

/// How many bytes are unpacked at a time.
const CHUNK: usize = 64 * 1024;

/// The CRC-32 of the bytes.
pub fn checksum(data: &[u8]) -> u32 {
    crc32fast::hash(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn compressed_bytes_unpack_to_the_same_bytes() {
        let data: Vec<u8> = (0..20_000u32).map(|i| (i % 251) as u8).collect();
        let packed = compress(&data).unwrap_or_default();
        assert!(packed.len() < data.len(), "repeating bytes shrink");
        assert_eq!(
            decompress(&packed),
            Unpacked {
                bytes: data,
                whole: true
            }
        );
    }

    // Bytes that are not a compressed stream are reported, not a crash.
    #[test]
    fn garbage_is_not_whole() {
        for garbage in [&b""[..], b"\x00", b"not compressed at all", &[0xff; 300]] {
            assert!(!decompress(garbage).whole, "{garbage:?}");
        }
    }

    // game-mechanics/SAVING.md: entries are zstd. A zstd frame starts with
    // the magic number 0xFD2FB528, little endian (RFC 8878, 3.1.1).
    #[test]
    fn an_entry_is_a_zstd_frame() {
        let packed = compress(b"entry").unwrap_or_default();
        assert_eq!(packed.get(..4), Some(&[0x28, 0xb5, 0x2f, 0xfd][..]));
    }

    // A frame damaged in its middle is not whole.
    #[test]
    fn a_damaged_frame_is_not_whole() {
        let data: Vec<u8> = (0..5000u32).map(|i| (i * 7 % 13) as u8).collect();
        let mut packed = compress(&data).unwrap_or_default();
        let middle = packed.len() / 2;
        packed[middle] ^= 0x40;
        assert!(!decompress(&packed).whole);
    }

    // A stream cut short is not whole.
    #[test]
    fn a_cut_stream_is_not_whole() {
        let data = vec![3u8; 5000];
        let packed = compress(&data).unwrap_or_default();
        let cut = decompress(&packed[..packed.len() - 4]);
        assert!(!cut.whole, "the stream's own checksum is missing");
    }
}
