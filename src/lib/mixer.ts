// Names and limits of the effects. The limits mirror `model/effects.rs`.
import { proportional } from "./units";
import type { EchoTime, EffectsPreset, Space } from "./types";

export const EFFECTS_PRESETS: Record<EffectsPreset, string> = {
  clean: "Limpio",
  voice: "Voz",
  bass: "Bajo",
  drums: "Batería",
  pad: "Colchón",
};

export const ECHO_TIMES: Record<EchoTime, string> = {
  sixteenth: "Semicorchea",
  eighthTriplet: "Tresillo de corchea",
  eighth: "Corchea",
  dottedEighth: "Corchea con puntillo",
  quarterTriplet: "Tresillo de negra",
  quarter: "Negra",
  half: "Blanca",
};

export const SPACES: Record<Space, string> = {
  room: "Cuarto",
  hall: "Sala",
  cathedral: "Catedral",
};

/** Where a frequency goes in the drawing of the equalizer. */
export const audible = proportional(20, 20_000);
export const MAX_LOW_CUT = 1000;
export const MAX_BAND_DB = 15;
