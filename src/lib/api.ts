// The only file that talks to Rust.
import { invoke } from "@tauri-apps/api/core";
import type { Project } from "./types";

export function loadDemoProject(): Promise<Project> {
  return invoke("demo_project");
}

/** Pairs of `min, max` with 16 bits each. */
export async function loadPeaks(source: string, samplesPerPeak: number): Promise<Int16Array> {
  const bytes = await invoke<ArrayBuffer>("source_peaks", { source, samplesPerPeak });
  return new Int16Array(bytes);
}
