import type { DrumSound, ExamplePattern } from "./types";

/** From top to bottom, as they are usually drawn: cymbals above, kick below. */
export const DRUM_SOUNDS: { sound: DrumSound; name: string; pitch: number }[] = [
  { sound: "clap", name: "Palmas", pitch: 39 },
  { sound: "openHat", name: "Platillo abierto", pitch: 46 },
  { sound: "closedHat", name: "Platillo cerrado", pitch: 42 },
  { sound: "snare", name: "Caja", pitch: 38 },
  { sound: "kick", name: "Bombo", pitch: 36 },
];

/** Patterns to start from. */
export const RHYTHMS: Partial<Record<ExamplePattern, string>> = {
  pop: "Pop",
  ballad: "Balada",
  hipHop: "Hip hop",
};
