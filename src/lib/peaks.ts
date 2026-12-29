import { sourcePeaks } from "./api";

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
    peaks = sourcePeaks(source, level);
    cache.set(key, peaks);
    // A failed request must not stay in the cache, so it can be retried.
    peaks.catch(() => cache.delete(key));
  }
  return peaks;
}

/** Another project can use the same file names for different sounds. */
export function forgetPeaks() {
  cache.clear();
}

/** Peaks of the recording in progress. It grows without copying everything
 *  each time. */
export class LivePeaks {
  data = new Int16Array(4096);
  count = 0;

  append(peaks: Int16Array) {
    if (this.count + peaks.length > this.data.length) {
      const larger = new Int16Array((this.count + peaks.length) * 2);
      larger.set(this.data.subarray(0, this.count));
      this.data = larger;
    }
    this.data.set(peaks, this.count);
    this.count += peaks.length;
  }

  view(): Int16Array {
    return this.data.subarray(0, this.count);
  }
}
