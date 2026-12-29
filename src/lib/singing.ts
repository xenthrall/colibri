// The notes that were sung in each recording, asked once.
import { singing } from "./api";
import { noteName } from "./notes";
import type { Clip, Key, Singing, TuningPreset } from "./types";

export const TUNING_PRESETS: Record<TuningPreset, string> = {
  natural: "Natural",
  marked: "Marcada",
  robot: "Robótica",
};

const cache = new Map<string, Promise<Singing>>();

/** The key decides which notes there are. */
export function getSinging(source: string, key: Key | null): Promise<Singing> {
  const id = `${key?.root} ${key?.scale} ${source}`;
  let found = cache.get(id);
  if (!found) {
    found = singing(source);
    cache.set(id, found);
    // A failed request must not stay in the cache, so it can be retried.
    found.catch(() => cache.delete(id));
  }
  return found;
}

/** Another project can use the same file names for different sounds. */
export function forgetSinging() {
  cache.clear();
}

/** What is sung at a place of the song: how far it is from its note. */
export function sungAt(singing: Singing, clip: Clip, position: number) {
  const place = position - clip.timelineStart + clip.sourceStart;
  const note = singing.notes.find(({ start, length }) => place >= start && place < start + length);
  const cents = singing.line[Math.floor(place / singing.step)];
  if (!note || !cents) return null;
  return { note: noteName(note.pitch), away: cents - note.pitch * 100 };
}
