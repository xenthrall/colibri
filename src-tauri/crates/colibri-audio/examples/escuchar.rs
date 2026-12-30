//! What Colibrí finds in some recordings, to compare it with what is known:
//!
//! ```bash
//! cargo run -p colibri-audio --example escuchar -- cancion.mp3 otra.wav
//! ```

use std::path::Path;
use std::time::Instant;

use colibri_audio::files::decode::decode;
use colibri_audio::files::source::Source;
use colibri_audio::hearing::hear;
use colibri_audio::model::tempo::Tempo;

fn main() -> Result<(), String> {
    for path in std::env::args().skip(1) {
        let audio = decode(Path::new(&path)).map_err(|error| error.to_string())?;
        let source = Source::new(audio.samples, audio.channels, audio.sample_rate);
        let start = Instant::now();
        let heard = hear(&source, Tempo::default());
        println!("{path}: {heard:?} ({:.1} s)", start.elapsed().as_secs_f32());
        let start = Instant::now();
        let sounding = source.sounding().map_err(|error| error.to_string())?;
        let notes = [0.0, 0.5, 1.0].map(|amount| sounding.notes(amount).len());
        println!(
            "  notes: {notes:?} ({:.1} s)",
            start.elapsed().as_secs_f32()
        );
    }
    Ok(())
}
