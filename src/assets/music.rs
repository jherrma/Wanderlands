//! A music track: checking it before it is played, and decoding it while it
//! plays.
//!
//! A track is minutes long, so it is kept as the file it came in and decoded
//! bit by bit as it is heard. The engine's own sound asset stops the game on a
//! file it cannot read and keeps all it has decoded of a sound that repeats;
//! this one does neither.

use std::io::Cursor;
use std::sync::Arc;
use std::time::Duration;

use bevy::audio::{ChannelCount, Decodable, Sample, SampleRate, Source};
use bevy::prelude::*;
use rodio::Decoder;

/// The first bytes of an Ogg file, the only kind the lookup takes as music.
const OGG: &[u8] = b"OggS";

/// A track that can be played: Ogg Vorbis, mono or stereo.
#[derive(Asset, TypePath, Debug, Clone)]
pub struct MusicTrack {
    bytes: Arc<[u8]>,
    channels: ChannelCount,
    rate: SampleRate,
    /// Whether it starts again at its end, without silence between.
    repeats: bool,
}

impl MusicTrack {
    /// The track, starting again whenever it ends.
    pub fn repeating(self) -> Self {
        Self {
            repeats: true,
            ..self
        }
    }
}

/// The track in an Ogg Vorbis file. Anything else, a file without any music in
/// it and one with a damaged beginning are errors that say what is wrong. A
/// file damaged later on plays up to there.
pub(super) fn decode_music(bytes: &[u8]) -> Result<MusicTrack, &'static str> {
    if !bytes.starts_with(OGG) {
        return Err("not an Ogg file");
    }
    let bytes: Arc<[u8]> = Arc::from(bytes);
    let mut decoder = open(&bytes).ok_or("not Ogg Vorbis, or damaged")?;
    let (channels, rate) = (decoder.channels(), decoder.sample_rate());
    if channels.get() > 2 {
        return Err("the music is neither mono nor stereo");
    }
    if decoder.next().is_none() {
        return Err("no music in the file");
    }
    Ok(MusicTrack {
        bytes,
        channels,
        rate,
        repeats: false,
    })
}

/// The decoder of the file `bytes`, at its start.
fn open(bytes: &Arc<[u8]>) -> Option<Decoder<Cursor<Arc<[u8]>>>> {
    Decoder::new(Cursor::new(bytes.clone())).ok()
}

impl Decodable for MusicTrack {
    type Decoder = MusicDecoder;

    fn decoder(&self) -> MusicDecoder {
        MusicDecoder {
            decoder: open(&self.bytes),
            track: self.clone(),
        }
    }
}

/// The samples of a [`MusicTrack`], decoded as they are asked for.
pub struct MusicDecoder {
    track: MusicTrack,
    decoder: Option<Decoder<Cursor<Arc<[u8]>>>>,
}

impl Iterator for MusicDecoder {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        let sample = self.decoder.as_mut().and_then(Iterator::next);
        if sample.is_some() || !self.track.repeats {
            return sample;
        }
        self.decoder = open(&self.track.bytes);
        self.decoder.as_mut().and_then(Iterator::next)
    }
}

impl Source for MusicDecoder {
    /// The format is the same to the end.
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        self.track.channels
    }

    fn sample_rate(&self) -> SampleRate {
        self.track.rate
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::built_in::BuiltIn;

    /// The main menu theme, cut off after `len` bytes: its first moments.
    fn beginning(len: usize) -> &'static [u8] {
        let theme = BuiltIn::find(BuiltIn::MENU_THEME).unwrap_or_default();
        theme.get(..len).unwrap_or_default()
    }

    const A_MOMENT: usize = 40_000;

    #[test]
    fn a_repeating_track_starts_again_without_silence_and_any_other_ends() {
        // specification/SOUND.md, The game's music: the main menu theme plays
        // again and again without silence between.
        let track = decode_music(beginning(A_MOMENT));
        assert!(track.is_ok(), "{track:?}");
        let Ok(track) = track else { return };
        let once: Vec<Sample> = track.decoder().collect();
        assert!(once.len() > 1000, "{} samples", once.len());
        let twice: Vec<Sample> = (track.repeating().decoder()).take(2 * once.len()).collect();
        assert!(twice == [once.clone(), once].concat());
    }

    #[test]
    fn a_file_that_is_no_music_or_is_cut_off_before_it_is_refused() {
        assert!(decode_music(b"these bytes are not music").is_err());
        assert!(decode_music(&[]).is_err());
        // The headers of the file fill its first few thousand bytes.
        for len in (0..3000).step_by(7) {
            assert!(decode_music(beginning(len)).is_err(), "after {len} bytes");
        }
    }

    #[test]
    fn a_damaged_file_is_refused_or_ends_and_never_crashes() {
        let whole = beginning(A_MOMENT);
        for at in (0..whole.len()).step_by(397) {
            let mut damaged = whole.to_vec();
            damaged[at] ^= 0xff;
            if let Ok(track) = decode_music(&damaged) {
                assert!(track.decoder().count() > 0, "byte {at}");
            }
        }
    }
}
