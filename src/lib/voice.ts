// Names and limits of the changed voice. The limits mirror `model/voice.rs`.
import type { VoicePreset } from "./types";

export const VOICE_PRESETS: Record<VoicePreset, string> = {
  feminine: "Femenina",
  highFeminine: "Femenina aguda",
  deep: "Grave",
  child: "Niño",
};

export const MAX_PITCH = 12;
export const MIN_TIMBRE = 0.7;
export const MAX_TIMBRE = 1.4;

export function formatPitch(semitones: number): string {
  if (semitones === 0) return "Igual";
  const sign = semitones > 0 ? "+" : "−";
  const amount = Math.abs(semitones).toString().replace(".", ",");
  return `${sign}${amount} ${amount === "1" ? "semitono" : "semitonos"}`;
}

export function formatTimbre(timbre: number): string {
  const percent = Math.round((timbre - 1) * 100);
  if (percent === 0) return "Igual";
  return `${percent > 0 ? "+" : "−"}${Math.abs(percent)} %`;
}
