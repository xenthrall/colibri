// The sections of the settings and the names of their options. The same lists
// are used by the shortcuts to them in the bars.
import type { SnapStep, Theme, TimelineUnit, TrackSize } from "./types";

export type SettingsSection = "general" | "audio" | "editing" | "about";

export const THEMES: Record<Theme, string> = {
  light: "Claro",
  dark: "Oscuro",
  system: "Como el sistema",
};

export const SNAP_STEPS: Record<SnapStep, string> = {
  bar: "Compás",
  quarter: "Negra",
  eighth: "Corchea",
  sixteenth: "Semicorchea",
};

export const TIMELINE_UNITS: Record<TimelineUnit, string> = {
  bars: "Compases",
  seconds: "Segundos",
};

export const TRACK_SIZES: Record<TrackSize, string> = {
  compact: "Compactas",
  normal: "Normales",
  large: "Grandes",
};

export const entriesOf = <Option extends string>(names: Record<Option, string>) =>
  Object.entries(names) as [Option, string][];
