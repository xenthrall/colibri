// Musical time, only to draw it. Rust decides when each thing sounds; see
// `src-tauri/crates/colibri-audio/src/model/tempo.rs`.
import type { Pattern, PatternClip, SnapStep, Tempo } from "./types";

export const TICKS_PER_QUARTER = 960;
/** A sixteenth note: one step of the drum machine. */
export const TICKS_PER_STEP = TICKS_PER_QUARTER / 4;

export function ticksPerBeat(tempo: Tempo): number {
  return (TICKS_PER_QUARTER * 4) / tempo.beatUnit;
}

export function ticksPerBar(tempo: Tempo): number {
  return ticksPerBeat(tempo) * tempo.beats;
}

export function samplesPerTick(tempo: Tempo, sampleRate: number): number {
  return (60 * 100 * sampleRate) / (tempo.centiBpm * TICKS_PER_QUARTER);
}

export function snapTicks(step: SnapStep, tempo: Tempo): number {
  switch (step) {
    case "bar":
      return ticksPerBar(tempo);
    case "quarter":
      return TICKS_PER_QUARTER;
    case "eighth":
      return TICKS_PER_QUARTER / 2;
    case "sixteenth":
      return TICKS_PER_STEP;
  }
}

export function patternLength(pattern: Pattern, tempo: Tempo): number {
  return pattern.bars * ticksPerBar(tempo);
}

/** Place inside the pattern that sounds at a tick of the song, if any. */
export function tickInPattern(clips: PatternClip[], pattern: Pattern, tempo: Tempo, tick: number) {
  const clip = clips.find(
    (clip) =>
      clip.pattern === pattern.id && tick >= clip.start && tick < clip.start + clip.length,
  );
  return clip ? (tick - clip.start + clip.offset) % patternLength(pattern, tempo) : null;
}

/** `12.3`: bar 12, beat 3. Both are counted from 1. */
export function formatBar(tick: number, tempo: Tempo): string {
  const bar = Math.floor(tick / ticksPerBar(tempo));
  const beat = Math.floor((tick % ticksPerBar(tempo)) / ticksPerBeat(tempo));
  return `${bar + 1}.${beat + 1}`;
}

export function formatBpm(centiBpm: number): string {
  return (centiBpm / 100).toFixed(2).replace(/\.?0+$/, "");
}

/** Average of the last taps. A long pause starts a new count. */
export class TapTempo {
  private static readonly PAUSE_MS = 2200;
  private static readonly TAPS = 8;
  private taps: number[] = [];

  /** Returns the tempo, in hundredths of BPM, from the second tap on. */
  tap(timeMs: number): number | null {
    const last = this.taps.at(-1);
    if (last !== undefined && timeMs - last > TapTempo.PAUSE_MS) this.taps = [];
    this.taps = [...this.taps, timeMs].slice(-TapTempo.TAPS);
    if (this.taps.length < 2) return null;
    const average = (timeMs - this.taps[0]) / (this.taps.length - 1);
    // Fingers are not precise enough for decimals.
    return average > 0 ? Math.round(60_000 / average) * 100 : null;
  }
}
