// The name of a group of notes that sound together.
import { NOTE_NAMES } from "./notes";

/** Semitones above the root, and how the chord is called. */
const CHORDS: [steps: number[], name: string][] = [
  [[0, 4, 7], "mayor"],
  [[0, 3, 7], "menor"],
  [[0, 3, 6], "disminuido"],
  [[0, 4, 8], "aumentado"],
  [[0, 2, 7], "sus2"],
  [[0, 5, 7], "sus4"],
  [[0, 4, 7, 10], "7"],
  [[0, 4, 7, 11], "mayor 7"],
  [[0, 3, 7, 10], "menor 7"],
  [[0, 3, 7, 11], "menor con 7 mayor"],
  [[0, 3, 6, 10], "semidisminuido"],
  [[0, 3, 6, 9], "disminuido 7"],
  [[0, 4, 7, 9], "6"],
  [[0, 3, 7, 9], "menor 6"],
  [[0, 2, 4, 7], "con novena"],
  [[0, 2, 3, 7], "menor con novena"],
  [[0, 2, 4, 7, 10], "9"],
  [[0, 2, 4, 7, 11], "mayor 9"],
  [[0, 2, 3, 7, 10], "menor 9"],
  // The fifth is the note that is missed the least.
  [[0, 4, 10], "7"],
  [[0, 4, 11], "mayor 7"],
  [[0, 3, 10], "menor 7"],
];

const names = new Map(CHORDS.map(([steps, name]) => [steps.join(" "), name]));

/** `null` if they are not a known chord. */
export function chordName(pitches: Iterable<number>): string | null {
  const sorted = [...pitches].sort((a, b) => a - b);
  if (sorted.length < 3) return null;
  const notes = [...new Set(sorted.map((pitch) => pitch % 12))];
  const [bass] = notes;
  // With the lowest note as root if it is possible: the same notes can have
  // several names, and that one is how it is heard.
  for (const root of notes) {
    const steps = notes.map((note) => (note - root + 12) % 12).sort((a, b) => a - b);
    const name = names.get(steps.join(" "));
    if (!name) continue;
    const chord = `${NOTE_NAMES[root]} ${name}`;
    return root === bass ? chord : `${chord}, bajo en ${NOTE_NAMES[bass]}`;
  }
  return null;
}
