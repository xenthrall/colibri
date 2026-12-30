//! Asks for a base without the application, to compare models and prompts:
//!
//! ```bash
//! CLAVE=… cargo run -p colibri-assistant --example componer -- xiaomi mimo-v2.6-flash quick "Un bolero triste" salida.mp3
//! ```
//!
//! With the folder of a project at the end, it asks for a change to that song.

use std::path::Path;
use std::time::Instant;

use colibri_assistant::provider::{Care, Connection};
use colibri_assistant::{Assistant, Model};
use colibri_audio::engine::mix::SoundBank;
use colibri_audio::engine::sequencer::Plan;
use colibri_audio::files::export::{Format, export};
use colibri_audio::files::session::Session;
use colibri_audio::model::composer::Composer;
use colibri_audio::model::project::Project;

#[tokio::main]
async fn main() -> Result<(), String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (arguments, folder) = arguments.split_at(arguments.len().min(5));
    let [provider, model, care, request, output] = arguments else {
        return Err(
            "faltan: proveedor, modelo, cuidado (quick o slow), pedido y archivo MP3".into(),
        );
    };
    let said = |error: colibri_assistant::Error| format!("{error:?}");
    let provider = serde_json::from_value(provider.as_str().into());
    let provider = provider.map_err(|error| error.to_string())?;
    let care: Care = serde_json::from_value(care.as_str().into()).map_err(|e| e.to_string())?;
    let key = std::env::var("CLAVE").map_err(|_| "falta CLAVE")?;
    let connection = Connection::new(provider, key).map_err(said)?;
    println!("{:?}", connection.models().await.map_err(said)?);

    let start = Instant::now();
    let assistant = Assistant::default();
    let model = Model {
        connection,
        name: model.clone(),
        care,
    };
    let song = match folder.first() {
        Some(folder) => {
            let session = Session::open(Path::new(folder)).map_err(|error| error.to_string())?;
            session.project().clone()
        }
        None => Project::new("Prueba".into(), 48_000),
    };
    let progress = |step| println!("{:>4} s  {step:?}", start.elapsed().as_secs());
    if folder.is_empty() {
        let base = assistant.compose(&model, request, &song, progress).await;
        println!("{:?}", base.map_err(said)?);
    } else {
        let change = assistant.change(&model, request, &song, None, progress);
        println!("{:?}", change.await.map_err(said)?);
    }
    println!("{:>4} s", start.elapsed().as_secs());

    let mut composer = Composer::new(song);
    if let Some(written) = assistant.ready() {
        written.write(&mut composer).map_err(said)?;
    }
    let song = composer.finish();
    // To see what is different: the MP3 does not tell.
    let written = serde_json::to_string_pretty(&song).map_err(|error| error.to_string())?;
    std::fs::write(Path::new(output).with_extension("json"), written)
        .map_err(|error| error.to_string())?;
    let plan = Plan::song(&song, &SoundBank::new(song.sample_rate));
    export(plan, Format::Mp3Small, Path::new(output)).map_err(|error| error.to_string())?;
    Ok(())
}
