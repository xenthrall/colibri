//! Creates the demos in `demos/canciones`, with their mix, to listen to them
//! without opening the application.

use std::path::Path;

use colibri_audio::Result;
use colibri_audio::engine::sequencer::Plan;
use colibri_audio::files::export::{Format, export};
use colibri_audio::files::session::Session;
use colibri_demos::DEMOS;

fn main() -> Result<()> {
    let output = Path::new(env!("CARGO_MANIFEST_DIR")).join("canciones");
    let wanted: Vec<String> = std::env::args().skip(1).collect();

    for demo in DEMOS {
        if !wanted.is_empty() && !wanted.iter().any(|wanted| wanted == demo.name) {
            continue;
        }
        let folder = colibri_demos::prepare(demo.name, &output)?;
        let session = Session::open(&folder)?;
        let song = Plan::song(session.project(), session.bank());
        let seconds = song.mix.length() / u64::from(song.clock.sample_rate);
        let reduction = export(song, Format::Wav24, &folder.with_extension("wav"))?;
        println!(
            "{}: {seconds} s, el limitador bajó {reduction:.1} dB",
            demo.name
        );
    }
    Ok(())
}
