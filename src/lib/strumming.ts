// What the editor of chords knows about them: their names, which ones fit in a
// key, and rhythms to start from. Rust decides the shapes and how they sound.
import { NOTE_NAMES, SCALES } from "./notes";
import type { Chord, ChordKind, Key, PlacedChord, Stroke } from "./types";

/** What is written after the note, and how it is read. */
export const CHORD_KINDS: Record<ChordKind, { suffix: string; name: string }> = {
  major: { suffix: "", name: "mayor" },
  minor: { suffix: "m", name: "menor" },
  seventh: { suffix: "7", name: "séptima" },
  majorSeventh: { suffix: "maj7", name: "mayor con séptima" },
  minorSeventh: { suffix: "m7", name: "menor con séptima" },
  sus2: { suffix: "sus2", name: "suspendido en segunda" },
  sus4: { suffix: "sus4", name: "suspendido en cuarta" },
  sixth: { suffix: "6", name: "con sexta" },
  addNinth: { suffix: "add9", name: "con novena" },
  power: { suffix: "5", name: "solo nota y quinta" },
  diminished: { suffix: "dim", name: "disminuido" },
  halfDiminished: { suffix: "m7♭5", name: "semidisminuido" },
  augmented: { suffix: "aum", name: "aumentado" },
};

export function chordLabel({ root, kind }: Chord): string {
  const { suffix } = CHORD_KINDS[kind];
  return suffix ? `${NOTE_NAMES[root]} ${suffix}` : NOTE_NAMES[root];
}

export const chordTitle = ({ root, kind }: Chord) =>
  `${NOTE_NAMES[root]} ${CHORD_KINDS[kind].name}`;

const isMinor = (key: Key) => {
  const { steps } = SCALES[key.scale];
  return steps.includes(3) && !steps.includes(4);
};

/** Without a key, the one of the white keys. */
const DEFAULT_KEY: Key = { root: 0, scale: "major" };

/** The chords made only with notes of the key, from its main note up. */
export function chordsOf(songKey: Key | null): Chord[] {
  const key = songKey ?? DEFAULT_KEY;
  let { steps } = SCALES[key.scale];
  // Scales with fewer notes borrow the ones they lack.
  if (steps.length !== 7) steps = SCALES[isMinor(key) ? "minor" : "major"].steps;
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

type Progression = { name: string; chords: [semitones: number, kind: ChordKind][] };

const MAJOR_PROGRESSIONS: Progression[] = [
  { name: "Pop", chords: [[0, "major"], [7, "major"], [9, "minor"], [5, "major"]] },
  { name: "Balada", chords: [[0, "major"], [9, "minor"], [5, "major"], [7, "major"]] },
  { name: "Clásica", chords: [[0, "major"], [5, "major"], [7, "seventh"], [0, "major"]] },
];
const MINOR_PROGRESSIONS: Progression[] = [
  { name: "Pop", chords: [[0, "minor"], [8, "major"], [3, "major"], [10, "major"]] },
  { name: "Balada", chords: [[0, "minor"], [5, "minor"], [10, "major"], [3, "major"]] },
  { name: "Andaluza", chords: [[0, "minor"], [10, "major"], [8, "major"], [7, "major"]] },
  { name: "Clásica", chords: [[0, "minor"], [5, "minor"], [7, "seventh"], [0, "minor"]] },
];

/** Well-known series of chords, by name. */
export function progressionsOf(songKey: Key | null): Record<string, Chord[]> {
  const key = songKey ?? DEFAULT_KEY;
  const list = isMinor(key) ? MINOR_PROGRESSIONS : MAJOR_PROGRESSIONS;
  return Object.fromEntries(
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

export const STROKES: Record<
  Exclude<Stroke, "rest">,
  { name: string; mark: string; hint: string }
> = {
  down: { name: "Abajo", mark: "↓", hint: "Todas las cuerdas, de la gruesa a la delgada" },
  up: { name: "Arriba", mark: "↑", hint: "Las cuerdas delgadas, de vuelta y más suave" },
  muted: { name: "Apagado", mark: "×", hint: "Todas las cuerdas con la mano encima: un golpe seco" },
  bass: { name: "Bajo", mark: "B", hint: "Solo la cuerda más grave del acorde" },
  third: { name: "Cuerda 3", mark: "3", hint: "Una sola cuerda, para arpegios" },
  second: { name: "Cuerda 2", mark: "2", hint: "Una sola cuerda, para arpegios" },
  first: { name: "Cuerda 1", mark: "1", hint: "La cuerda más delgada, para arpegios" },
};

/** One character for each sixteenth, in bars of four beats and of three. */
const RHYTHMS: Record<string, [four: string, three: string]> = {
  Pop: ["↓...↓.↑...↑.↓.↑.", "↓...↓.↑.↓.↑."],
  Balada: ["↓.......↓...↓.↑.", "↓.......↓.↑."],
  Percutido: ["↓...×.↑...↑.×.↑.", "↓...×.↑.×.↑."],
  Vals: ["B...↓...↓...↓...", "B...↓...↓..."],
  Arpegio: ["B.3.2.1.2.3.2.3.", "B.3.2.1.2.3."],
};

export const RHYTHM_NAMES = Object.fromEntries(Object.keys(RHYTHMS).map((name) => [name, name]));

/** Fills a bar of any length. */
export function rhythm(name: string, steps: number): Stroke[] {
  const [four, three] = RHYTHMS[name];
  const marks = steps % 16 !== 0 && steps % 12 === 0 ? three : four;
  const strokes = Object.entries(STROKES) as [Stroke, { mark: string }][];
  return Array.from({ length: steps }, (_, step) => {
    const mark = marks[step % marks.length];
    return strokes.find(([, stroke]) => stroke.mark === mark)?.[0] ?? "rest";
  });
}

/** Strokes of the visible steps, with silence where nothing was written. */
export const strokesOf = (strokes: Stroke[], steps: number): Stroke[] =>
  Array.from({ length: steps }, (_, step) => strokes[step] ?? "rest");
