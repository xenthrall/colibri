import { loadPeaks } from "./api";

/** Mirrors `LEVELS` in `colibri-audio/src/peaks.rs`. */
const LEVELS = [64, 256, 1024, 4096];

const cache = new Map<string, Promise<Int16Array>>();

/** The coarsest level that still has at least one peak per pixel. */
export function levelFor(samplesPerPixel: number): number {
  return LEVELS.findLast((level) => level <= samplesPerPixel) ?? LEVELS[0];
}

export function getPeaks(source: string, level: number): Promise<Int16Array> {
  const key = `${level}:${source}`;
  let peaks = cache.get(key);
  if (!peaks) {
    peaks = loadPeaks(source, level);
    cache.set(key, peaks);
    // A failed request must not stay in the cache, so it can be retried.
    peaks.catch(() => cache.delete(key));
  }
  return peaks;
}
