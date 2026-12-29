// How quantities that are not time or notes are written and placed on a slider.

/**
 * We hear times and frequencies by proportions: from 1 to 2 there is as much
 * distance as from 10 to 20. Turns a value into its place on a slider, from 0
 * to 1, and back.
 */
export function proportional(min: number, max: number) {
  const span = Math.log(max / min);
  return {
    place: (value: number) => Math.log(Math.min(max, Math.max(min, value)) / min) / span,
    value: (place: number) => min * Math.exp(place * span),
  };
}

export function formatTime(seconds: number): string {
  return seconds < 1
    ? `${Math.round(seconds * 1000)} ms`
    : `${seconds.toFixed(1).replace(".", ",")} s`;
}

export function formatFrequency(hertz: number): string {
  return hertz < 1000
    ? `${Math.round(hertz)} Hz`
    : `${(hertz / 1000).toFixed(1).replace(".", ",")} kHz`;
}

export const formatPercent = (value: number) => `${Math.round(value * 100)} %`;

export function formatDb(db: number): string {
  const sign = db > 0 ? "+" : db < 0 ? "−" : "";
  return `${sign}${Math.abs(db).toFixed(1).replace(".", ",")} dB`;
}

export function formatPan(pan: number): string {
  if (pan === 0) return "Centro";
  return `${Math.round(Math.abs(pan) * 100)} ${pan < 0 ? "izq." : "der."}`;
}

export const MIN_VOLUME_DB = -60;
export const MAX_VOLUME_DB = 6;

/** The lowest volume is complete silence. */
export const formatVolume = (db: number) => (db <= MIN_VOLUME_DB ? "Silencio" : formatDb(db));

/** Height of a volume on a fader or a meter, from 0 to 1. The part near 0 dB,
 *  where songs are mixed, gets most of the space. */
export function volumeHeight(db: number): number {
  const linear = (db - MIN_VOLUME_DB) / (MAX_VOLUME_DB - MIN_VOLUME_DB);
  return Math.min(1, Math.max(0, linear)) ** 2;
}

export function volumeAt(height: number): number {
  const linear = Math.sqrt(Math.min(1, Math.max(0, height)));
  return MIN_VOLUME_DB + linear * (MAX_VOLUME_DB - MIN_VOLUME_DB);
}
