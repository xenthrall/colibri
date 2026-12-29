import type { ExamplePattern, SynthPreset, Wave } from "./types";

export const PRESETS: Record<SynthPreset, string> = {
  bass: "Bajo",
  subBass: "Bajo profundo",
  electricPiano: "Piano eléctrico",
  organ: "Órgano",
  pad: "Colchón",
  bell: "Campana",
  pluck: "Cuerda pulsada",
  lead: "Solista",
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
