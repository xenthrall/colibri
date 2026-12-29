// Samples are the truth; seconds only exist here, to be read by people.
import { formatDecimal } from "./units";

/** `02:07.350` */
export function formatClock(samples: number, sampleRate: number): string {
  const totalMs = Math.floor((samples * 1000) / sampleRate);
  const minutes = Math.floor(totalMs / 60_000);
  const seconds = Math.floor(totalMs / 1000) % 60;
  return `${pad(minutes, 2)}:${pad(seconds, 2)}.${pad(totalMs % 1000, 3)}`;
}

/** `13,60 s` */
export function formatLength(samples: number, sampleRate: number): string {
  return `${formatDecimal(samples / sampleRate, 2)} s`;
}

function pad(value: number, width: number): string {
  return String(value).padStart(width, "0");
}
