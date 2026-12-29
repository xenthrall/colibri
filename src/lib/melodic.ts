import type { ExamplePattern, PianoPreset, SynthPreset, Wave } from "./types";

export const PIANO_PRESETS: Record<PianoPreset, string> = {
  concert: "Piano de concierto",
  intimate: "Piano íntimo",
  bright: "Piano brillante",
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
  chords: "Acordes",
  arpeggio: "Arpegio",
  bassLine: "Línea de bajo",
};
