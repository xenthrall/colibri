import { loadDemoProject } from "./api";
import type { Clip, Project, Track } from "./types";

export const MIN_ZOOM = 8;
export const MAX_ZOOM = 800;

/** Phase 1 only: screens that can be previewed with the sample data. */
export type Preview = "tracks" | "no-tracks" | "no-project" | "no-microphone" | "recording" | "error";

/** What the interface is showing. The project itself will live in Rust. */
class Studio {
  status = $state<"loading" | "ready" | "error">("loading");
  error = $state("");
  project = $state.raw<Project | null>(null);

  microphone = $state<string | null>(null);
  isRecording = $state(false);

  /** Position of the playhead, in samples. */
  cursor = $state(0);
  pixelsPerSecond = $state(26);
  showGrid = $state(true);
  selectedClipId = $state<number | null>(null);

  /** Short message shown in the status bar. */
  notice = $state("");
  preview = $state<Preview>("tracks");

  selection = $derived.by((): { track: Track; clip: Clip } | null => {
    for (const track of this.project?.tracks ?? []) {
      const clip = track.clips.find((clip) => clip.id === this.selectedClipId);
      if (clip) return { track, clip };
    }
    return null;
  });

  /** Length of the project, in samples. */
  length = $derived(
    Math.max(
      0,
      ...(this.project?.tracks ?? []).flatMap((track) =>
        track.clips.map((clip) => clip.timelineStart + clip.length),
      ),
    ),
  );

  async load() {
    this.status = "loading";
    try {
      this.project = await loadDemoProject();
      this.microphone = "Micrófono de ejemplo";
      this.status = "ready";
    } catch (error) {
      this.fail(error);
    }
  }

  fail(error: unknown) {
    this.error = error instanceof Error ? error.message : String(error);
    this.status = "error";
  }

  seek(samples: number) {
    this.cursor = Math.max(0, Math.round(samples));
  }

  zoomTo(pixelsPerSecond: number) {
    this.pixelsPerSecond = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, pixelsPerSecond));
  }

  /** For controls that are already designed but do not work yet. */
  announce(feature: string, phase: number) {
    this.notice = `${feature}: disponible en la fase ${phase}.`;
  }

  async showPreview(preview: Preview) {
    await this.load();
    if (this.status === "error") return;

    this.preview = preview;
    this.selectedClipId = null;
    this.isRecording = preview === "recording";
    if (preview === "no-tracks" && this.project) this.project = { ...this.project, tracks: [] };
    if (preview === "no-project") this.project = null;
    if (preview === "no-microphone") this.microphone = null;
    if (preview === "error") this.fail("Este es un error de ejemplo. No ha pasado nada malo.");
  }
}

export const studio = new Studio();
