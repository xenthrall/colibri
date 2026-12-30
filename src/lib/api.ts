// The only file that talks to Rust.
import { Channel, invoke } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { t } from "./i18n/index.svelte";
import type { PanelName } from "./panels";
import type {
  Base,
  Care,
  Change,
  Demo,
  Edit,
  Equalizer,
  Exported,
  ExportFormat,
  ExportPart,
  Heard,
  InputDevice,
  KeyEvent,
  Note,
  Presets,
  Progress,
  Provider,
  ProviderState,
  Settings,
  Singing,
  Status,
  StudioState,
} from "./types";

type Changed = Promise<StudioState>;
/** `null` when the user closed the dialog without choosing. */
type Chosen<T> = Promise<T | null>;

export const getState = (): Changed => invoke("state");
export const getStatus = (): Promise<Status> => invoke("status");

export const newProject = (): Chosen<StudioState> =>
  invoke("new_project", {
    title: t.dialogs.newProject,
    name: t.names.project,
    track: t.names.track(1),
  });
export const openProject = (folder: string | null): Chosen<StudioState> =>
  invoke("open_project", { folder, title: t.dialogs.openProject });
export const demos = (): Promise<Demo[]> => invoke("demos");
export const openDemo = (name: string): Changed => invoke("open_demo", { name });
export const save = (): Changed => invoke("save");
export const importAudio = (
  paths: string[] | null,
  track: number | null,
  at: number,
): Chosen<StudioState> =>
  invoke("import_audio", { paths, track, at, title: t.dialogs.importAudio });
/** `name` is the one that the file, or the folder of the tracks, will have. */
export const exportAudio = (
  part: ExportPart,
  format: ExportFormat,
  name: string,
): Chosen<Exported> =>
  invoke("export", { part, format, name, title: t.dialogs.exportAudio[part.type] });

export const edit = (edit: Edit): Changed => invoke("edit", { edit });
export const undo = (): Changed => invoke("undo");
export const redo = (): Changed => invoke("redo");

export const play = (): Changed => invoke("play");
export const playPattern = (track: number, pattern: number): Changed =>
  invoke("play_pattern", { track, pattern });
/** The source of a clip from one of its samples, with the clicks of a tempo. */
export const playWithClicks = (
  clip: number,
  centiBpm: number,
  firstBar: number,
  from: number,
): Changed => invoke("play_with_clicks", { clip, centiBpm, firstBar, from });
/** A clip alone from a place of the song or, instead, notes heard in it. */
export const playHeard = (clip: number, notes: Note[] | null, from: number): Changed =>
  invoke("play_heard", { clip, notes, from });
/** What happened on the keyboard since the last call, in order. */
export const playKeys = (track: number, events: KeyEvent[]): Promise<void> =>
  invoke("play_keys", { track, events });
/** `grid` corrects the rhythm, in ticks. */
export const recordKeys = (track: number, pattern: number, grid: number | null): Changed =>
  invoke("record_keys", { track, pattern, grid });
export const pause = (): Changed => invoke("pause");
export const stop = (): Changed => invoke("stop");
export const seek = (position: number): Promise<void> => invoke("seek", { position });
/** `track` is the name of the new one, if none is armed. */
export const record = (track: string): Changed =>
  invoke("record", { names: { track, file: t.names.recordingFile } });
export const arm = (track: number | null): Changed => invoke("arm", { track });

export const inputDevices = (): Promise<InputDevice[]> => invoke("input_devices");
/** Only what changes. */
export const changeSettings = (changes: Partial<Settings>): Changed =>
  invoke("change_settings", { changes });

export const assistantProviders = (): Promise<ProviderState[]> => invoke("assistant_providers");
/** The system keeps it, and it never comes back here. */
export const saveAssistantKey = (provider: Provider, key: string): Promise<void> =>
  invoke("save_assistant_key", { provider, key });
/** Also tells whether the key works. */
export const assistantModels = (provider: Provider): Promise<string[]> =>
  invoke("assistant_models", { provider });
/** `null` if it was cancelled. */
export const composeBase = (
  request: string,
  care: Care,
  onprogress: (progress: Progress) => void,
): Promise<Base | null> =>
  invoke("compose_base", { request, care, progress: new Channel<Progress>(onprogress) });
/** To one track, or to all the song. `null` if it was cancelled. */
export const changeSong = (
  request: string,
  care: Care,
  track: number | null,
  onprogress: (progress: Progress) => void,
): Promise<Change | null> =>
  invoke("change_song", { request, care, track, progress: new Channel<Progress>(onprogress) });
export const cancelBase = (): Promise<void> => invoke("cancel_base");
export const addBase = (): Changed => invoke("add_base");
export const removeBase = (): Changed => invoke("remove_base");
export const forgetBase = (): Promise<StudioState> => invoke("forget_base");

/** Pairs of `min, max` with 16 bits each. */
export async function sourcePeaks(source: string, samplesPerPeak: number): Promise<Int16Array> {
  return new Int16Array(await invoke<ArrayBuffer>("source_peaks", { source, samplesPerPeak }));
}

/** The peaks recorded since the last call. */
export async function livePeaks(): Promise<Int16Array> {
  return new Int16Array(await invoke<ArrayBuffer>("live_peaks"));
}

/** The notes that were sung in a recording. */
export const singing = (source: string): Promise<Singing> => invoke("singing", { source });
/** The tempo, the first bar and the key of a recording, if it has a rhythm. */
export const hear = (source: string): Promise<Heard | null> => invoke("hear", { source });
/** The notes of a clip, in ticks of the song. `amount`, from 0 to 1, is how
 *  many, and `grid` corrects their rhythm, in ticks. */
export const heardNotes = (clip: number, amount: number, grid: number | null): Promise<Note[]> =>
  invoke("heard_notes", { clip, amount, grid });
export const presets = (): Promise<Presets> => invoke("presets");

/** Decibels at `points` frequencies, from 20 Hz to 20 kHz, equally spaced for
 *  the ear. */
export const equalizerCurve = (equalizer: Equalizer, points: number): Promise<number[]> =>
  invoke("equalizer_curve", { equalizer, points });

export const appVersion = (): Promise<string> => getVersion();

/** There, the buttons of the window are drawn by the system. */
export const isMac = navigator.userAgent.includes("Macintosh");
export const minimizeWindow = (): Promise<void> => getCurrentWindow().minimize();
export const toggleMaximizeWindow = (): Promise<void> => getCurrentWindow().toggleMaximize();
export const closeWindow = (): Promise<void> => getCurrentWindow().close();

/** Calls `onchange` now and each time that the window changes its size. */
export function onMaximized(onchange: (maximized: boolean) => void): Promise<() => void> {
  const window = getCurrentWindow();
  const tell = () => void window.isMaximized().then(onchange);
  tell();
  return window.onResized(tell);
}

export const closePanelWindow = (panel: PanelName): Promise<void> =>
  invoke("close_panel", { panel });

/** Calls `onready` when the empty page of a panel can be filled. */
export const onPanelReady = (onready: (panel: PanelName) => void): Promise<() => void> =>
  listen<PanelName>("panel-ready", ({ payload }) => onready(payload));

/** Calls `onclose` when the user closes the window of a panel. It stays open
 *  until `closePanelWindow`. */
export const onPanelClosing = (onclose: (panel: PanelName) => void): Promise<() => void> =>
  listen<PanelName>("panel-closing", ({ payload }) => onclose(payload));

/** Calls `ondrop` when files are dropped on the window, in CSS pixels. */
export function onFilesDropped(
  onhover: (hovering: boolean) => void,
  ondrop: (paths: string[], x: number, y: number) => void,
): Promise<() => void> {
  return getCurrentWebview().onDragDropEvent(({ payload }) => {
    onhover(payload.type === "enter" || payload.type === "over");
    if (payload.type === "drop") {
      const { x, y } = payload.position.toLogical(window.devicePixelRatio);
      ondrop(payload.paths, x, y);
    }
  });
}
