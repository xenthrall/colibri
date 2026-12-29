// How quantities that are not time or notes are written and placed on a slider.
import { t } from "./i18n/index.svelte";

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

/** `0,5` or `0.5`, as each language writes it. */
export const formatDecimal = (value: number, digits: number) =>
  value.toFixed(digits).replace(".", t.decimal);

export function formatTime(seconds: number): string {
  return seconds < 1
    ? `${Math.round(seconds * 1000)} ms`
    : `${formatDecimal(seconds, 1)} s`;
}

export function formatFrequency(hertz: number): string {
  return hertz < 1000
    ? `${Math.round(hertz)} Hz`
    : `${formatDecimal(hertz / 1000, 1)} kHz`;
}

export const formatPercent = (value: number) => t.percent(Math.round(value * 100));

export function formatDb(db: number): string {
  const sign = db > 0 ? "+" : db < 0 ? "−" : "";
  return `${sign}${formatDecimal(Math.abs(db), 1)} dB`;
}

export function formatPan(pan: number): string {
  if (pan === 0) return t.common.center;
  const amount = Math.round(Math.abs(pan) * 100);
  return pan < 0 ? t.common.left(amount) : t.common.right(amount);
}

export const MIN_VOLUME_DB = -60;
export const MAX_VOLUME_DB = 6;

/** The lowest volume is complete silence. */
export const formatVolume = (db: number) => (db <= MIN_VOLUME_DB ? t.common.silence : formatDb(db));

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
