// The vertical lines of the timeline, in bars or in seconds.
import { samplesPerTick, snapTicks, ticksPerBar, ticksPerBeat } from "./music";
import type { Project, Settings } from "./types";

export interface Mark {
  /** Pixels from the beginning of the timeline. */
  x: number;
  /** Only the main lines have one. */
  label: string | null;
}

export interface Grid {
  /** Lines between two positions, in pixels. */
  marks: (from: number, to: number) => Mark[];
  /** What audio clips and the playhead stick to, in samples. */
  snapSamples: number;
  /** What patterns and the loop stick to, in ticks. */
  snapTicks: number;
}

const MIN_LABEL_SPACING = 76;
const MIN_LINE_SPACING = 18;

export function createGrid(project: Project, settings: Settings, pixelsPerSecond: number): Grid {
  const { tempo, sampleRate } = project;
  const ticks = snapTicks(settings.snapTo, tempo);

  if (settings.timelineUnit === "seconds") {
    const step = secondsStepFor(pixelsPerSecond);
    const spacing = step.seconds * pixelsPerSecond;
    return {
      marks: (from, to) =>
        between(from, to, spacing).map((index) => ({
          x: index * spacing,
          label: formatSeconds(index * step.seconds, step),
        })),
      snapSamples: (step.seconds / step.parts) * sampleRate,
      snapTicks: ticks,
    };
  }

  const perTick = samplesPerTick(tempo, sampleRate);
  const pixelsPerTick = (perTick / sampleRate) * pixelsPerSecond;
  const barWidth = ticksPerBar(tempo) * pixelsPerTick;
  const beatWidth = ticksPerBeat(tempo) * pixelsPerTick;
  // Far away, only one of every 2, 4, 8… bars has room for its number.
  let bars = 1;
  while (bars * barWidth < MIN_LABEL_SPACING / 1.6) bars *= 2;
  const showBeats = bars === 1 && beatWidth >= MIN_LINE_SPACING;
  const labelBeats = beatWidth >= MIN_LABEL_SPACING / 1.6;

  return {
    marks: (from, to) => {
      if (!showBeats) {
        const spacing = bars * barWidth;
        return between(from, to, spacing).map((index) => ({
          x: index * spacing,
          label: String(index * bars + 1),
        }));
      }
      return between(from, to, beatWidth).map((index) => {
        const [bar, beat] = [Math.floor(index / tempo.beats) + 1, index % tempo.beats];
        const label = beat === 0 ? String(bar) : labelBeats ? `${bar}.${beat + 1}` : null;
        return { x: index * beatWidth, label };
      });
    },
    snapSamples: ticks * perTick,
    snapTicks: ticks,
  };
}

function between(from: number, to: number, spacing: number): number[] {
  const first = Math.max(0, Math.floor(from / spacing));
  const count = Math.max(0, Math.ceil(to / spacing) - first);
  return Array.from({ length: count }, (_, index) => first + index);
}

interface SecondsStep {
  /** Seconds between labeled lines. */
  seconds: number;
  /** Parts each labeled space is divided into. */
  parts: number;
}

const SECONDS_STEPS: SecondsStep[] = [
  { seconds: 0.1, parts: 5 },
  { seconds: 0.5, parts: 5 },
  { seconds: 1, parts: 5 },
  { seconds: 5, parts: 5 },
  { seconds: 10, parts: 5 },
  { seconds: 30, parts: 3 },
  { seconds: 60, parts: 6 },
  { seconds: 300, parts: 5 },
];

function secondsStepFor(pixelsPerSecond: number): SecondsStep {
  return (
    SECONDS_STEPS.find((step) => step.seconds * pixelsPerSecond >= MIN_LABEL_SPACING) ??
    SECONDS_STEPS[SECONDS_STEPS.length - 1]
  );
}

/** `2:07` or, when the grid is finer than a second, `2:07.5` */
function formatSeconds(seconds: number, step: SecondsStep): string {
  const tenths = Math.round(seconds * 10);
  const whole = Math.floor(tenths / 10);
  const label = `${Math.floor(whole / 60)}:${pad(whole % 60, 2)}`;
  return step.seconds < 1 ? `${label}.${tenths % 10}` : label;
}

function pad(value: number, width: number): string {
  return String(value).padStart(width, "0");
}
