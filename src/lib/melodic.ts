import type { ExamplePattern, GuitarPreset, PianoPreset, SynthPreset, Wave } from "./types";

export const PIANO_PRESETS: Record<PianoPreset, string> = {
  concert: "Piano de concierto",
  intimate: "Piano íntimo",
  bright: "Piano brillante",
};

export const GUITAR_PRESETS: Record<GuitarPreset, string> = {
  steel: "Guitarra de acero",
  nylon: "Guitarra de nailon",
  jazz: "Guitarra de jazz",
};

const SALAMANDER =
  "Grabaciones de un piano de cola: Salamander Grand Piano, de Alexander Holm (CC BY 3.0), adaptadas para Colibrí.";

/** Who recorded each instrument. Some licenses require it to be in sight. */
export const CREDITS: Record<PianoPreset | GuitarPreset, string> = {
  concert: SALAMANDER,
  intimate: SALAMANDER,
  bright: SALAMANDER,
  steel:
    "Grabaciones: FSS Steel-String Acoustic Guitar, de Gary Campion (FlameStudios) y el proyecto FreePats (GPL 3 con excepción para canciones), adaptadas para Colibrí.",
  nylon:
    "Grabaciones: Spanish Classical Guitar, del proyecto FreePats (CC0), adaptadas para Colibrí.",
  jazz: "Grabaciones: Shinyguitar, de D. Smolken, Karoryfer Samples (CC0), adaptadas para Colibrí.",
};

export const PRESETS: Record<SynthPreset, string> = {
  bass: "Bajo",
  subBass: "Bajo profundo",
  bass808: "808",
  electricPiano: "Piano eléctrico",
  organ: "Órgano",
  pad: "Colchón",
  bell: "Campana",
  pluck: "Cuerda pulsada",
  lead: "Solista",
  voice: "Voz",
};

export const WAVES: Record<Wave, string> = {
  sine: "Seno",
  triangle: "Triángulo",
  saw: "Sierra",
  square: "Cuadrada",
};

/** Melodies to start from. They share their chords, so they fit together. */
export const MELODIES: Partial<Record<ExamplePattern, string>> = {
  chords: "Acordes largos",
  arpeggio: "Arpegio",
  bassLine: "Línea de bajo",
};
