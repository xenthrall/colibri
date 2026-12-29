// Pure functions that calculate how a clip looks while it is being dragged.
// Rust applies the same limits when the pointer is released.
import type { Clip, Edit, Fade, PatternClip, Project } from "./types";

export type DragMode = "move" | "trimStart" | "trimEnd" | "fadeIn" | "fadeOut";

/** Mirrors `MIN_CLIP_LENGTH` in `colibri-audio/src/edit.rs`. */
const MIN_CLIP_LENGTH = 64;

/** Attraction of the magnet, in pixels. */
const SNAP_DISTANCE = 8;

export interface Magnet {
  /** Clip edges and playhead. */
  targets: number[];
  gridSamples: number;
  tolerance: number;
}

export function createMagnet(
  project: Project,
  clipId: number,
  cursor: number,
  gridSamples: number,
  pixelsPerSample: number,
): Magnet {
  const edges = project.tracks
    .flatMap((track) => (track.content.type === "audio" ? track.content.clips : []))
    .filter((clip) => clip.id !== clipId)
    .flatMap((clip) => [clip.timelineStart, clip.timelineStart + clip.length]);
  return { targets: [...edges, cursor], gridSamples, tolerance: SNAP_DISTANCE / pixelsPerSample };
}

/** How much to correct a position so it lands on the closest target. */
function correction(position: number, magnet: Magnet): number {
  const grid = Math.round(position / magnet.gridSamples) * magnet.gridSamples;
  let best = Infinity;
  for (const target of [grid, ...magnet.targets]) {
    const distance = target - position;
    if (Math.abs(distance) < Math.abs(best)) best = distance;
  }
  return Math.abs(best) <= magnet.tolerance ? best : 0;
}

export function dragClip(
  clip: Clip,
  mode: DragMode,
  delta: number,
  sourceLength: number,
  magnet: Magnet | null,
): Clip {
  const end = clip.timelineStart + clip.length;
  const snap = (position: number) =>
    Math.round(position + (magnet ? correction(position, magnet) : 0));

  switch (mode) {
    case "move": {
      const start = clip.timelineStart + delta;
      // Either edge can stick, whichever is closer to something.
      const atStart = magnet ? correction(start, magnet) : 0;
      const atEnd = magnet ? correction(start + clip.length, magnet) : 0;
      const useEnd = atEnd !== 0 && (atStart === 0 || Math.abs(atEnd) < Math.abs(atStart));
      const timelineStart = Math.max(0, Math.round(start + (useEnd ? atEnd : atStart)));
      return { ...clip, timelineStart };
    }
    case "trimStart": {
      const earliest = clip.timelineStart - Math.min(clip.sourceStart, clip.timelineStart);
      const latest = end - MIN_CLIP_LENGTH;
      const start = Math.max(earliest, Math.min(latest, snap(clip.timelineStart + delta)));
      const length = end - start;
      return {
        ...clip,
        ...refitFades(clip, length),
        timelineStart: start,
        sourceStart: clip.sourceStart + start - clip.timelineStart,
        length,
      };
    }
    case "trimEnd": {
      const longest = sourceLength - clip.sourceStart;
      const wanted = snap(end + delta) - clip.timelineStart;
      const length = Math.min(longest, Math.max(MIN_CLIP_LENGTH, wanted));
      return { ...clip, ...refitFades(clip, length), length };
    }
    case "fadeIn":
      return { ...clip, fadeIn: newFade(visibleLength(clip.fadeIn) + delta, clip.length) };
    case "fadeOut":
      return { ...clip, fadeOut: newFade(visibleLength(clip.fadeOut) - delta, clip.length) };
  }
}

/** The edit that makes permanent what was dragged. */
export function editFor(mode: DragMode, dragged: Clip, track: number): Edit {
  const clip = dragged.id;
  switch (mode) {
    case "move":
      return { type: "moveClip", clip, track, timelineStart: dragged.timelineStart };
    case "trimStart":
      return { type: "trimStart", clip, to: dragged.timelineStart };
    case "trimEnd":
      return { type: "trimEnd", clip, to: dragged.timelineStart + dragged.length };
    case "fadeIn":
      return { type: "setFadeIn", clip, length: dragged.fadeIn.length };
    case "fadeOut":
      return { type: "setFadeOut", clip, length: dragged.fadeOut.length };
  }
}

/** Mirrors `MIN_LENGTH` in `colibri-audio/src/model/edit/patterns.rs`. */
const MIN_PATTERN_CLIP = 240;

/** The same for pattern clips, in ticks. `grid` 0 means no magnet. */
export function dragPatternClip(
  clip: PatternClip,
  mode: DragMode,
  delta: number,
  cycle: number,
  grid: number,
): PatternClip {
  const end = clip.start + clip.length;
  const snap = (tick: number) =>
    Math.max(0, grid ? Math.round(tick / grid) * grid : Math.round(tick));

  if (mode === "trimEnd") {
    return { ...clip, length: Math.max(MIN_PATTERN_CLIP, snap(end + delta) - clip.start) };
  }
  if (mode === "trimStart") {
    const start = Math.min(end - MIN_PATTERN_CLIP, snap(clip.start + delta));
    const offset = (((clip.offset + start - clip.start) % cycle) + cycle) % cycle;
    return { ...clip, start, offset, length: end - start };
  }
  return { ...clip, start: snap(clip.start + delta) };
}

export function patternEditFor(mode: DragMode, dragged: PatternClip, track: number): Edit {
  const clip = dragged.id;
  switch (mode) {
    case "trimStart":
      return { type: "trimPatternStart", clip, to: dragged.start };
    case "trimEnd":
      return { type: "trimPatternEnd", clip, to: dragged.start + dragged.length };
    default:
      return { type: "movePatternClip", clip, track, start: dragged.start };
  }
}

export function visibleLength(fade: Fade): number {
  return Math.max(0, fade.length - fade.skipped);
}

function newFade(length: number, max: number): Fade {
  return { length: Math.round(Math.max(0, Math.min(max, length))), skipped: 0 };
}

function refitFades(clip: Clip, length: number) {
  return {
    fadeIn: newFade(visibleLength(clip.fadeIn), length),
    fadeOut: newFade(visibleLength(clip.fadeOut), length),
  };
}
