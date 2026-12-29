import type { DrumSound, ExamplePattern } from "./types";

/** From top to bottom, as they are usually drawn: cymbals above, kick below. */
export const DRUM_SOUNDS: { sound: DrumSound; pitch: number }[] = [
  { sound: "crash", pitch: 49 },
  { sound: "ride", pitch: 51 },
  { sound: "openHat", pitch: 46 },
  { sound: "closedHat", pitch: 42 },
  { sound: "highTom", pitch: 50 },
  { sound: "midTom", pitch: 47 },
  { sound: "lowTom", pitch: 43 },
  { sound: "clap", pitch: 39 },
  { sound: "rim", pitch: 37 },
  { sound: "snare", pitch: 38 },
  { sound: "kick", pitch: 36 },
];

/** Patterns to start from. */
export const RHYTHMS: ExamplePattern[] = [
  "pop",
  "ballad",
  "hipHop",
  "rock",
  "funk",
  "rimBallad",
  "jazz",
  "tomFill",
];
