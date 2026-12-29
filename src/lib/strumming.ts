// What the editor of chords knows about them: how they are written, which ones fit in a
// key, and rhythms to start from. Rust decides the shapes and how they sound.
import { language, t } from "./i18n/index.svelte";
import type { Texts } from "./i18n/es";
import { SCALES } from "./notes";
import type { Chord, ChordKind, Key, PlacedChord, Stroke } from "./types";

const SUFFIXES: Record<Exclude<ChordKind, "augmented">, string> = {
  major: "",
  minor: "m",
  seventh: "7",
  majorSeventh: "maj7",
  minorSeventh: "m7",
  sus2: "sus2",
  sus4: "sus4",
  sixth: "6",
  addNinth: "add9",
  power: "5",
  diminished: "dim",
  halfDiminished: "m7♭5",
};

/** What is written after the note. */
export const chordSuffix = (kind: ChordKind) =>
  kind === "augmented" ? t.chords.augmentedSuffix : SUFFIXES[kind];

export function chordLabel({ root, kind }: Chord): string {
  const suffix = chordSuffix(kind);
  // `Cm7`, but `Do m7`: a word needs the space.
  const space = suffix && !language.usesLetters ? " " : "";
  return `${language.notes[root]}${space}${suffix}`;
}

export const chordTitle = ({ root, kind }: Chord) =>
  `${language.notes[root]} ${t.chords.kinds[kind]}`;

const isMinor = (key: Key) => {
  const steps = SCALES[key.scale];
  return steps.includes(3) && !steps.includes(4);
};

/** Without a key, the one of the white keys. */
const DEFAULT_KEY: Key = { root: 0, scale: "major" };

/** The chords made only with notes of the key, from its main note up. */
export function chordsOf(songKey: Key | null): Chord[] {
  const key = songKey ?? DEFAULT_KEY;
  let steps = SCALES[key.scale];
  // Scales with fewer notes borrow the ones they lack.
  if (steps.length !== 7) steps = SCALES[isMinor(key) ? "minor" : "major"];
  const kinds: Record<string, ChordKind> = {
    "4 7": "major",
    "3 7": "minor",
    "3 6": "diminished",
    "4 8": "augmented",
  };
  return steps.map((step, index) => {
    const above = (count: number) => (steps[(index + count) % 7] - step + 12) % 12;
    return {
      root: (key.root + step) % 12,
      kind: kinds[`${above(2)} ${above(4)}`] ?? "major",
    };
  });
}

export type ProgressionName = keyof Texts["chords"]["progressions"];
type Progression = { name: ProgressionName; chords: [semitones: number, kind: ChordKind][] };

const MAJOR_PROGRESSIONS: Progression[] = [
  { name: "pop", chords: [[0, "major"], [7, "major"], [9, "minor"], [5, "major"]] },
  { name: "ballad", chords: [[0, "major"], [9, "minor"], [5, "major"], [7, "major"]] },
  { name: "classic", chords: [[0, "major"], [5, "major"], [7, "seventh"], [0, "major"]] },
];
const MINOR_PROGRESSIONS: Progression[] = [
  { name: "pop", chords: [[0, "minor"], [8, "major"], [3, "major"], [10, "major"]] },
  { name: "ballad", chords: [[0, "minor"], [5, "minor"], [10, "major"], [3, "major"]] },
  { name: "andalusian", chords: [[0, "minor"], [10, "major"], [8, "major"], [7, "major"]] },
  { name: "classic", chords: [[0, "minor"], [5, "minor"], [7, "seventh"], [0, "minor"]] },
];

/** Well-known series of chords, by name. */
export function progressionsOf(songKey: Key | null): Map<ProgressionName, Chord[]> {
  const key = songKey ?? DEFAULT_KEY;
  const list = isMinor(key) ? MINOR_PROGRESSIONS : MAJOR_PROGRESSIONS;
  return new Map(
    list.map(({ name, chords }) => [
      name,
      chords.map(([semitones, kind]) => ({ root: (key.root + semitones) % 12, kind })),
    ]),
  );
}

/** One chord in each bar, starting over if there are more bars. */
export const inBars = (chords: Chord[], bars: number, bar: number): PlacedChord[] =>
  Array.from({ length: bars }, (_, index) => ({
    start: index * bar,
    chord: chords[index % chords.length],
  }));

export type Brush = Exclude<Stroke, "rest">;

/** How each stroke is drawn. */
export const STROKES: Record<Brush, string> = {
  down: "↓",
  up: "↑",
  muted: "×",
  bass: "B",
  third: "3",
  second: "2",
  first: "1",
};

export type RhythmName = keyof Texts["chords"]["rhythms"];
/** One character for each sixteenth, in bars of four beats and of three. */
const RHYTHMS: Record<RhythmName, [four: string, three: string]> = {
  pop: ["↓...↓.↑...↑.↓.↑.", "↓...↓.↑.↓.↑."],
  ballad: ["↓.......↓...↓.↑.", "↓.......↓.↑."],
  percussive: ["↓...×.↑...↑.×.↑.", "↓...×.↑.×.↑."],
  waltz: ["B...↓...↓...↓...", "B...↓...↓..."],
  arpeggio: ["B.3.2.1.2.3.2.3.", "B.3.2.1.2.3."],
};

/** Fills a bar of any length. */
export function rhythm(name: RhythmName, steps: number): Stroke[] {
  const [four, three] = RHYTHMS[name];
  const marks = steps % 16 !== 0 && steps % 12 === 0 ? three : four;
  const strokes = Object.entries(STROKES) as [Brush, string][];
  return Array.from({ length: steps }, (_, step) => {
    const mark = marks[step % marks.length];
    return strokes.find(([, drawn]) => drawn === mark)?.[0] ?? "rest";
  });
}

/** Strokes of the visible steps, with silence where nothing was written. */
export const strokesOf = (strokes: Stroke[], steps: number): Stroke[] =>
  Array.from({ length: steps }, (_, step) => strokes[step] ?? "rest");
