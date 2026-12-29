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

/**
 * We hear times and frequencies by proportions: from 1 to 2 there is as much
 * distance as from 10 to 20. Turns a value into its place on a slider, from 0
 * to 1, and back.
 */
export function proportional(min: number, max: number) {
  const span = Math.log(max / min);
  return {
    place: (value: number) => Math.log(Math.min(max, Math.max(min, value)) / min) / span,
    value: (place: number) => min * Math.exp(place * span),
  };
}

export function formatTime(seconds: number): string {
  return seconds < 1
    ? `${Math.round(seconds * 1000)} ms`
    : `${seconds.toFixed(1).replace(".", ",")} s`;
}

export function formatFrequency(hertz: number): string {
  return hertz < 1000
    ? `${Math.round(hertz)} Hz`
    : `${(hertz / 1000).toFixed(1).replace(".", ",")} kHz`;
}

export const formatPercent = (value: number) => `${Math.round(value * 100)} %`;
