// Mirrors the Rust types in `src-tauri/crates/colibri-audio/src/`.
// Every position and length is a whole number of samples.

export const TRACK_COLORS = {
  gold: "Dorado",
  sky: "Azul",
  tangerine: "Naranja",
  leaf: "Verde",
  teal: "Turquesa",
  lime: "Lima",
} as const;

export type TrackColor = keyof typeof TRACK_COLORS;

/** A ramp between silence and full volume. `skipped` is the part left out
 *  when a clip was divided in the middle of it. */
export interface Fade {
  length: number;
  skipped: number;
}

export interface Clip {
  id: number;
  source: string;
  timelineStart: number;
  sourceStart: number;
  length: number;
  fadeIn: Fade;
  fadeOut: Fade;
}

export interface Track {
  id: number;
  name: string;
  color: TrackColor;
  volumeDb: number;
  pan: number;
  muted: boolean;
  soloed: boolean;
  clips: Clip[];
}

export interface Project {
  name: string;
  sampleRate: number;
  tracks: Track[];
}

export interface Settings {
  inputDevice: string | null;
  latencyMs: number;
  countIn: boolean;
  monitoring: boolean;
  snap: boolean;
  recent: string[];
}

export interface StudioState {
  project: Project | null;
  folder: string | null;
  dirty: boolean;
  canUndo: boolean;
  canRedo: boolean;
  armedTrack: number | null;
  /** Length of each audio file, by name. */
  sourceLengths: Record<string, number>;
  settings: Settings;
  notices: string[];
  revision: number;
}

export type Transport = "stopped" | "playing" | "countIn" | "recording";

export interface LiveTake {
  track: number;
  timelineStart: number;
  sourceStart: number;
  length: number;
  samplesPerPeak: number;
}

export interface Status {
  transport: Transport;
  position: number;
  countdown: number | null;
  level: number;
  clipped: boolean;
  take: LiveTake | null;
  revision: number;
}

export interface InputDevice {
  id: string;
  name: string;
}

export type Edit =
  | { type: "renameProject"; name: string }
  | { type: "addTrack" }
  | { type: "deleteTrack"; track: number }
  | { type: "renameTrack"; track: number; name: string }
  | { type: "moveTrack"; track: number; index: number }
  | { type: "setColor"; track: number; color: TrackColor }
  | { type: "setVolume"; track: number; db: number }
  | { type: "setPan"; track: number; pan: number }
  | { type: "setMuted"; track: number; muted: boolean }
  | { type: "setSoloed"; track: number; soloed: boolean }
  | { type: "moveClip"; clip: number; track: number; timelineStart: number }
  | { type: "trimStart"; clip: number; to: number }
  | { type: "trimEnd"; clip: number; to: number }
  | { type: "splitClip"; clip: number; at: number }
  | { type: "duplicateClip"; clip: number }
  | { type: "deleteClip"; clip: number }
  | { type: "setFadeIn"; clip: number; length: number }
  | { type: "setFadeOut"; clip: number; length: number };
