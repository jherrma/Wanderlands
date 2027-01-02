//! A music track: checking it before it is played, and decoding it while it
//! plays.
//!
//! A track is minutes long, so it is kept as the file it came in and decoded
//! bit by bit as it is heard. The engine's own sound asset stops the game on a
//! file it cannot read and keeps all it has decoded of a sound that repeats;
//! this one does neither.
//!
//! The fades are part of the decoding, so a fade goes on evenly also when the
//! game itself stands still for a moment, as while a world opens.

use std::io::Cursor;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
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
    /// How long it fades in at its start, and out at its end unless it starts
    /// again there.
    fade: Duration,
    /// How many samples of each channel it has, if the file says so.
    frames: Option<u64>,
    stop: StopMusic,
}

/// Lets a track that plays fade out and end early.
#[derive(Debug, Clone, Default)]
pub struct StopMusic {
    /// The length of the fade in milliseconds; 0 while the track goes on.
    fade: Arc<AtomicU32>,
}

impl StopMusic {
    /// From now on the track fades out, and it ends after `fade`.
    pub fn fade_out(&self, fade: Duration) {
        let fade = u32::try_from(fade.as_millis()).unwrap_or(u32::MAX).max(1);
        self.fade.store(fade, Ordering::Relaxed);
    }

    /// The length of the fade-out that was asked for, if one was.
    fn asked(&self) -> Option<Duration> {
        match self.fade.load(Ordering::Relaxed) {
            0 => None,
            fade => Some(Duration::from_millis(fade.into())),
        }
    }
}

impl MusicTrack {
    /// The track, fading in over `fade` as it starts and out as it ends.
    pub fn fading(self, fade: Duration) -> Self {
        Self { fade, ..self }
    }

    /// What ends this track early.
    pub fn stop(&self) -> StopMusic {
        self.stop.clone()
    }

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
        channels,
        rate,
        repeats: false,
        fade: Duration::ZERO,
        frames: frames(&bytes),
        stop: StopMusic::default(),
        bytes,
    })
}

/// How many samples of each channel the Ogg file `bytes` has, from the position
/// its last page ends at. `None` when it has more than one stream in it or is
/// cut off, so that its end is not known before it is reached.
fn frames(bytes: &[u8]) -> Option<u64> {
    /// The flag of the last page of a stream.
    const LAST: u8 = 4;
    let at = bytes.windows(OGG.len()).rposition(|four| four == OGG)?;
    let page = bytes.get(at..)?;
    let position = page.get(6..14)?.try_into().ok()?;
    let one_stream = page.get(14..18)? == bytes.get(14..18)?;
    (one_stream && page.get(5)? & LAST != 0).then_some(u64::from_le_bytes(position))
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
            played: 0,
            stopped_at: None,
        }
    }
}

/// The samples of a [`MusicTrack`], decoded as they are asked for.
pub struct MusicDecoder {
    track: MusicTrack,
    decoder: Option<Decoder<Cursor<Arc<[u8]>>>>,
    /// The samples given out so far, of all channels together.
    played: u64,
    /// How many samples of each channel were given out when the track was told
    /// to stop, and the fade it was given for that.
    stopped_at: Option<(u64, Duration)>,
}

impl MusicDecoder {
    /// The next sample as it is in the file.
    fn decode(&mut self) -> Option<Sample> {
        let sample = self.decoder.as_mut().and_then(Iterator::next);
        if sample.is_some() || !self.track.repeats {
            return sample;
        }
        self.decoder = open(&self.track.bytes);
        self.decoder.as_mut().and_then(Iterator::next)
    }

    /// How loud the next sample is, from 0 to 1, by the fades it lies in.
    /// `None` once the track has faded out because it was told to stop.
    fn loudness(&mut self) -> Option<Sample> {
        let channels = u64::from(self.track.channels.get());
        let rate = self.track.rate.get();
        let frame = self.played / channels;
        // The share of a fade that `frames` samples of each channel are.
        let share = |frames: u64, fade: Duration| {
            let fade = fade.as_secs_f32() * rate as f32;
            if fade > 0.0 {
                (frames as f32 / fade).min(1.0)
            } else {
                1.0
            }
        };
        let mut loudness = share(frame, self.track.fade);
        if let (Some(frames), false) = (self.track.frames, self.track.repeats) {
            loudness *= share(frames.saturating_sub(frame), self.track.fade);
        }
        if self.stopped_at.is_none() {
            self.stopped_at = self.track.stop.asked().map(|fade| (frame, fade));
        }
        if let Some((since, fade)) = self.stopped_at {
            let gone = share(frame - since, fade);
            if gone >= 1.0 {
                return None;
            }
            loudness *= 1.0 - gone;
        }
        Some(loudness)
    }
}

impl Iterator for MusicDecoder {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        let loudness = self.loudness()?;
        let sample = self.decode()?;
        self.played += 1;
        Some(sample * loudness)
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

    /// The loudest sample of each tenth of a second.
    fn loudest(music: impl Iterator<Item = Sample>, track: &MusicTrack) -> Vec<Sample> {
        let tenth = track.rate.get() as usize * usize::from(track.channels.get()) / 10;
        let music: Vec<Sample> = music.collect();
        let loudest = |part: &[Sample]| part.iter().fold(0.0, |most: f32, s| most.max(s.abs()));
        music.chunks(tenth).map(loudest).collect()
    }

    #[test]
    fn a_track_fades_in_at_its_start_and_out_at_its_end() {
        // specification/SOUND.md, The game's music.
        let name = BuiltIn::world_music().next().unwrap_or_default();
        let track = decode_music(BuiltIn::find(name).unwrap_or_default());
        assert!(track.is_ok(), "{track:?}");
        let Ok(track) = track else { return };
        // A fade far longer than the silence and the end of the recording
        // itself, so that what is heard is the fade.
        let fade = Duration::from_secs(40);
        let plain = loudest(track.decoder(), &track);
        let faded = loudest(track.clone().fading(fade).decoder(), &track);
        assert_eq!(plain.len(), faded.len(), "a fade does not cut the track");
        let share = |tenth: usize| faded[tenth] / plain[tenth];
        let end = plain.len();
        for (tenth, expected) in [
            (100, 0.25),
            (200, 0.5),
            (300, 0.75),
            (500, 1.0),
            (end - 300, 0.75),
            (end - 200, 0.5),
            (end - 100, 0.25),
        ] {
            let heard = share(tenth);
            assert!((heard - expected).abs() < 0.02, "{tenth}: {heard}");
        }
    }

    #[test]
    fn a_repeating_track_fades_in_once_and_starts_again_without_a_dip() {
        // specification/SOUND.md, The game's music.
        let theme = decode_music(BuiltIn::find(BuiltIn::MENU_THEME).unwrap_or_default());
        assert!(theme.is_ok(), "{theme:?}");
        let Ok(theme) = theme else { return };
        let fade = Duration::from_secs(3);
        let second = theme.rate.get() as usize * usize::from(theme.channels.get());
        let plain: Vec<Sample> = theme.decoder().collect();
        let theme = theme.fading(fade).repeating();
        let twice = theme.decoder().skip(4 * second);
        let expected = plain[4 * second..].iter().chain(&plain);
        assert!(twice.zip(expected).all(|(heard, plain)| heard == *plain));
    }

    #[test]
    fn a_track_told_to_stop_fades_out_and_ends() {
        // specification/SOUND.md, The game's music.
        let track = decode_music(beginning(A_MOMENT));
        assert!(track.is_ok(), "{track:?}");
        let Ok(track) = track else { return };
        let track = track.repeating();
        let second = track.rate.get() as usize * usize::from(track.channels.get());
        let plain: Vec<Sample> = track.decoder().take(3 * second).collect();
        let mut decoder = track.decoder();
        let before: Vec<Sample> = decoder.by_ref().take(second).collect();
        assert!(before == plain[..second], "it is as it was until then");
        track.stop().fade_out(Duration::from_secs(1));
        let after: Vec<Sample> = decoder.take(3 * second).collect();
        assert_eq!(after.len(), second, "it ends with its fade");
        for (at, sample) in after.iter().enumerate() {
            let expected = plain[second + at] * (1.0 - at as f32 / second as f32);
            assert!((sample - expected).abs() < 1e-3, "sample {at}");
        }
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
