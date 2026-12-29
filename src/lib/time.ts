// Samples are the truth; seconds only exist here, to be read by people.

export interface GridStep {
  /** Seconds between labeled lines. */
  seconds: number;
  /** Parts each labeled space is divided into. */
  parts: number;
}

const GRID_STEPS: GridStep[] = [
  { seconds: 0.1, parts: 5 },
  { seconds: 0.5, parts: 5 },
  { seconds: 1, parts: 5 },
  { seconds: 5, parts: 5 },
  { seconds: 10, parts: 5 },
  { seconds: 30, parts: 3 },
  { seconds: 60, parts: 6 },
  { seconds: 300, parts: 5 },
];

const MIN_LABEL_SPACING = 76;

export function gridStepFor(pixelsPerSecond: number): GridStep {
  return (
    GRID_STEPS.find((step) => step.seconds * pixelsPerSecond >= MIN_LABEL_SPACING) ??
    GRID_STEPS[GRID_STEPS.length - 1]
  );
}

/** `02:07.350` */
export function formatClock(samples: number, sampleRate: number): string {
  const totalMs = Math.floor((samples * 1000) / sampleRate);
  const minutes = Math.floor(totalMs / 60_000);
  const seconds = Math.floor(totalMs / 1000) % 60;
  return `${pad(minutes, 2)}:${pad(seconds, 2)}.${pad(totalMs % 1000, 3)}`;
}

/** `2:07` or, when the grid is finer than a second, `2:07.5` */
export function formatRuler(seconds: number, step: GridStep): string {
  const tenths = Math.round(seconds * 10);
  const whole = Math.floor(tenths / 10);
  const label = `${Math.floor(whole / 60)}:${pad(whole % 60, 2)}`;
  return step.seconds < 1 ? `${label}.${tenths % 10}` : label;
}

/** `13,60 s` */
export function formatLength(samples: number, sampleRate: number): string {
  return `${(samples / sampleRate).toFixed(2).replace(".", ",")} s`;
}

export function formatDb(db: number): string {
  const sign = db > 0 ? "+" : db < 0 ? "−" : "";
  return `${sign}${Math.abs(db).toFixed(1).replace(".", ",")} dB`;
}

export function formatPan(pan: number): string {
  if (pan === 0) return "Centro";
  return `${Math.round(Math.abs(pan) * 100)} ${pan < 0 ? "izq." : "der."}`;
}

function pad(value: number, width: number): string {
  return String(value).padStart(width, "0");
}

/** Length of the smallest division of the grid, in samples. */
export function gridSamples(step: GridStep, sampleRate: number): number {
  return (step.seconds / step.parts) * sampleRate;
}
