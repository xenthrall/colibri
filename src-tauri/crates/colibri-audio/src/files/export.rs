//! Renders a song into a file that any program can open.

use std::fs::File;
use std::io::{BufWriter, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use flacenc::bitsink::ByteSink;
use flacenc::component::{BitRepr, Stream};
use flacenc::config;
use flacenc::encode_fixed_size_frame;
use flacenc::error::{Verified, Verify, VerifyError};
use flacenc::source::{Context, Fill, FrameBuf};
use hound::{SampleFormat, WavSpec, WavWriter};
use mp3lame_encoder::{Bitrate, Builder, FlushGap, InterleavedPcm, Quality};
use serde::Deserialize;

use crate::engine::sequencer::{Plan, Sequencer};
use crate::files::wav::write_error;
use crate::{Error, Result};

const BLOCK_FRAMES: usize = 4096;
/// Those that an MP3 can have with any quality. Other songs are converted.
const MP3_RATES: [u32; 3] = [32_000, 44_100, 48_000];
/// Tracks that are written at the same time.
const EXPORT_THREADS: usize = 3;
/// What LAME asks to finish a file.
const MP3_ENDING_BYTES: usize = 7_200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    Wav24,
    Wav16,
    /// As good as `Wav24`, in less space.
    Flac,
    /// 320 kbps.
    Mp3Best,
    /// 192 kbps.
    Mp3Small,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Format::Wav24 | Format::Wav16 => "wav",
            Format::Flac => "flac",
            Format::Mp3Best | Format::Mp3Small => "mp3",
        }
    }
}

/// Writes in stereo exactly what is heard when playing from the start. Returns
/// the most that the limiter had to remove, in decibels.
pub fn export(plan: Plan, format: Format, path: &Path) -> Result<f32> {
    if plan.mix.length() == 0 {
        return Err(Error::NothingToExport);
    }

    // Written apart, so a failure never leaves a broken file with the name the
    // user chose nor destroys a previous export.
    let temporary = path.with_extension(format!("{}.parcial", format.extension()));
    let mut song = Song::new(plan);
    let result = match format {
        Format::Wav24 => write_wav(&mut song, 24, &temporary),
        Format::Wav16 => write_wav(&mut song, 16, &temporary),
        Format::Flac => write_flac(&mut song, &temporary),
        Format::Mp3Best => write_mp3(&mut song, Bitrate::Kbps320, &temporary),
        Format::Mp3Small => write_mp3(&mut song, Bitrate::Kbps192, &temporary),
    }
    .and_then(|()| std::fs::rename(&temporary, path).map_err(|error| write_error(path, error)));
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result.map(|()| song.sequencer.take_levels().master.reduction)
}

/// Writes each track in its own file, inside a new folder. All begin at the same
/// time as the song, so another program can put them together.
pub fn export_tracks(tracks: Vec<(String, Plan)>, format: Format, folder: &Path) -> Result<f32> {
    if tracks.is_empty() {
        return Err(Error::NothingToExport);
    }
    std::fs::create_dir(folder).map_err(|error| write_error(folder, error))?;

    let extension = format.extension();
    let files = tracks.into_iter().zip(1..).map(|((name, plan), number)| {
        let name = safe_name(&name);
        let path = folder.join(format!("{number:02} {name}.{extension}"));
        (plan, path)
    });
    let files = Mutex::new(files);
    let next = || files.lock().ok()?.next();
    // Not all at once: a long song also has to be played meanwhile.
    let write_some = || {
        let mut most = 0.0_f32;
        while let Some((plan, path)) = next() {
            most = most.max(export(plan, format, &path)?);
        }
        Ok(most)
    };
    std::thread::scope(|scope| {
        let threads: Vec<_> = (0..EXPORT_THREADS)
            .map(|_| scope.spawn(write_some))
            .collect();
        threads.into_iter().try_fold(0.0_f32, |most, thread| {
            let reduction = thread.join().map_err(|_| write_error(folder, "thread"))??;
            Ok(most.max(reduction))
        })
    })
}

/// A name that every system accepts for a file.
pub fn safe_name(name: &str) -> String {
    name.replace(
        |letter: char| letter.is_control() || "/\\:*?\"<>|".contains(letter),
        "-",
    )
}

/// The same path, or with a number if something is already there.
pub fn free_path(path: PathBuf) -> PathBuf {
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy());
    let ending = extension.map_or(String::new(), |extension| format!(".{extension}"));
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let stem = name.strip_suffix(&ending).unwrap_or(&name);
    let numbered = (2..).map(|number| path.with_file_name(format!("{stem} {number}{ending}")));
    std::iter::once(path.clone())
        .chain(numbered)
        .find(|path| !path.exists())
        .unwrap_or(path)
}

/// What is left to write.
struct Song {
    sequencer: Sequencer,
    sample_rate: u32,
    frames: u64,
    block: Vec<f32>,
}

impl Song {
    fn new(plan: Plan) -> Self {
        Self {
            sample_rate: plan.clock.sample_rate,
            frames: plan.mix.length(),
            sequencer: Sequencer::new(plan, 0, None),
            block: Vec::new(),
        }
    }

    /// The next part, in interleaved stereo. Empty at the end.
    fn next(&mut self, frames: usize) -> &[f32] {
        let frames = self.frames.min(frames as u64);
        self.frames -= frames;
        self.block.resize(frames as usize * 2, 0.0);
        if frames > 0 {
            self.sequencer.render(&mut self.block);
        }
        &self.block
    }

    /// The same, in whole numbers.
    fn next_integers(&mut self, frames: usize, bits: u16) -> impl Iterator<Item = i32> {
        let max = ((1 << (bits - 1)) - 1) as f32;
        let block = self.next(frames).iter();
        block.map(move |sample| (sample.clamp(-1.0, 1.0) * max).round() as i32)
    }
}

fn write_wav(song: &mut Song, bits: u16, path: &Path) -> Result<()> {
    let spec = WavSpec {
        channels: 2,
        sample_rate: song.sample_rate,
        bits_per_sample: bits,
        sample_format: SampleFormat::Int,
    };
    let failed = |error| write_error(path, error);
    let mut writer = WavWriter::create(path, spec).map_err(failed)?;
    while song.frames > 0 {
        for sample in song.next_integers(BLOCK_FRAMES, bits) {
            writer.write_sample(sample).map_err(failed)?;
        }
    }
    writer.finalize().map_err(failed)
}

const FLAC_BITS: u16 = 24;

const FLAC_BLOCK_FRAMES: usize = 1024;

fn write_flac(song: &mut Song, path: &Path) -> Result<()> {
    let refused = |error| write_error(path, error);
    let invalid = |error| write_error(path, error);
    let compressed = flac_config(true).map_err(invalid)?;
    let raw = flac_config(false).map_err(invalid)?;
    let raw_bits = FLAC_BLOCK_FRAMES * 2 * usize::from(FLAC_BITS);

    let rate = song.sample_rate as usize;
    let mut stream = Stream::new(rate, 2, FLAC_BITS.into()).map_err(invalid)?;
    let mut block = FrameBuf::with_size(2, FLAC_BLOCK_FRAMES).map_err(invalid)?;
    // It adds up what the header says about the whole song.
    let mut summary = Context::new(FLAC_BITS.into(), 2);
    for number in 0.. {
        let samples: Vec<i32> = song.next_integers(FLAC_BLOCK_FRAMES, FLAC_BITS).collect();
        if samples.is_empty() {
            break;
        }
        block.resize(samples.len() / 2);
        let filled = block.fill_interleaved(&samples);
        filled.map_err(|error| write_error(path, error))?;
        let filled = summary.fill_interleaved(&samples);
        filled.map_err(|error| write_error(path, error))?;

        let encode = |config| encode_fixed_size_frame(config, &block, number, stream.stream_info());
        let mut frame = encode(&compressed).map_err(refused)?;
        // In a loud block flacenc overflows its sums and chooses a way of
        // compressing that can take gigabytes.
        if frame.count_bits() > raw_bits {
            frame = encode(&raw).map_err(refused)?;
        }
        stream.add_frame(frame);
    }

    let info = stream.stream_info_mut();
    info.set_md5_digest(&summary.md5_digest());
    info.set_total_samples(summary.total_samples());
    // It also counted the last block, which is shorter. Some players would then
    // reject the file.
    info.set_block_sizes(FLAC_BLOCK_FRAMES, FLAC_BLOCK_FRAMES)
        .map_err(invalid)?;
    let mut bytes = ByteSink::new();
    stream
        .write(&mut bytes)
        .map_err(|error| write_error(path, error))?;
    std::fs::write(path, bytes.as_slice()).map_err(|error| write_error(path, error))
}

fn flac_config(compress: bool) -> std::result::Result<Verified<config::Encoder>, VerifyError> {
    let mut config = config::Encoder::default();
    config.block_size = FLAC_BLOCK_FRAMES;
    config.subframe_coding.use_lpc = compress;
    config.subframe_coding.use_fixed = compress;
    config.into_verified().map_err(|(_, error)| error)
}

fn write_mp3(song: &mut Song, bitrate: Bitrate, path: &Path) -> Result<()> {
    let refused = |error| write_error(path, error);
    let mut builder = Builder::new().ok_or_else(|| write_error(path, "LAME"))?;
    builder.set_num_channels(2).map_err(refused)?;
    builder.set_sample_rate(song.sample_rate).map_err(refused)?;
    if !MP3_RATES.contains(&song.sample_rate) {
        let rate = std::num::NonZeroU32::new(48_000);
        builder.set_output_sample_rate(rate).map_err(refused)?;
    }
    builder.set_brate(bitrate).map_err(refused)?;
    builder.set_quality(Quality::Best).map_err(refused)?;
    // It tells players the exact length, without the silence that MP3 adds.
    builder.set_to_write_vbr_tag(true).map_err(refused)?;
    let mut encoder = builder.build().map_err(refused)?;

    let failed = |error| write_error(path, error);
    let mut file = BufWriter::new(File::create(path).map_err(failed)?);
    let mut bytes = Vec::new();
    while song.frames > 0 {
        let block = song.next(BLOCK_FRAMES);
        bytes.clear();
        bytes.reserve(mp3lame_encoder::max_required_buffer_size(block.len() / 2));
        encoder
            .encode_to_vec(InterleavedPcm(block), &mut bytes)
            .map_err(|error| write_error(path, error))?;
        file.write_all(&bytes).map_err(failed)?;
    }
    bytes.clear();
    bytes.reserve(MP3_ENDING_BYTES);
    encoder
        .flush_to_vec::<FlushGap>(&mut bytes)
        .map_err(|error| write_error(path, error))?;
    file.write_all(&bytes).map_err(failed)?;

    // LAME left its place at the start, because only now it is known.
    bytes.clear();
    bytes.reserve(encoder.lame_tag_size());
    encoder.lame_tag_encode_to_vec(&mut bytes);
    file.rewind().map_err(failed)?;
    file.write_all(&bytes).map_err(failed)?;
    file.flush().map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::mix::SoundBank;
    use crate::files::decode;
    use crate::files::source::Source;
    use crate::files::wav::Audio;
    use crate::model::project::Project;
    use crate::model::synth::SynthPreset;
    use crate::{files::wav, testing};
    use std::sync::Arc;

    #[test]
    fn the_file_contains_the_same_mix_that_is_heard() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("mezcla.wav");
        let plan = || Plan::song(&testing::project(), &testing::bank());
        export(plan(), Format::Wav24, &path).unwrap();

        let mut expected = vec![0.0; 2 * 300];
        Sequencer::new(plan(), 0, None).render(&mut expected);
        let written = wav::read(&path).unwrap();
        assert_eq!((written.channels, written.sample_rate), (2, testing::RATE));
        assert_eq!(written.samples.len(), expected.len());
        for (written, expected) in written.samples.iter().zip(&expected) {
            assert!((written - expected).abs() < 1e-6);
        }
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    /// A song long enough for the formats that work in big blocks.
    fn long_song(sample_rate: u32) -> (Plan, Vec<f32>) {
        let mut project = testing::synth_project(SynthPreset::Bass);
        project.sample_rate = sample_rate;
        let plan = || Plan::song(&project, &SoundBank::new(sample_rate));
        let mut heard = vec![0.0; 2 * plan().mix.length() as usize];
        Sequencer::new(plan(), 0, None).render(&mut heard);
        (plan(), heard)
    }

    fn exported(plan: Plan, format: Format) -> (Audio, u64) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a").with_extension(format.extension());
        export(plan, format, &path).unwrap();
        let size = path.metadata().unwrap().len();
        (decode::decode(&path).unwrap(), size)
    }

    #[test]
    fn a_flac_loses_nothing() {
        let (plan, heard) = long_song(testing::RATE);
        let (flac, size) = exported(plan, Format::Flac);
        assert_eq!((flac.channels, flac.sample_rate), (2, testing::RATE));
        assert_eq!(flac.samples.len(), heard.len());
        for (written, heard) in flac.samples.iter().zip(&heard) {
            assert!((written - heard).abs() < 1e-6);
        }
        assert!(size < heard.len() as u64 * 3);
    }

    /// Before, a block like these took gigabytes.
    #[test]
    fn a_loud_noise_fits_in_a_flac() {
        const FRAMES: usize = 100_000;
        let mut seed = 1_u32;
        let noise: Vec<f32> = (0..FRAMES)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                seed as f32 / u32::MAX as f32 * 1.6 - 0.8
            })
            .collect();
        let mut project = testing::project();
        project.tracks.truncate(1);
        let clip = &mut project.tracks[0].audio_clips_mut().unwrap()[0];
        (clip.source_start, clip.length) = (0, FRAMES as u64);
        let mut bank = testing::bank();
        let source = Source::new(noise, 1, testing::RATE);
        bank.audio.insert("a.wav".into(), Arc::new(source));

        let plan = || Plan::song(&project, &bank);
        let (flac, size) = exported(plan(), Format::Flac);
        let (wav, wav_size) = exported(plan(), Format::Wav24);
        assert_eq!(flac.samples, wav.samples);
        assert!(size < wav_size * 101 / 100);
    }

    #[test]
    fn a_wav_of_16_bits_only_loses_what_does_not_fit() {
        let (plan, heard) = long_song(testing::RATE);
        let (wav, _) = exported(plan, Format::Wav16);
        assert_eq!(wav.samples.len(), heard.len());
        for (written, heard) in wav.samples.iter().zip(&heard) {
            assert!((written - heard).abs() < 1.0 / 32_000.0);
        }
    }

    #[test]
    fn an_mp3_sounds_like_the_song_and_begins_at_the_same_time() {
        for format in [Format::Mp3Best, Format::Mp3Small] {
            let (plan, heard) = long_song(testing::RATE);
            let (mp3, _) = exported(plan, format);
            assert_eq!((mp3.channels, mp3.sample_rate), (2, testing::RATE));
            assert!(mp3.samples.len().abs_diff(heard.len()) <= 2 * 1_152);
            let difference: f32 = mp3
                .samples
                .iter()
                .zip(&heard)
                .map(|(a, b)| (a - b).powi(2))
                .sum();
            let energy: f32 = heard.iter().map(|value| value.powi(2)).sum();
            assert!(difference < energy / 100.0, "{}", difference / energy);
        }
    }

    #[test]
    fn a_rate_that_does_not_fit_in_an_mp3_is_converted() {
        let (plan, heard) = long_song(96_000);
        let (mp3, _) = exported(plan, Format::Mp3Best);
        assert_eq!(mp3.sample_rate, 48_000);
        assert!(mp3.samples.len().abs_diff(heard.len() / 2) <= 4 * 1_152);
    }

    #[test]
    fn the_tracks_apart_are_the_song_together() {
        let mut project = testing::synth_project(SynthPreset::Bass);
        project.mixer.volume_db = -9.0;
        project.tracks[0].effects.echo = 0.5;
        project.tracks[0].effects.reverb = 0.5;
        let mut other = project.tracks[0].clone();
        (other.id, other.pan, other.volume_db) = (9, -0.5, -6.0);
        other.effects.echo = 0.2;
        project.tracks.push(other);

        let render = |project: &Project, length: usize| {
            let plan = Plan::song(project, &SoundBank::new(testing::RATE));
            let mut out = vec![0.0; length];
            Sequencer::new(plan, 0, None).render(&mut out);
            out
        };
        let length = 2 * 4 * testing::RATE as usize;
        let song = render(&project, length);
        let first = render(&project.with_only(1).unwrap(), length);
        project.tracks[1].muted = true;
        let second = render(&project.with_only(9).unwrap(), length);
        assert!(second.iter().any(|sample| sample.abs() > 0.01));
        for ((song, first), second) in song.iter().zip(&first).zip(&second) {
            assert!((song - first - second).abs() < 1e-4);
        }
    }

    #[test]
    fn each_track_has_its_file_in_a_new_folder() {
        let root = tempfile::tempdir().unwrap();
        let folder = free_path(root.path().join("Vol. 1"));
        let plan = || Plan::song(&testing::project(), &testing::bank());
        let tracks = ["Voz", "Bajo/808", "Voz", "Coro"].map(|name| (name.into(), plan()));
        export_tracks(tracks.into(), Format::Wav16, &folder).unwrap();

        let files = std::fs::read_dir(&folder).unwrap();
        let mut names: Vec<_> = files.map(|file| file.unwrap().file_name()).collect();
        names.sort();
        assert_eq!(
            names,
            ["01 Voz.wav", "02 Bajo-808.wav", "03 Voz.wav", "04 Coro.wav"]
        );
        // The next time nothing is replaced.
        let next = free_path(folder.clone());
        assert_ne!(next, folder);
        assert!(!next.exists());
        let file = free_path(folder.join("01 Voz.wav"));
        assert_eq!(file, folder.join("01 Voz 2.wav"));
        let empty = export_tracks(Vec::new(), Format::Wav16, &next);
        assert_eq!(empty, Err(Error::NothingToExport));
    }

    #[test]
    fn a_mix_that_is_too_loud_is_limited() {
        let folder = tempfile::tempdir().unwrap();
        let mut project = testing::project();
        project.tracks[0].audio_clips_mut().unwrap()[0].source_start = 800;
        let mut louder = project.tracks[0].clone();
        louder.id = 9;
        louder.volume_db = 6.0;
        project.tracks.push(louder);

        let path = folder.path().join("a.wav");
        let reduction =
            export(Plan::song(&project, &testing::bank()), Format::Wav24, &path).unwrap();
        assert!(reduction > 1.0);
        let written = wav::read(&path).unwrap().samples;
        assert!(written.iter().all(|sample| sample.abs() < 0.991));
    }

    #[test]
    fn an_empty_project_is_not_exported() {
        let empty = Project {
            tracks: Vec::new(),
            ..testing::project()
        };
        let plan = Plan::song(&empty, &testing::bank());

        assert!(export(plan, Format::Wav24, Path::new("nada.wav")).is_err());
    }
}
