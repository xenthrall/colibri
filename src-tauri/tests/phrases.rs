//! Rust sends codes and the interface has the phrases. This is the only place
//! where both are at hand to compare them: `npm run check` compares languages.

const AUDIO: &str = include_str!("../crates/colibri-audio/src/error.rs");
const ASSISTANT: &str = include_str!("../crates/colibri-assistant/src/error.rs");
const PHRASES: &str = include_str!("../../src/lib/i18n/es.ts");

/// The variants of an enum of `error.rs`, as they are written in JSON.
fn codes(file: &str, name: &str) -> Vec<String> {
    let start = format!("pub enum {name} {{\n");
    let body = file.split_once(&start).unwrap().1;
    let body = body.split_once("\n}").unwrap().0;
    body.lines()
        .filter_map(|line| line.strip_prefix("    "))
        .filter(|line| line.starts_with(|first: char| first.is_ascii_uppercase()))
        .map(|line| {
            let name = line.split([',', '(', ' ']).next().unwrap();
            name[..1].to_lowercase() + &name[1..]
        })
        .collect()
}

/// The phrases of a section of the language file.
fn has_phrase(section: &str, code: &str) -> bool {
    let start = format!("\n  {section}: {{\n");
    let body = PHRASES.split_once(&start).unwrap().1;
    let body = body.split_once("\n  },").unwrap().0;
    body.contains(&format!("\n    {code}:")) || body.starts_with(&format!("    {code}:"))
}

#[test]
fn every_code_has_a_phrase() {
    // `problems.ts` builds these from other phrases, or are errors from the other file.
    let composed = ["imports", "unknownPeakLevel", "problem", "studio"];
    let problems = &["problems", "problemsWith"][..];
    for (file, name, sections) in [
        (AUDIO, "Error", problems),
        (ASSISTANT, "Error", problems),
        (AUDIO, "Action", &["actions"]),
        (AUDIO, "DeviceProblem", &["deviceProblems"]),
        (AUDIO, "Notice", &["notices"]),
    ] {
        let codes = codes(file, name);
        assert!(codes.len() > 4, "{name}");
        for code in codes {
            let found = sections.iter().any(|section| has_phrase(section, &code));
            assert!(found || composed.contains(&code.as_str()), "{name}: {code}");
        }
    }
}
