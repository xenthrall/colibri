//! Creates the demos in `demos/canciones`, with their mix, to listen to them
//! without opening the application.

use std::path::Path;

use colibri_audio::Result;
use colibri_audio::engine::mix::Mix;
use colibri_audio::files::export::export_wav;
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
        let mix = Mix::new(session.project(), session.bank());
        let sample_rate = session.project().sample_rate;
        let peak = export_wav(&mix, sample_rate, &folder.with_extension("wav"))?;
        let seconds = mix.length() / u64::from(sample_rate);
        println!("{}: {seconds} s, pico {peak:.2}", demo.name);
    }
    Ok(())
}
