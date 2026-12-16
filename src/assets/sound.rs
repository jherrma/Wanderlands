//! Checking a sound before the engine plays it.
//!
//! The engine's sound decoder stops the game on a file it cannot read, and it
//! reads a sound only when the sound starts. So the lookup checks every sound
//! when it is asked for: it reads the samples of a RIFF WAVE file with 16-bit
//! PCM samples itself and hands the engine a new, plain file of exactly those
//! samples. Whatever else a file from a pack carries never reaches the
//! decoder.

use std::sync::Arc;

use bevy::audio::AudioSource;

/// The WAVE format tag of integer PCM samples.
const PCM: u16 = 1;
/// The only sample size the lookup accepts.
const BITS: u16 = 16;
/// Mono or stereo.
const CHANNELS: std::ops::RangeInclusive<u16> = 1..=2;
/// Sample rates from telephone quality to studio quality.
const RATES: std::ops::RangeInclusive<u32> = 8_000..=192_000;
/// The most sample bytes a file can hold: the RIFF size field counts them
/// plus the 36 bytes of the header after it.
const MAX_DATA: u32 = u32::MAX - 36;

/// The format of a sound: what the `fmt ` chunk says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Format {
    channels: u16,
    rate: u32,
}

/// A sound the engine can play, made from a RIFF WAVE file with 16-bit PCM
/// samples, mono or stereo. Anything else, or a file cut off or damaged, is
/// an error that says what is wrong.
pub(super) fn decode_sound(bytes: &[u8]) -> Result<AudioSource, &'static str> {
    let (format, samples) = read_wave(bytes)?;
    Ok(AudioSource {
        bytes: Arc::from(write_wave(format, samples)),
    })
}

/// The format and the sample bytes of a RIFF WAVE file.
fn read_wave(bytes: &[u8]) -> Result<(Format, &[u8]), &'static str> {
    if bytes.get(0..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return Err("not a RIFF WAVE file");
    }
    let mut format = None;
    let mut at = 12;
    while let Some(id) = bytes.get(at..at + 4) {
        let size = read_u32(bytes, at + 4).ok_or("cut off in a chunk header")?;
        let start = at + 8;
        let end = usize::try_from(size)
            .ok()
            .and_then(|size| start.checked_add(size))
            .filter(|end| *end <= bytes.len())
            .ok_or("a chunk runs past the end of the file")?;
        let body = &bytes[start..end];
        match id {
            b"fmt " => format = Some(read_format(body)?),
            b"data" => {
                let format = format.ok_or("the samples come before their format")?;
                let frame = usize::from(format.channels) * usize::from(BITS / 8);
                if body.is_empty() || !body.len().is_multiple_of(frame) {
                    return Err("the samples do not fill whole frames");
                }
                if u32::try_from(body.len()).map_or(true, |len| len > MAX_DATA) {
                    return Err("too many samples for one file");
                }
                return Ok((format, body));
            }
            _ => {}
        }
        // Chunks start on even offsets.
        at = end + (end % 2);
    }
    Err("no samples")
}

/// The format from the body of a `fmt ` chunk, if the lookup accepts it.
fn read_format(body: &[u8]) -> Result<Format, &'static str> {
    let tag = read_u16(body, 0).ok_or("the format is cut off")?;
    let channels = read_u16(body, 2).ok_or("the format is cut off")?;
    let rate = read_u32(body, 4).ok_or("the format is cut off")?;
    let bits = read_u16(body, 14).ok_or("the format is cut off")?;
    if tag != PCM || bits != BITS {
        return Err("the samples are not 16-bit PCM");
    }
    if !CHANNELS.contains(&channels) {
        return Err("the sound is neither mono nor stereo");
    }
    if !RATES.contains(&rate) {
        return Err("the sample rate is out of range");
    }
    Ok(Format { channels, rate })
}

/// A plain RIFF WAVE file: a `fmt ` chunk and a `data` chunk, nothing else.
fn write_wave(format: Format, samples: &[u8]) -> Vec<u8> {
    let block = format.channels * (BITS / 8);
    // `read_wave` took at most `MAX_DATA` bytes of samples.
    let data_len = u32::try_from(samples.len())
        .unwrap_or(MAX_DATA)
        .min(MAX_DATA);
    let mut out = Vec::with_capacity(44 + samples.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&PCM.to_le_bytes());
    out.extend_from_slice(&format.channels.to_le_bytes());
    out.extend_from_slice(&format.rate.to_le_bytes());
    out.extend_from_slice(&(format.rate * u32::from(block)).to_le_bytes());
    out.extend_from_slice(&block.to_le_bytes());
    out.extend_from_slice(&BITS.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(samples);
    out
}

fn read_u16(bytes: &[u8], at: usize) -> Option<u16> {
    let raw = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes([raw[0], raw[1]]))
}

fn read_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let raw = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// A RIFF WAVE file with these chunks, in this order.
    fn riff(chunks: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        let mut body = b"WAVE".to_vec();
        for (id, data) in chunks {
            body.extend_from_slice(*id);
            body.extend_from_slice(&(data.len() as u32).to_le_bytes());
            body.extend_from_slice(data);
            if data.len() % 2 == 1 {
                body.push(0);
            }
        }
        let mut out = b"RIFF".to_vec();
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&body);
        out
    }

    /// The body of a `fmt ` chunk.
    fn fmt(tag: u16, channels: u16, rate: u32, bits: u16) -> Vec<u8> {
        let block = channels * bits / 8;
        let mut out = Vec::new();
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * u32::from(block)).to_le_bytes());
        out.extend_from_slice(&block.to_le_bytes());
        out.extend_from_slice(&bits.to_le_bytes());
        out
    }

    const SAMPLES: [u8; 8] = [0, 0, 0xff, 0x7f, 0x01, 0x80, 0x10, 0x00];

    fn mono() -> Vec<u8> {
        riff(&[
            (b"fmt ", fmt(PCM, 1, 44_100, 16)),
            (b"data", SAMPLES.to_vec()),
        ])
    }

    #[test]
    fn a_plain_wave_file_keeps_its_samples_and_format() {
        let sound = decode_sound(&mono());
        assert!(sound.is_ok(), "a plain mono file is a sound");
        let Ok(sound) = sound else { return };
        assert_eq!(
            read_wave(&sound.bytes),
            Ok((
                Format {
                    channels: 1,
                    rate: 44_100
                },
                &SAMPLES[..]
            ))
        );
    }

    #[test]
    fn chunks_besides_the_format_and_the_samples_are_dropped() {
        let file = riff(&[
            (b"LIST", b"odd".to_vec()),
            (b"fmt ", fmt(PCM, 2, 48_000, 16)),
            (b"cue ", vec![7; 12]),
            (b"data", SAMPLES.to_vec()),
        ]);
        let sound = decode_sound(&file);
        assert!(sound.is_ok(), "extra chunks are allowed");
        let Ok(sound) = sound else { return };
        assert_eq!(
            &sound.bytes[..],
            &riff(&[
                (b"fmt ", fmt(PCM, 2, 48_000, 16)),
                (b"data", SAMPLES.to_vec())
            ])[..],
            "the engine gets only a format chunk and the samples"
        );
    }

    #[test]
    fn other_bytes_are_not_a_sound() {
        assert!(decode_sound(b"these bytes are not a sound").is_err());
        assert!(decode_sound(&[]).is_err());
        for (at, tag) in [(0, b"RIFX"), (8, b"AVI ")] {
            let mut file = mono();
            file[at..at + 4].copy_from_slice(tag);
            assert!(
                decode_sound(&file).is_err(),
                "a file that is not RIFF WAVE, {:?}",
                String::from_utf8_lossy(tag)
            );
        }
    }

    #[test]
    fn every_cut_off_copy_of_a_sound_is_rejected() {
        let file = mono();
        for len in 0..file.len() {
            assert!(
                decode_sound(&file[..len]).is_err(),
                "a file cut off after {len} bytes"
            );
        }
    }

    #[test]
    fn a_chunk_that_claims_more_than_the_file_holds_is_rejected() {
        let mut file = mono();
        let data_size = file.len() - SAMPLES.len() - 4;
        file[data_size..data_size + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode_sound(&file).is_err());
    }

    #[test]
    fn samples_before_their_format_are_rejected() {
        let file = riff(&[
            (b"data", SAMPLES.to_vec()),
            (b"fmt ", fmt(PCM, 1, 44_100, 16)),
        ]);
        assert!(decode_sound(&file).is_err());
    }

    #[test]
    fn formats_other_than_16_bit_pcm_mono_or_stereo_are_rejected() {
        for format in [
            fmt(3, 1, 44_100, 16),
            fmt(PCM, 1, 44_100, 24),
            fmt(PCM, 1, 44_100, 8),
            fmt(PCM, 0, 44_100, 16),
            fmt(PCM, 3, 44_100, 16),
            fmt(PCM, 1, 0, 16),
            fmt(PCM, 1, 1_000_000, 16),
        ] {
            let file = riff(&[(b"fmt ", format), (b"data", vec![0; 12])]);
            assert!(decode_sound(&file).is_err());
        }
    }

    #[test]
    fn samples_that_do_not_fill_whole_frames_are_rejected() {
        let file = riff(&[(b"fmt ", fmt(PCM, 2, 44_100, 16)), (b"data", vec![0; 6])]);
        assert!(decode_sound(&file).is_err());
        let empty = riff(&[(b"fmt ", fmt(PCM, 1, 44_100, 16)), (b"data", Vec::new())]);
        assert!(decode_sound(&empty).is_err(), "a sound without samples");
    }
}
