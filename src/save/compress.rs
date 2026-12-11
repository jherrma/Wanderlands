//! Compressing one entry of a save on its own, and the checksum that shows
//! whether stored bytes are still whole (`game-mechanics/SAVING.md`, Save
//! file). Entries are zlib streams (RFC 1950 around RFC 1951 deflate);
//! checksums are CRC-32 (ISO 3309).

use std::io::Write;

use flate2::write::ZlibEncoder;
use flate2::{Compression, Decompress, FlushDecompress, Status};

/// The most bytes one entry may unpack to. An entry that claims more is
/// damaged, so a broken or hostile file cannot fill the memory. A chunk
/// entry, the largest kind, stays far below it.
pub const MAX_UNPACKED: u64 = 64 * 1024 * 1024;

/// The bytes compressed.
pub fn compress(data: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data)?;
    encoder.finish()
}

/// What unpacking an entry gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unpacked {
    /// Every byte that could be unpacked, in order.
    pub bytes: Vec<u8>,
    /// Whether the whole stream unpacked and its own checksum matched. When
    /// not, `bytes` holds what came before the damage.
    pub whole: bool,
}

/// Unpacks a compressed entry as far as it goes. A damaged stream gives the
/// bytes before the damage, so the parts of an entry that lie before it can
/// still be used.
pub fn decompress(data: &[u8]) -> Unpacked {
    // The stream is whole only when it reaches its end mark, its checksum
    // matches and no bytes follow it; a stream that simply stops is cut off.
    let mut decoder = Decompress::new(true);
    let mut bytes: Vec<u8> = Vec::new();
    let whole = loop {
        let used = usize::try_from(decoder.total_in()).unwrap_or(usize::MAX);
        let rest = data.get(used..).unwrap_or_default();
        let (in_before, out_before) = (decoder.total_in(), decoder.total_out());
        bytes.reserve(CHUNK);
        match decoder.decompress_vec(rest, &mut bytes, FlushDecompress::None) {
            Ok(Status::StreamEnd) => break decoder.total_in() == data.len() as u64,
            Ok(_) if decoder.total_in() == in_before && decoder.total_out() == out_before => {
                break false;
            }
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

/// How many bytes unpacking adds room for at a time.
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

    // A stream cut short is not whole.
    #[test]
    fn a_cut_stream_is_not_whole() {
        let data = vec![3u8; 5000];
        let packed = compress(&data).unwrap_or_default();
        let cut = decompress(&packed[..packed.len() - 4]);
        assert!(!cut.whole, "the stream's own checksum is missing");
    }
}
