// Mirrors `src-tauri/crates/colibri-audio/src/project.rs`.
// Every position and length is a whole number of samples.

export type TrackColor = "gold" | "sky" | "leaf" | "teal" | "tangerine" | "lime";

export interface Clip {
  id: number;
  source: string;
  timelineStart: number;
  sourceStart: number;
  length: number;
  fadeIn: number;
  fadeOut: number;
}

export interface Track {
  id: number;
  name: string;
  color: TrackColor;
  volumeDb: number;
  pan: number;
  muted: boolean;
  soloed: boolean;
  armed: boolean;
  clips: Clip[];
}

export interface Project {
  name: string;
  sampleRate: number;
  tracks: Track[];
}
