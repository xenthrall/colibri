import * as api from "./api";
import { language, t } from "./i18n/index.svelte";
import { patternLength, samplesPerTick, TapTempo, ticksPerBar, tickInPattern } from "./music";
import { forgetPeaks, LivePeaks } from "./peaks";
import { type PanelName, USUAL_PANELS } from "./panels";
import { errorText, noticeText } from "./problems";
import { forgetSinging } from "./singing";
import type {
  Clip,
  Demo,
  DrumPreset,
  Edit,
  ExamplePattern,
  Exported,
  ExportFormat,
  ExportPart,
  GuitarPreset,
  Instrument,
  Level,
  Levels,
  LiveTake,
  NewInstrument,
  Note,
  PanelPlace,
  PanelWindow,
  Pattern,
  PatternClip,
  PatternKind,
  PatternStatus,
  PianoPreset,
  PlayedNotes,
  Presets,
  Project,
  Settings,
  StudioState,
  Track,
  Transport,
} from "./types";
import { takesOf } from "./takes";

export const MIN_ZOOM = 4;
export const MAX_ZOOM = 1200;

const CLIP_WARNING_MS = 2000;
const NOTICE_MS = 7000;
const IDLE_POLL_MS = 500;
const HIDDEN_POLL_MS = 100;
/** Beyond this, the limiter can be noticed. */
const TOO_MUCH_DB = 4;

export interface Toast {
  id: number;
  text: string;
  kind: "info" | "error";
}

export type SettingsSection = "general" | "audio" | "editing" | "assistant" | "about";

type Selection =
  | { type: "audio"; track: Track; clip: Clip }
  | { type: "pattern"; track: Track; clip: PatternClip; pattern: Pattern };

/** What the mixer shows in detail: a track, by its number, or a shared part. */
export type Channel = number | "echo" | "reverb" | "master";

interface Editor {
  track: Track;
  pattern: Pattern;
  instrument: Instrument;
  clips: PatternClip[];
}

const SILENCE: Level = { left: 0, right: 0, reduction: 0 };
const NO_LEVELS: Levels = { tracks: {}, echo: SILENCE, reverb: SILENCE, master: SILENCE };

/** Meters rise at once and fall smoothly, so short sounds can be seen. */
function fall(before: Level = SILENCE, now: Level = SILENCE): Level {
  const next = (old: number, value: number) => (value > old * 0.9 ? value : old * 0.9);
  return {
    left: next(before.left, now.left),
    right: next(before.right, now.right),
    reduction: next(before.reduction, now.reduction),
  };
}

function fallAll(before: Levels, now: Levels): Levels {
  const tracks = Object.keys({ ...before.tracks, ...now.tracks }).map(Number);
  return {
    tracks: Object.fromEntries(tracks.map((id) => [id, fall(before.tracks[id], now.tracks[id])])),
    echo: fall(before.echo, now.echo),
    reverb: fall(before.reverb, now.reverb),
    master: fall(before.master, now.master),
  };
}

function exportedText({ name, reduction }: Exported): string {
  return reduction > TOO_MUCH_DB
    ? t.messages.exportedTooLoud(name, Math.round(reduction))
    : t.messages.exported(name);
}

/** The number that Rust will give to the next track or pattern. */
const nextId = (list: { id: number }[] = []) => Math.max(0, ...list.map(({ id }) => id)) + 1;

/**
 * What the interface is showing. Rust owns the project: this class asks for
 * changes and keeps the last answer.
 */
class Studio {
  loading = $state(true);
  private state = $state.raw<StudioState | null>(null);

  project = $derived<Project | null>(this.state?.project ?? null);
  settings = $derived<Settings | null>(this.state?.settings ?? null);
  /** They never change, so they are asked for only once. */
  demos = $state.raw<Demo[]>([]);
  dirty = $derived(this.state?.dirty ?? false);
  canUndo = $derived(this.state?.canUndo ?? false);
  canRedo = $derived(this.state?.canRedo ?? false);
  baseAdded = $derived(this.state?.baseAdded ?? false);
  armedTrack = $derived(this.state?.armedTrack ?? null);
  folder = $derived(this.state?.folder ?? null);

  transport = $state<Transport>("stopped");
  countdown = $state<number | null>(null);
  level = $state(0);
  clipped = $state(false);
  levels = $state.raw<Levels>(NO_LEVELS);
  take = $state.raw<LiveTake | null>(null);
  livePeaks = $state.raw<Int16Array>(new Int16Array());

  /** Position of the playhead, in samples. */
  cursor = $state(0);
  pixelsPerSecond = $state(40);
  showGrid = $state(true);
  selectedClipId = $state<number | null>(null);
  /** The pattern that is being heard alone. */
  patternStatus = $state.raw<PatternStatus | null>(null);
  /** Sample that is heard of a recording alone. */
  sourcePosition = $state<number | null>(null);
  /** What is being recorded from the keyboard. */
  played = $state.raw<PlayedNotes | null>(null);
  /** What the pattern editor shows, or `null` if it is closed. */
  private openIds = $state.raw<{ track: number; pattern: number } | null>(null);

  /** The section that the settings show. `null` while they are closed. */
  settingsSection = $state<SettingsSection | null>(null);
  /** What is chosen when the export window opens. `null` while it is closed. */
  exporting = $state.raw<ExportPart | null>(null);
  exportFormat = $state<ExportFormat>("mp3Best");
  /** The clip whose tempo is being looked for. `null` while its window is closed. */
  fitting = $state<number | null>(null);
  /** The same with the clip whose notes are being looked for. */
  transcribing = $state<number | null>(null);

  private mixerOpen = $state(false);
  /** The panel that covers the tracks, if any. */
  fullPanel = $state<PanelName | null>(null);
  /** The last panel that was used. */
  lastPanel: PanelName = "editor";
  private wantedChannel = $state.raw<Channel | null>(null);

  /** The first track, until another one is chosen or if that one is gone. */
  channel = $derived.by((): Channel => {
    const wanted = this.wantedChannel;
    if (typeof wanted === "string") return wanted;
    const tracks = this.project?.tracks ?? [];
    return (tracks.find((track) => track.id === wanted) ?? tracks[0])?.id ?? "master";
  });

  /** What each starting point contains, to know which one is chosen. */
  presets = $state.raw<Presets | null>(null);

  toasts = $state<Toast[]>([]);
  /** Slow work in progress, such as importing. */
  busy = $state("");

  isSounding = $derived(this.transport !== "stopped");
  isRecording = $derived(this.transport === "recording" || this.transport === "countIn");

  selection = $derived.by((): Selection | null => {
    for (const track of this.project?.tracks ?? []) {
      const { content } = track;
      if (content.type === "audio") {
        const clip = content.clips.find((clip) => clip.id === this.selectedClipId);
        if (clip) return { type: "audio", track, clip };
      } else {
        const clip = content.clips.find((clip) => clip.id === this.selectedClipId);
        const pattern = this.project?.patterns.find((pattern) => pattern.id === clip?.pattern);
        if (clip && pattern) return { type: "pattern", track, clip, pattern };
      }
    }
    return null;
  });

  /** The editor of patterns closes by itself if its track disappears. */
  editor = $derived.by((): Editor | null => {
    const ids = this.openIds;
    const track = this.project?.tracks.find((track) => track.id === ids?.track);
    if (track?.content.type !== "instrument") return null;
    const { instrument, clips } = track.content;
    const patterns = this.patternsFor(instrument);
    const pattern = patterns.find((pattern) => pattern.id === ids?.pattern) ?? patterns[0];
    return pattern ? { track, pattern, instrument, clips } : null;
  });

  /** The panels that are in their own window. */
  detached = $derived<Record<PanelName, boolean>>({
    editor: this.settings?.editorWindow.detached ?? false,
    mixer: this.settings?.mixerWindow.detached ?? false,
  });
  private samePlace = $derived(
    !this.detached.editor &&
      !this.detached.mixer &&
      this.settings?.editorPlace === this.settings?.mixerPlace,
  );
  mixerShown = $derived(this.mixerOpen && (this.detached.mixer || this.fullPanel !== "editor"));
  /** In the same place, the mixer goes in front and the editor waits behind. */
  editorShown = $derived(
    this.editor !== null &&
      (this.detached.editor ||
        (this.fullPanel !== "mixer" &&
          (!this.mixerOpen || !this.samePlace || this.fullPanel === "editor"))),
  );

  samplesPerTick = $derived(
    this.project ? samplesPerTick(this.project.tempo, this.project.sampleRate) : 1,
  );

  /** Place that sounds inside the open pattern, alone or in the song. */
  patternTick = $derived.by((): number | null => {
    const { editor, project, patternStatus } = this;
    if (!editor || !project) return null;
    if (patternStatus) {
      const { track, pattern, tick } = patternStatus;
      return track === editor.track.id && pattern === editor.pattern.id ? tick : null;
    }
    if (!this.isSounding) return null;
    const tick = this.cursor / this.samplesPerTick;
    return tickInPattern(editor.clips, editor.pattern, project.tempo, tick);
  });

  /** Length of the project, in samples. */
  length = $derived.by(() => {
    const ends = (this.project?.tracks ?? []).flatMap(({ content }) =>
      content.type === "audio"
        ? [...content.clips, ...content.takes].map((clip) => clip.timelineStart + clip.length)
        : content.clips.map((clip) => (clip.start + clip.length) * this.samplesPerTick),
    );
    return Math.max(0, ...ends, this.take ? this.take.timelineStart + this.take.length : 0);
  });

  /** The tracks that show their takes. */
  openTakes = $state.raw<number[]>([]);

  private recorded = new LivePeaks();
  private clippedAt = -Infinity;
  /** While the user moves the playhead, Rust's answers about it are old. */
  private seeking = 0;
  private nextToast = 0;
  private wakePolling: () => void = () => {};

  // ----- Starting and following Rust

  async start() {
    await this.run(api.getState);
    this.demos = await api.demos().catch(() => []);
    this.presets = await api.presets().catch(() => null);
    this.loading = false;
    void this.poll();
  }

  private async poll() {
    for (;;) {
      try {
        await this.readStatus();
      } catch (error) {
        this.fail(error);
      }
      const active = this.isSounding || this.armedTrack !== null;
      await new Promise<void>((resolve) => {
        this.wakePolling = resolve;
        if (active) requestAnimationFrame(() => resolve());
        // While this window is hidden there are no frames, but a panel in its
        // own window can still be seen.
        setTimeout(resolve, active ? HIDDEN_POLL_MS : IDLE_POLL_MS);
      });
    }
  }

  private async readStatus() {
    const seeking = this.seeking;
    const status = await api.getStatus();
    // Asked before showing anything, so the wave and the playhead move together.
    const peaks = status.take ? await api.livePeaks() : null;

    this.transport = status.transport;
    this.countdown = status.countdown;
    this.patternStatus = status.pattern;
    this.sourcePosition = status.sourcePosition;
    this.played = status.played;
    // The meter falls smoothly, so short peaks can be seen.
    this.level = Math.max(status.level, this.level * 0.88);
    if (this.level < 0.0005) this.level = 0;
    if (status.clipped) this.clippedAt = performance.now();
    this.clipped = performance.now() - this.clippedAt < CLIP_WARNING_MS;
    this.levels = this.isSounding ? fallAll(this.levels, status.levels) : NO_LEVELS;
    if (seeking === 0 && this.seeking === 0) this.cursor = status.position;

    if (peaks) {
      if (!this.take) this.recorded = new LivePeaks();
      this.recorded.append(peaks);
      this.livePeaks = this.recorded.view();
    }
    this.take = status.take;
    if (this.state && status.revision !== this.state.revision) await this.run(api.getState);
  }

  private receive(state: StudioState) {
    language.follow(state.settings);
    state.notices.forEach((notice) => this.notify(noticeText(notice)));
    // Commands run at the same time, so an old answer can arrive late.
    if (this.state && state.answer < this.state.answer) return;
    if (state.folder !== this.folder) {
      forgetPeaks();
      forgetSinging();
      this.selectedClipId = null;
      this.openIds = null;
      this.lastIds = null;
      this.wantedChannel = null;
      this.openTakes = [];
      this.exporting = null;
      this.fitting = null;
      this.transcribing = null;
      this.cursor = 0;
    } else {
      this.showNewTakes(state);
    }
    this.state = state;
    this.wakePolling();
  }

  /** The first time that a part has several takes, they are shown. */
  private showNewTakes({ project }: StudioState) {
    for (const track of project?.tracks ?? []) {
      const before = this.project?.tracks.find(({ id }) => id === track.id);
      if (before && takesOf(before).length === 0 && takesOf(track).length > 0) {
        this.openTakes = [...this.openTakes, track.id];
      }
    }
  }

  toggleTakes = (track: number) => {
    const open = this.openTakes.includes(track);
    this.openTakes = open
      ? this.openTakes.filter((id) => id !== track)
      : [...this.openTakes, track];
  };

  /** Runs a command and shows its result. Returns whether it worked. */
  private async run(command: () => Promise<StudioState | null>): Promise<boolean> {
    try {
      const state = await command();
      if (state) this.receive(state);
      return true;
    } catch (error) {
      this.fail(error);
      // Rust may have changed something before failing.
      await api.getState().then(
        (state) => this.receive(state),
        () => {},
      );
      return false;
    }
  }

  private async runSlowly(label: string, command: () => Promise<StudioState | null>) {
    this.busy = label;
    await this.run(command);
    this.busy = "";
  }

  // ----- Messages

  notify(text: string, kind: Toast["kind"] = "info") {
    if (this.toasts.some((toast) => toast.text === text)) return;
    const id = this.nextToast++;
    this.toasts = [...this.toasts.slice(-3), { id, text, kind }];
    // Errors stay until they are read.
    if (kind === "info") setTimeout(() => this.dismiss(id), NOTICE_MS);
  }

  dismiss(id: number) {
    this.toasts = this.toasts.filter((toast) => toast.id !== id);
  }

  fail(error: unknown) {
    this.notify(errorText(error), "error");
  }

  // ----- Projects

  newProject = () => this.run(api.newProject);
  openProject = (folder: string | null = null) =>
    this.runSlowly(t.messages.openingProject, () => api.openProject(folder));
  openDemo = (name: string) =>
    this.runSlowly(t.messages.preparingDemo, () => api.openDemo(name));
  save = () => (this.project ? this.run(api.save) : Promise.resolve(false));

  importAudio = (paths: string[] | null = null, track: number | null = null, at = this.cursor) =>
    this.runSlowly(t.messages.importing, () => api.importAudio(paths, track, at));

  exportAudio = async (part: ExportPart, name: string) => {
    this.busy = t.messages.exporting;
    try {
      const exported = await api.exportAudio(part, this.exportFormat, name);
      if (exported) this.notify(exportedText(exported));
    } catch (error) {
      this.fail(error);
    }
    this.busy = "";
  };

  // ----- Editing

  edit = (edit: Edit) => this.run(() => api.edit(edit));
  undo = () => this.run(api.undo);
  redo = () => this.run(api.redo);

  /** A recording alone, to compare it with the clicks of a tempo. */
  playWithClicks = (clip: number, centiBpm: number, firstBar: number, from: number) =>
    this.run(() => api.playWithClicks(clip, centiBpm, firstBar, from));
  /** A clip alone or, instead, the notes that were heard in it. */
  playHeard = (clip: number, notes: Note[] | null, from: number) =>
    this.run(() => api.playHeard(clip, notes, from));
  stopSource = async () => {
    if (this.transport === "source") await this.run(api.stop);
  };

  /** What the assistant wrote. */
  addBase = () => this.run(api.addBase);
  removeBase = () => this.run(api.removeBase);
  forgetBase = () => this.run(api.forgetBase);

  private slide: { waiting: Edit | null; running: Promise<void> | null } = {
    waiting: null,
    running: null,
  };

  /** For sliders: sends only the newest value, one at a time and in order. */
  editContinuously(edit: Edit): Promise<void> {
    this.slide.waiting = edit;
    this.slide.running ??= (async () => {
      while (this.slide.waiting) {
        const next = this.slide.waiting;
        this.slide.waiting = null;
        await this.edit(next);
      }
      this.slide.running = null;
    })();
    return this.slide.running;
  }

  splitSelected = () => {
    if (!this.selection) return this.notify(t.messages.selectToSplit);
    return this.edit({ type: "splitClip", clip: this.selection.clip.id, at: this.cursor });
  };

  duplicateSelected = async () => {
    if (!this.selection) return;
    const before = new Set(this.selection.track.content.clips.map((clip) => clip.id));
    const trackId = this.selection.track.id;
    if (!(await this.edit({ type: "duplicateClip", clip: this.selection.clip.id }))) return;
    const track = this.project?.tracks.find((track) => track.id === trackId);
    const copy = track?.content.clips.find((clip) => !before.has(clip.id));
    if (copy) this.selectedClipId = copy.id;
  };

  deleteSelected = () => {
    if (this.selection) return this.edit({ type: "deleteClip", clip: this.selection.clip.id });
  };

  // ----- Tempo

  private taps = new TapTempo();

  tapTempo = (timeMs: number) => {
    const centiBpm = this.taps.tap(timeMs);
    if (centiBpm !== null) return this.edit({ type: "setBpm", centiBpm });
  };

  toggleLoop = () => {
    const loop = this.project?.loop;
    if (loop) return this.edit({ type: "setLoop", loop: { ...loop, enabled: !loop.enabled } });
  };

  // ----- Patterns and instruments

  patternsFor(instrument: Instrument): Pattern[] {
    const drums = instrument.type === "drums";
    return this.project?.patterns.filter(({ kind }) => (kind === "drums") === drums) ?? [];
  }

  /** Without a pattern, shows the one the track already uses. */
  openEditor(track: number, pattern?: number) {
    this.revealEditor();
    const content = this.project?.tracks.find(({ id }) => id === track)?.content;
    const used = content?.type === "instrument" ? content.clips[0]?.pattern : undefined;
    this.openIds = { track, pattern: pattern ?? used ?? this.openIds?.pattern ?? 0 };
  }

  /** What the editor showed before it was closed. */
  private lastIds: { track: number; pattern: number } | null = null;

  /** Hides the editor, or shows the selected pattern or the last one. */
  toggleEditor = () => {
    if (this.editorShown) return this.closeEditor();
    if (this.editor) return this.revealEditor();
    if (this.selection?.type === "pattern") {
      const { track, pattern } = this.selection;
      return this.openEditor(track.id, pattern.id);
    }
    const tracks = this.project?.tracks.filter(({ content }) => content.type === "instrument");
    const last = tracks?.find(({ id }) => id === this.lastIds?.track);
    const track = last ?? tracks?.[0];
    if (track) this.openEditor(track.id, last && this.lastIds?.pattern);
    else this.notify(t.messages.nothingToEdit);
  };

  closeEditor = () => {
    this.lastIds = this.openIds;
    this.openIds = null;
    if (this.fullPanel === "editor") this.fullPanel = null;
    if (this.patternStatus) return this.run(api.pause);
  };

  // ----- Panels

  panelTitle(panel: PanelName): string {
    if (panel === "mixer") return t.shell.mixer;
    return this.editor ? t.shell.instrumentOf(this.editor.track.name) : "";
  }

  isPanelShown = (panel: PanelName) => (panel === "editor" ? this.editorShown : this.mixerShown);

  private revealEditor() {
    if (this.fullPanel === "mixer" && !this.detached.editor) this.fullPanel = null;
    if (this.samePlace) this.mixerOpen = false;
    this.lastPanel = "editor";
  }

  private revealMixer() {
    if (this.fullPanel === "editor" && !this.detached.mixer) this.fullPanel = null;
    this.mixerOpen = true;
    this.lastPanel = "mixer";
  }

  toggleMixer = () => {
    if (!this.mixerShown) return this.revealMixer();
    this.mixerOpen = false;
    if (this.fullPanel === "mixer") this.fullPanel = null;
  };

  closePanel = (panel: PanelName) =>
    panel === "editor" ? this.closeEditor() : this.toggleMixer();

  /** Covers the tracks with a panel, or shows them again. */
  toggleFull = (panel: PanelName = this.lastPanel) => {
    if (this.fullPanel) return void (this.fullPanel = null);
    const other = panel === "editor" ? "mixer" : "editor";
    const isShown = {
      editor: this.editorShown && !this.detached.editor,
      mixer: this.mixerShown && !this.detached.mixer,
    };
    this.fullPanel = isShown[panel] ? panel : isShown[other] ? other : null;
  };

  /** Puts a panel next to the tracks. If the other one can be seen there,
   *  they change places. */
  movePanel = (panel: PanelName, place: PanelPlace) => {
    if (!this.settings) return;
    const { editorPlace, mixerPlace, editorWindow, mixerWindow } = this.settings;
    const free = place === "bottom" ? "right" : "bottom";
    this.fullPanel = null;
    if (panel === "editor") {
      const taken = this.mixerShown && !this.detached.mixer && mixerPlace === place;
      return this.changeSettings({
        editorPlace: place,
        mixerPlace: taken ? free : mixerPlace,
        editorWindow: { ...editorWindow, detached: false },
      });
    }
    const taken = this.editorShown && !this.detached.editor && editorPlace === place;
    return this.changeSettings({
      mixerPlace: place,
      editorPlace: taken ? free : editorPlace,
      mixerWindow: { ...mixerWindow, detached: false },
    });
  };

  /** Puts a panel in its own window, or back where it was. */
  detachPanel = (panel: PanelName) => {
    if (this.fullPanel === panel) this.fullPanel = null;
    return this.changePanelWindow(panel, { detached: true });
  };
  attachPanel = (panel: PanelName) =>
    this.settings ? this.movePanel(panel, this.settings[`${panel}Place`]) : undefined;

  changePanelWindow = (panel: PanelName, changes: Partial<PanelWindow>) => {
    if (!this.settings) return;
    const name = `${panel}Window` as const;
    return this.changeSettings({ [name]: { ...this.settings[name], ...changes } });
  };

  resetPanels = () => {
    if (!this.settings) return;
    const { editorWindow, mixerWindow } = this.settings;
    this.fullPanel = null;
    return this.changeSettings({
      ...USUAL_PANELS,
      editorWindow: { ...editorWindow, detached: false },
      mixerWindow: { ...mixerWindow, detached: false },
    });
  };

  /** Shows a channel of the mixer in detail. */
  openMixer(channel: Channel) {
    this.wantedChannel = channel;
    this.revealMixer();
  }

  // New things are born with a name in the language of the user.

  addTrack = () => this.edit({ type: "addTrack", name: this.nextTrackName });

  private get nextTrackName() {
    return t.names.track(nextId(this.project?.tracks));
  }

  private nextPatternName(kind: PatternKind) {
    return t.names.patterns[kind](nextId(this.project?.patterns));
  }

  addInstrument = async (instrument: NewInstrument) => {
    const before = new Set(this.project?.patterns.map((pattern) => pattern.id));
    const kind = instrument === "drums" || instrument === "chords" ? instrument : "melody";
    const edit: Edit = {
      type: "addInstrumentTrack",
      instrument,
      name: t.names.instruments[instrument],
      pattern: this.nextPatternName(kind),
    };
    const recorded = ["piano", "guitar", "chords"].includes(instrument);
    if (!(await (recorded ? this.editSlowly(edit) : this.edit(edit)))) return;
    const track = this.project?.tracks.at(-1);
    const created = this.project?.patterns.find((pattern) => !before.has(pattern.id));
    if (track) this.openEditor(track.id, created?.id);
  };

  /** In a new track, which stays open. */
  addPianoNotes = async (notes: Note[]) => {
    const { piano } = t.names.instruments;
    const edit: Edit = { type: "addPianoNotes", name: piano, pattern: piano, notes };
    if (!(await this.editSlowly(edit))) return false;
    const track = this.project?.tracks.at(-1);
    if (track?.content.type === "instrument") {
      this.openEditor(track.id, track.content.clips[0]?.pattern);
    }
    return true;
  };

  choosePiano = (track: number, preset: PianoPreset) =>
    this.editSlowly({ type: "setPianoPreset", track, preset });
  chooseGuitar = (track: number, preset: GuitarPreset) =>
    this.editSlowly({ type: "setGuitarPreset", track, preset });

  chooseDrums = (track: number, preset: DrumPreset) =>
    this.editSlowly({ type: "setDrumPreset", track, preset });

  /** The first time in the session an instrument reads its recordings. */
  private async editSlowly(edit: Edit) {
    this.busy = t.messages.preparingInstrument;
    const done = await this.edit(edit);
    this.busy = "";
    return done;
  }

  /** Runs an edit that creates a pattern, and shows it. */
  private createPattern = async (edit: Edit) => {
    const before = new Set(this.project?.patterns.map((pattern) => pattern.id));
    if (!(await this.edit(edit)) || !this.openIds) return;
    const created = this.project?.patterns.find((pattern) => !before.has(pattern.id));
    if (!created) return;
    const { track } = this.openIds;
    const sounding = this.patternStatus !== null;
    this.openEditor(track, created.id);
    if (sounding) await this.run(() => api.playPattern(track, created.id));
  };

  addPattern = (kind: PatternKind) =>
    this.createPattern({ type: "addPattern", kind, name: this.nextPatternName(kind) });

  addExample = (example: ExamplePattern) =>
    this.createPattern({
      type: "addExamplePattern",
      example,
      name: t.pattern.examples[example],
    });

  duplicatePattern = ({ id, name }: Pattern) =>
    this.createPattern({ type: "duplicatePattern", pattern: id, name: t.names.copy(name) });

  /** Shows another pattern. If one was sounding alone, the new one follows. */
  showPattern = async (pattern: number) => {
    if (!this.openIds) return;
    const { track } = this.openIds;
    this.openEditor(track, pattern);
    if (this.patternStatus) await this.run(() => api.playPattern(track, pattern));
  };

  togglePattern = () => {
    const editor = this.editor;
    if (!editor) return this.notify(t.messages.noPatternToPlay);
    return this.run(() => api.playPattern(editor.track.id, editor.pattern.id));
  };

  /** Puts the open pattern on the timeline: in the bar of the playhead, or
   *  after the last clip if that place is taken. */
  placePattern = (tick = this.cursor / this.samplesPerTick) => {
    const { editor, project } = this;
    if (!editor || !project) return;
    const bar = ticksPerBar(project.tempo);
    const length = patternLength(editor.pattern, project.tempo);
    let start = Math.floor(tick / bar + 1e-6) * bar;
    const taken = editor.clips.some(
      (clip) => clip.start < start + length && start < clip.start + clip.length,
    );
    if (taken) {
      const end = Math.max(...editor.clips.map((clip) => clip.start + clip.length));
      start = Math.ceil(end / bar) * bar;
    }
    const { track, pattern } = editor;
    return this.edit({ type: "addPatternClip", track: track.id, pattern: pattern.id, start });
  };

  // ----- Transport

  togglePlay = () => this.run(this.transport === "playing" ? api.pause : api.play);
  stop = () => this.run(api.stop);
  record = () => this.run(() => api.record(this.nextTrackName));
  recordKeys = (track: number, pattern: number, grid: number | null) =>
    this.run(() => api.recordKeys(track, pattern, grid));
  arm = (track: number | null) => this.run(() => api.arm(track));

  /** Moves the playhead on screen. Call `commitSeek` to make it effective. */
  previewSeek(samples: number) {
    if (this.isRecording) return;
    if (this.seeking === 0) this.seeking = 1;
    this.cursor = Math.max(0, Math.round(samples));
  }

  async commitSeek() {
    if (this.seeking === 0) return;
    const current = ++this.seeking;
    try {
      await api.seek(this.cursor);
    } catch (error) {
      this.fail(error);
    }
    if (this.seeking === current) this.seeking = 0;
  }

  seek(samples: number) {
    this.previewSeek(samples);
    void this.commitSeek();
  }

  // ----- View and preferences

  zoomTo(pixelsPerSecond: number) {
    this.pixelsPerSecond = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, pixelsPerSecond));
  }

  openSettings = (section: SettingsSection = "general") => {
    this.exporting = null;
    this.settingsSection = section;
  };

  changeSettings = (changes: Partial<Settings>) => this.run(() => api.changeSettings(changes));

  sourceLength(source: string): number {
    return this.state?.sourceLengths[source] ?? 0;
  }
}

export const studio = new Studio();
