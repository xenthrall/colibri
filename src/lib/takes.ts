// Which take is heard in each part. Everything in samples of the timeline.
import type { Clip, KeptTake, Track } from "./types";

export interface Part {
  from: number;
  to: number;
}

export const takesOf = ({ content }: Track): KeptTake[] =>
  content.type === "audio" ? content.takes : [];

const endOf = (clip: { timelineStart: number; length: number }) =>
  clip.timelineStart + clip.length;

/** The clips that are a piece of this take, in its original place. */
export function heardParts(take: KeptTake, clips: Clip[]): Clip[] {
  const shift = take.timelineStart - take.sourceStart;
  return clips.filter(
    (clip) => clip.source === take.source && clip.timelineStart - clip.sourceStart === shift,
  );
}

/** From where to where a take would replace what is heard in a place: until
 *  something else begins or ends. */
export function partAt(at: number, take: KeptTake, clips: Clip[]): Part {
  const starts = clips.map((clip) => clip.timelineStart);
  // Where two clips cross, the edge is the start of the second one.
  const ends = clips
    .map(endOf)
    .filter((end) => !clips.some((clip) => clip.timelineStart < end && endOf(clip) > end));
  const edges = [...starts, ...ends];
  return {
    from: Math.max(take.timelineStart, ...edges.filter((edge) => edge <= at)),
    to: Math.min(endOf(take), ...edges.filter((edge) => edge > at)),
  };
}
