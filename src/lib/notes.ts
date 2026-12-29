// What the piano roll knows about notes: their names, their scales and how a
// group of them moves. Nothing here changes the song.
import type { Key, Note, Scale } from "./types";

export const PITCHES = 128;
/** A note can be shortened up to a sixty-fourth, even without the grid. */
export const MIN_NOTE = 60;

export const NOTE_NAMES = [
  "Do",
  "Do♯",
  "Re",
  "Re♯",
  "Mi",
  "Fa",
  "Fa♯",
  "Sol",
  "Sol♯",
  "La",
  "La♯",
  "Si",
];

/** Semitones above the root. */
export const SCALES: Record<Scale, { name: string; steps: number[] }> = {
  major: { name: "mayor", steps: [0, 2, 4, 5, 7, 9, 11] },
  minor: { name: "menor", steps: [0, 2, 3, 5, 7, 8, 10] },
  harmonicMinor: { name: "menor armónica", steps: [0, 2, 3, 5, 7, 8, 11] },
  dorian: { name: "dórica", steps: [0, 2, 3, 5, 7, 9, 10] },
  majorPentatonic: { name: "pentatónica mayor", steps: [0, 2, 4, 7, 9] },
  minorPentatonic: { name: "pentatónica menor", steps: [0, 3, 5, 7, 10] },
  blues: { name: "blues", steps: [0, 3, 5, 6, 7, 10] },
};

/** `Do4` is the middle C. */
export function noteName(pitch: number): string {
  return `${NOTE_NAMES[pitch % 12]}${Math.floor(pitch / 12) - 1}`;
}

export const isBlackKey = (pitch: number) => [1, 3, 6, 8, 10].includes(pitch % 12);

export function inKey(pitch: number, key: Key): boolean {
  return SCALES[key.scale].steps.includes((pitch - key.root + 12) % 12);
}

/** The closest pitch of the key, from this one down. */
export function lowerToKey(pitch: number, key: Key | null): number {
  while (key && pitch > 0 && !inKey(pitch, key)) pitch--;
  return pitch;
}

/**
 * Moves a pitch some semitones or, with a key, some notes of its scale: that
 * way a chord keeps its shape and stays in tune with the song.
 */
export function movePitch(pitch: number, steps: number, key: Key | null): number {
  if (!key || steps === 0) return pitch + steps;
  let moved = lowerToKey(pitch, key);
  for (let left = Math.abs(steps); left > 0; ) {
    moved += Math.sign(steps);
    if (inKey((moved + 120) % 12, key)) left--;
  }
  return moved;
}

/** How many steps of `movePitch` there are between two pitches. */
export function stepsBetween(from: number, to: number, key: Key | null): number {
  if (!key) return to - from;
  const [low, high] = [lowerToKey(Math.min(from, to), key), lowerToKey(Math.max(from, to), key)];
  let steps = 0;
  for (let pitch = low + 1; pitch <= high; pitch++) if (inKey(pitch, key)) steps++;
  return to < from ? -steps : steps;
}

/** Tells notes apart: Rust keeps only one in each place. */
export const placeOf = (note: Note) => `${note.start} ${note.pitch}`;

/** Moves a group without letting any note out of the pattern. */
export function moveNotes(
  notes: Note[],
  ticks: number,
  steps: number,
  key: Key | null,
  length: number,
): Note[] {
  const first = Math.min(...notes.map((note) => note.start));
  const end = Math.max(...notes.map((note) => note.start + note.length));
  const shift = Math.max(-first, Math.min(Math.max(0, length - end), ticks));
  const move = (steps: number) =>
    notes.map((note) => ({
      ...note,
      start: note.start + shift,
      pitch: movePitch(note.pitch, steps, key),
    }));
  const fits = (moved: Note[]) => moved.every(({ pitch }) => pitch >= 0 && pitch < PITCHES);
  while (steps !== 0 && !fits(move(steps))) steps -= Math.sign(steps);
  return move(steps);
}

/** Moves the end of a group of notes. */
export function stretchNotes(notes: Note[], ticks: number, min: number, length: number): Note[] {
  return notes.map((note) => {
    const room = Math.max(note.length, length - note.start);
    // A note that was already shorter than the minimum is not forced to grow.
    const shortest = Math.min(min, note.length);
    return { ...note, length: Math.max(shortest, Math.min(room, note.length + ticks)) };
  });
}

/**
 * Where a copy of some notes goes: in the same place or, if they are already
 * there, right after, as many times as needed. `null` if there is no room.
 */
export function pasteNotes(
  copied: Note[],
  existing: Note[],
  length: number,
  grid: number,
  beat: number,
): Note[] | null {
  if (copied.length === 0) return null;
  const first = Math.min(...copied.map((note) => note.start));
  const end = Math.max(...copied.map((note) => note.start + note.length));
  // One short note repeats on the grid; a phrase, on the beat.
  const unit = end - first <= grid ? grid : beat;
  const span = Math.max(1, Math.ceil(end / unit) - Math.floor(first / unit)) * unit;
  const taken = new Set(existing.map(placeOf));
  for (let shift = 0; ; shift += span) {
    const pasted = copied.map((note) => ({ ...note, start: note.start + shift }));
    if (pasted.some((note) => note.start >= length)) return null;
    if (pasted.some((note) => taken.has(placeOf(note)))) continue;
    return pasted.map((note) => ({
      ...note,
      length: Math.min(note.length, length - note.start),
    }));
  }
}
