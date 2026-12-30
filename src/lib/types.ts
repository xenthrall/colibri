// Mirrors the Rust types in `src-tauri/crates/colibri-audio/src/`.
// Audio clips and the playhead are measured in whole samples. Patterns, notes
// and the loop are measured in ticks (960 per quarter note).

import type { Texts } from "./i18n/es";

export type TrackColor = "gold" | "sky" | "tangerine" | "leaf" | "teal" | "lime";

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

export interface Tempo {
  /** Hundredths of BPM: 9250 is 92.5. */
  centiBpm: number;
  beats: number;
  beatUnit: number;
}

export interface LoopRegion {
  enabled: boolean;
  start: number;
  end: number;
}

export interface Note {
  start: number;
  length: number;
  pitch: number;
  /** From 1 to 127. */
  velocity: number;
}

/** Drums play rhythms, and any other instrument plays the rest. */
export type PatternKind = "drums" | "melody" | "chords";

export type ChordKind =
  | "major"
  | "minor"
  | "seventh"
  | "majorSeventh"
  | "minorSeventh"
  | "sus2"
  | "sus4"
  | "sixth"
  | "addNinth"
  | "power"
  | "diminished"
  | "halfDiminished"
  | "augmented";

export interface Chord {
  /** Semitones above C, from 0 to 11. */
  root: number;
  kind: ChordKind;
}

export interface PlacedChord {
  start: number;
  chord: Chord;
}

export type Stroke = "rest" | "down" | "up" | "muted" | "bass" | "third" | "second" | "first";

/** What each value means is explained in `model/strumming.rs`. */
export interface Strumming {
  chords: PlacedChord[];
  strokes: Stroke[];
  capo: number;
}

export interface Pattern {
  id: number;
  name: string;
  kind: PatternKind;
  bars: number;
  /** From 0 (straight) to 100 (triplet). */
  swing: number;
  notes: Note[];
  /** Only in a pattern of chords. */
  strumming?: Strumming;
}

export interface PatternClip {
  id: number;
  pattern: number;
  start: number;
  offset: number;
  length: number;
}

export type DrumSound =
  | "kick"
  | "snare"
  | "closedHat"
  | "openHat"
  | "clap"
  | "rim"
  | "lowTom"
  | "midTom"
  | "highTom"
  | "crash"
  | "ride";
export type DrumPreset = "electronic" | "acoustic" | "rock" | "jazz";
export type ExamplePattern = 
  | "pop"
  | "ballad"
  | "hipHop"
  | "rock"
  | "funk"
  | "rimBallad"
  | "jazz"
  | "tomFill"
  | "chords"
  | "arpeggio"
  | "bassLine";

export interface Pad {
  sound: DrumSound;
  volumeDb: number;
  muted: boolean;
  soloed: boolean;
}

export type Wave = "sine" | "triangle" | "saw" | "square";
export type SynthPreset =
  | "bass"
  | "subBass"
  | "bass808"
  | "electricPiano"
  | "organ"
  | "pad"
  | "bell"
  | "pluck"
  | "lead"
  | "voice";
export type Vowel = "a" | "e" | "i" | "o" | "u";

/** Times in seconds. `sustain` is a level, from 0 to 1. */
export interface Envelope {
  attack: number;
  decay: number;
  sustain: number;
  release: number;
}

/** What each value does is explained in `model/synth.rs`. */
export interface Synth {
  preset: SynthPreset;
  first: Wave;
  second: Wave;
  blend: number;
  interval: number;
  detune: number;
  modulation: number;
  cutoff: number;
  resonance: number;
  sweep: number;
  punch: number;
  glide: number;
  vibrato: number;
  drive: number;
  vowel: Vowel | null;
  volume: Envelope;
  tone: Envelope;
}

export type DrumKit = { type: "drums"; preset: DrumPreset; humanize: number; pads: Pad[] };
export type PianoPreset = "concert" | "intimate" | "bright";

/** What each value does is explained in `model/piano.rs`. */
export interface Piano {
  preset: PianoPreset;
  brightness: number;
  dynamics: number;
  release: number;
}

export type GuitarPreset = "steel" | "nylon" | "jazz";

/** What each value does is explained in `model/guitar.rs`. */
export interface Guitar {
  preset: GuitarPreset;
  brightness: number;
  dynamics: number;
  release: number;
}

export type Melodic =
  | ({ type: "synth" } & Synth)
  | ({ type: "piano" } & Piano)
  | ({ type: "guitar" } & Guitar);
export type Instrument = DrumKit | Melodic;

/** What a person does with a keyboard. */
export type KeyEvent =
  | { type: "press"; pitch: number; velocity: number }
  | { type: "release"; pitch: number }
  | { type: "tap"; pitch: number; velocity: number }
  | { type: "strum"; chord: Chord; capo: number }
  | { type: "pedal"; down: boolean }
  | { type: "releaseAll" };

/** What each value does is explained in `model/effects.rs`. */
/** Every remedy goes from 0 to 1. They are explained in `model/cleaning.rs`. */
export interface Cleaning {
  enabled: boolean;
  noise: number;
  gaps: number;
  hiss: number;
  evenness: number;
}

/** From 0 to 1. They are explained in `model/tuning.rs`. */
export interface Tuning {
  enabled: boolean;
  amount: number;
  quickness: number;
}

export type TuningPreset = "natural" | "marked" | "robot";

/** What was sung in a recording. Places are samples of it. */
export interface Singing {
  /** Samples between two values of `line`. */
  step: number;
  /** Hundredths of a semitone, or 0 without a voice. */
  line: number[];
  notes: { start: number; length: number; pitch: number }[];
}

/** What is known of a recording by hearing it. */
export interface Heard {
  centiBpm: number;
  /** Sample where its first bar begins. */
  start: number;
  key: Key;
}

/** What each starting point contains. */
export interface Presets {
  voice: Record<VoicePreset, VoiceChange>;
  tuning: Record<TuningPreset, Tuning>;
  choir: Record<ChoirPreset, Choir>;
  effects: Record<EffectsPreset, TrackEffects>;
}

/** What each value means is explained in `model/voice.rs`. */
export interface VoiceChange {
  enabled: boolean;
  /** In semitones. */
  pitch: number;
  timbre: number;
  air: number;
}

export type VoicePreset = "feminine" | "highFeminine" | "deep" | "child";

/** How loud each singer is, from 0 to 1. They are explained in `model/choir.rs`. */
export interface Choir {
  enabled: boolean;
  doubles: number;
  above: number;
  below: number;
  octave: number;
  width: number;
}

export type ChoirPreset = "doubles" | "harmony" | "deep" | "full";

export interface TrackEffects {
  equalizer: Equalizer;
  compressor: Compressor;
  /** How much goes to the shared effects, from 0 to 1. */
  echo: number;
  reverb: number;
}

/** In Hz and decibels. */
export interface Band {
  frequency: number;
  gainDb: number;
}

export interface Equalizer {
  enabled: boolean;
  lowCut: number;
  low: Band;
  mid: Band;
  high: Band;
}

/** Times in seconds. */
export interface Compressor {
  enabled: boolean;
  amount: number;
  ratio: number;
  attack: number;
  release: number;
}

export type EffectsPreset = "clean" | "voice" | "bass" | "drums" | "pad";

export type EchoTime =
  | "sixteenth"
  | "eighthTriplet"
  | "eighth"
  | "dottedEighth"
  | "quarterTriplet"
  | "quarter"
  | "half";

export interface Echo {
  time: EchoTime;
  feedback: number;
  tone: number;
  volumeDb: number;
}

export type Space = "room" | "hall" | "cathedral";

export interface Reverb {
  space: Space;
  seconds: number;
  tone: number;
  volumeDb: number;
}

export interface Mixer {
  volumeDb: number;
  echo: Echo;
  reverb: Reverb;
}

/** One of the times that a part was recorded. What is heard are the clips. */
export interface KeptTake {
  id: number;
  source: string;
  timelineStart: number;
  sourceStart: number;
  length: number;
}

export type TrackContent =
  | { type: "audio"; cleaning: Cleaning; tuning: Tuning; voice: VoiceChange; choir: Choir; takes: KeptTake[]; clips: Clip[] }
  | { type: "instrument"; instrument: Instrument; clips: PatternClip[] };

export interface Track {
  id: number;
  name: string;
  color: TrackColor;
  volumeDb: number;
  pan: number;
  muted: boolean;
  soloed: boolean;
  effects: TrackEffects;
  content: TrackContent;
}

export type Scale =
  | "major"
  | "minor"
  | "harmonicMinor"
  | "dorian"
  | "majorPentatonic"
  | "minorPentatonic"
  | "blues";

export interface Key {
  /** Semitones above C, from 0 to 11. */
  root: number;
  scale: Scale;
}

export interface Project {
  name: string;
  sampleRate: number;
  tempo: Tempo;
  key: Key | null;
  loop: LoopRegion;
  patterns: Pattern[];
  tracks: Track[];
  mixer: Mixer;
}

export type SnapStep = "bar" | "quarter" | "eighth" | "sixteenth";

export type Theme = "system" | "light" | "dark";

/** `system` is the one of the computer, if Colibrí speaks it. */
export type Language = "system" | "es" | "en";

/** `language` uses the usual ones in the chosen language. */
export type NoteNames = "language" | "solfege" | "letters";

export type TrackSize = "compact" | "normal" | "large";

/** Where a panel is, next to the tracks. */
export type PanelPlace = "bottom" | "right";

/** The window that a panel can have. */
export interface PanelWindow {
  /** Whether the panel is there instead of next to the tracks. */
  detached: boolean;
  width: number;
  height: number;
}

export type TimelineUnit = "bars" | "seconds";

export interface Settings {
  theme: Theme;
  language: Language;
  noteNames: NoteNames;
  trackSize: TrackSize;
  /** Height of the place below the tracks, in pixels. */
  panelHeight: number;
  /** Width of the place at their right, in pixels. */
  sidePanelWidth: number;
  editorPlace: PanelPlace;
  mixerPlace: PanelPlace;
  editorWindow: PanelWindow;
  mixerWindow: PanelWindow;
  inputDevice: string | null;
  latencyMs: number;
  countIn: boolean;
  monitoring: boolean;
  metronome: boolean;
  metronomeDb: number;
  snap: boolean;
  snapTo: SnapStep;
  timelineUnit: TimelineUnit;
  /** Off, nothing leaves this computer. */
  assistant: boolean;
  assistantProvider: Provider;
  /** Without one, the usual one of that provider. */
  assistantModels: Partial<Record<Provider, string>>;
  recent: string[];
}

export type Provider = "xiaomi" | "anthropic" | "openAi" | "gemini";

export interface ProviderState {
  provider: Provider;
  hasKey: boolean;
  /** The usual ones. The first one is used if none is chosen. */
  models: string[];
}

/** How much the model thinks before writing. */
export type Care = "quick" | "slow";

export type Progress =
  | { stage: "composing" | "checking" | "finishing" }
  | { stage: "correcting"; time: number };

/** What can be seen of a base before adding it. */
export interface Base {
  title: string;
  bpm: number;
  key: Key;
  /** Their names. */
  tracks: string[];
}

/** A change to the song, before making it. */
export interface Change {
  /** What the model says, which is not always what it does. */
  text: string;
  /** What is really different. Empty if the model only answered. */
  differences: Difference[];
  /** Sample where the first one is heard. */
  from: number;
}

export type Difference =
  | { type: "tempo"; bpm: number }
  | { type: "key"; key: Key }
  | { type: "newTrack" | "removed" | "sound" | "pan"; track: string }
  | { type: "renamed"; track: string; name: string }
  | { type: "volume"; track: string; db: number }
  | { type: "echo" | "reverb"; track: string; more: boolean }
  /** Bars counted from 1: the first and the last one of each group. */
  | { type: "notes"; track: string; bars: [number, number][] };

/** A song that comes with the application. */
export interface Demo {
  name: string;
  description: keyof Texts["shell"]["demoDescriptions"];
}

export interface StudioState {
  project: Project | null;
  folder: string | null;
  dirty: boolean;
  canUndo: boolean;
  canRedo: boolean;
  /** Whether the last change is the base that the assistant wrote. */
  baseAdded: boolean;
  armedTrack: number | null;
  /** Length of each audio file, by name. */
  sourceLengths: Record<string, number>;
  settings: Settings;
  notices: Notice[];
  revision: number;
  /** Grows with every answer from Rust. */
  answer: number;
}

export type Transport = "stopped" | "playing" | "pattern" | "source" | "countIn" | "recording";

export interface LiveTake {
  track: number;
  timelineStart: number;
  sourceStart: number;
  length: number;
  samplesPerPeak: number;
}

export interface PatternStatus {
  track: number;
  pattern: number;
  tick: number;
}

/** Notes that are not in their pattern until the take ends. */
export interface PlayedNotes {
  pattern: number;
  notes: Note[];
}

export interface Status {
  transport: Transport;
  position: number;
  /** Beats left before recording begins. */
  countdown: number | null;
  /** The pattern that is being heard alone. */
  pattern: PatternStatus | null;
  /** Sample that is heard of a source alone. */
  sourcePosition: number | null;
  level: number;
  clipped: boolean;
  take: LiveTake | null;
  played: PlayedNotes | null;
  levels: Levels;
  revision: number;
}

/** The loudest sample of each side, where 1 is the maximum, and the decibels
 *  removed by the compressor or the limiter. */
export interface Level {
  left: number;
  right: number;
  reduction: number;
}

export interface Levels {
  tracks: Record<number, Level>;
  echo: Level;
  reverb: Level;
  master: Level;
}

/** What can go wrong. The phrases are in `i18n`, by `code`. */
export type Problem =
  | {
      code: "failed";
      action: keyof Texts["actions"];
      file: string | null;
      /** What the system answered, in its own words. */
      detail: string;
    }
  | {
      code: "device";
      action: keyof Texts["actions"];
      reason: keyof Texts["deviceProblems"];
    }
  | { code: "imports"; failures: { name: string; error: Problem }[] }
  | { code: "unknownFormat"; format: string }
  | { code: "unknownSource"; name: string }
  | { code: "unknownPeakLevel"; level: number }
  | { code: "keysUnavailable" | "providerFailed"; detail: string }
  | { code: keyof Texts["problems"] };

/** What the user has to know, although nothing was asked. */
export type Notice =
  | { code: "problem"; error: Problem }
  | { code: "takeNotRecovered"; error: Problem }
  | { code: "sourceMissing"; name: string }
  | { code: "changesRecovered" | "takeRecovered" | "soundLost" | "takeTooShort" | "notesNotKept" };

/** What goes into a file. Mirrors `Part` in `commands.rs`. */
export type ExportPart = { type: "song" } | { type: "track"; track: number } | { type: "tracks" };
export type ExportFormat = "mp3Best" | "mp3Small" | "wav24" | "wav16" | "flac";

export interface Exported {
  name: string;
  /** How much the limiter lowered the loudest instant, in decibels. */
  reduction: number;
}

export interface InputDevice {
  id: string;
  name: string;
  /** Which one of its inputs, when the system says it. */
  input: string | null;
}

/** `chords` is a guitar that begins with chords instead of a melody. */
export type NewInstrument = "drums" | "synth" | "piano" | "guitar" | "chords";

export type Edit =
  | { type: "renameProject"; name: string }
  | { type: "setBpm"; centiBpm: number }
  | { type: "setSignature"; beats: number; beatUnit: number }
  | { type: "setLoop"; loop: LoopRegion }
  | { type: "setKey"; key: Key | null }
  | { type: "addTrack"; name: string }
  /** `pattern` is the name of the one it brings. */
  | { type: "addInstrumentTrack"; instrument: NewInstrument; name: string; pattern: string }
  | { type: "deleteTrack"; track: number }
  | { type: "renameTrack"; track: number; name: string }
  | { type: "moveTrack"; track: number; index: number }
  | { type: "setColor"; track: number; color: TrackColor }
  | { type: "setVolume"; track: number; db: number }
  | { type: "setPan"; track: number; pan: number }
  | { type: "setMuted"; track: number; muted: boolean }
  | { type: "setSoloed"; track: number; soloed: boolean }
  | { type: "addPianoNotes"; name: string; pattern: string; notes: Note[] }
  | { type: "fitTempo"; clip: number; centiBpm: number; firstBar: number; key: Key | null }
  | { type: "moveClip"; clip: number; track: number; timelineStart: number }
  | { type: "trimStart"; clip: number; to: number }
  | { type: "trimEnd"; clip: number; to: number }
  | { type: "splitClip"; clip: number; at: number }
  | { type: "duplicateClip"; clip: number }
  | { type: "deleteClip"; clip: number }
  | { type: "setFadeIn"; clip: number; length: number }
  | { type: "setFadeOut"; clip: number; length: number }
  | { type: "addPatternClip"; track: number; pattern: number; start: number }
  | { type: "movePatternClip"; clip: number; track: number; start: number }
  | { type: "trimPatternStart"; clip: number; to: number }
  | { type: "trimPatternEnd"; clip: number; to: number }
  | { type: "addPattern"; kind: PatternKind; name: string }
  | { type: "addExamplePattern"; example: ExamplePattern; name: string }
  | { type: "duplicatePattern"; pattern: number; name: string }
  | { type: "renamePattern"; pattern: number; name: string }
  | { type: "deletePattern"; pattern: number }
  | { type: "setPatternBars"; pattern: number; bars: number }
  | { type: "setSwing"; pattern: number; swing: number }
  /** `continuous` joins it with the previous one in a single undo. */
  | { type: "setNotes"; pattern: number; notes: Note[]; continuous: boolean }
  | { type: "setStrumming"; pattern: number; strumming: Strumming }
  | { type: "setSteps"; pattern: number; steps: Step[] }
  | { type: "setDrumPreset"; track: number; preset: DrumPreset }
  | { type: "setHumanize"; track: number; amount: number }
  | { type: "setPadVolume"; track: number; sound: DrumSound; db: number }
  | { type: "setPadMuted"; track: number; sound: DrumSound; muted: boolean }
  | { type: "setPadSoloed"; track: number; sound: DrumSound; soloed: boolean }
  | { type: "setSynth"; track: number; synth: Synth }
  | { type: "setSynthPreset"; track: number; preset: SynthPreset }
  | { type: "setPiano"; track: number; piano: Piano }
  | { type: "setPianoPreset"; track: number; preset: PianoPreset }
  | { type: "setGuitar"; track: number; guitar: Guitar }
  | { type: "setGuitarPreset"; track: number; preset: GuitarPreset }
  | { type: "setCleaning"; track: number; cleaning: Cleaning }
  | { type: "useTake"; track: number; take: number; from: number; to: number }
  | { type: "deleteTake"; track: number; take: number }
  | { type: "improveVoice"; track: number }
  | { type: "setTuning"; track: number; tuning: Tuning }
  | { type: "setTuningPreset"; track: number; preset: TuningPreset }
  | { type: "setVoice"; track: number; voice: VoiceChange }
  | { type: "setVoicePreset"; track: number; preset: VoicePreset }
  | { type: "setChoir"; track: number; choir: Choir }
  | { type: "setChoirPreset"; track: number; preset: ChoirPreset }
  | { type: "setEqualizer"; track: number; equalizer: Equalizer }
  | { type: "setCompressor"; track: number; compressor: Compressor }
  | { type: "setEffectsPreset"; track: number; preset: EffectsPreset }
  | { type: "setSend"; track: number; send: "echo" | "reverb"; amount: number }
  | { type: "setMasterVolume"; db: number }
  | { type: "setEcho"; echo: Echo }
  | { type: "setReverb"; reverb: Reverb }
  | { type: "setSpace"; space: Space };

/** A cell of the drum machine. Velocity 0 turns it off, and more than one hit
 *  is a roll. */
export interface Step {
  sound: DrumSound;
  step: number;
  velocity: number;
  hits: number;
}
