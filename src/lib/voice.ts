// Limits of the changed voice. The limits mirror `model/voice.rs`.
import { t } from "./i18n/index.svelte";

export const MAX_PITCH = 12;
export const MIN_TIMBRE = 0.7;
export const MAX_TIMBRE = 1.4;

export function formatPitch(semitones: number): string {
  if (semitones === 0) return t.common.same;
  const sign = semitones > 0 ? "+" : "−";
  const amount = Math.abs(semitones).toString().replace(".", t.decimal);
  return t.common.semitones(`${sign}${amount}`);
}

export function formatTimbre(timbre: number): string {
  const percent = Math.round((timbre - 1) * 100);
  if (percent === 0) return t.common.same;
  return `${percent > 0 ? "+" : "−"}${t.percent(Math.abs(percent))}`;
}
