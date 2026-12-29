import type { DrumSound, ExamplePattern, Note } from "./types";

/** From top to bottom, as they are usually drawn: cymbals above, kick below. */
export const DRUM_SOUNDS: { sound: DrumSound; name: string; pitch: number }[] = [
  { sound: "clap", name: "Palmas", pitch: 39 },
  { sound: "openHat", name: "Platillo abierto", pitch: 46 },
  { sound: "closedHat", name: "Platillo cerrado", pitch: 42 },
  { sound: "snare", name: "Caja", pitch: 38 },
  { sound: "kick", name: "Bombo", pitch: 36 },
];

export const EXAMPLE_PATTERNS: Record<ExamplePattern, string> = {
  pop: "Pop",
  ballad: "Balada",
  hipHop: "Hip hop",
};

/** Row of a note in the drawing, or -1 if this kit cannot play it. */
export function rowOf(note: Note): number {
  return DRUM_SOUNDS.findIndex(({ pitch }) => pitch === note.pitch);
}
