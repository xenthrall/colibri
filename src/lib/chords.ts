// The name of a group of notes that sound together.
import { language, t } from "./i18n/index.svelte";
import type { Texts } from "./i18n/es";

type Heard = keyof Texts["chords"]["heard"];

/** Semitones above the root, and how the chord is called. */
const CHORDS: [steps: number[], name: Heard][] = [
  [[0, 4, 7], "major"],
  [[0, 3, 7], "minor"],
  [[0, 3, 6], "diminished"],
  [[0, 4, 8], "augmented"],
  [[0, 2, 7], "sus2"],
  [[0, 5, 7], "sus4"],
  [[0, 4, 7, 10], "seventh"],
  [[0, 4, 7, 11], "majorSeventh"],
  [[0, 3, 7, 10], "minorSeventh"],
  [[0, 3, 7, 11], "minorMajorSeventh"],
  [[0, 3, 6, 10], "halfDiminished"],
  [[0, 3, 6, 9], "diminishedSeventh"],
  [[0, 4, 7, 9], "sixth"],
  [[0, 3, 7, 9], "minorSixth"],
  [[0, 2, 4, 7], "addNinth"],
  [[0, 2, 3, 7], "minorAddNinth"],
  [[0, 2, 4, 7, 10], "ninth"],
  [[0, 2, 4, 7, 11], "majorNinth"],
  [[0, 2, 3, 7, 10], "minorNinth"],
  // The fifth is the note that is missed the least.
  [[0, 4, 10], "seventh"],
  [[0, 4, 11], "majorSeventh"],
  [[0, 3, 10], "minorSeventh"],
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
    const chord = `${language.notes[root]} ${t.chords.heard[name]}`;
    return root === bass ? chord : t.chords.over(chord, language.notes[bass]);
  }
  return null;
}
