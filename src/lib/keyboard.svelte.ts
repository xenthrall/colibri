import * as api from "./api";
import { PITCHES } from "./notes";
import { pen } from "./pen.svelte";
import { studio } from "./studio.svelte";
import type { Chord, KeyEvent } from "./types";

/** Keys of the computer that play, with the semitones from the first one. They
 *  go by their place, so they are the same whatever the language. */
const KEYS: Record<string, number> = {
  KeyA: 0,
  KeyW: 1,
  KeyS: 2,
  KeyE: 3,
  KeyD: 4,
  KeyF: 5,
  KeyT: 6,
  KeyG: 7,
  KeyY: 8,
  KeyH: 9,
  KeyU: 10,
  KeyJ: 11,
  KeyK: 12,
  KeyO: 13,
  KeyL: 14,
};

const OCTAVE = 12;
const MAX_OCTAVE = 8;
const VELOCITY_STEP = 16;

/**
 * Playing the open instrument with the mouse or with the keys of the computer.
 * Rust makes the sound; this only says what each finger does.
 */
class Keyboard {
  private wanted = $state(false);
  /** `Do4` is the middle C. */
  octave = $state(4);
  velocity = $state(96);
  pedal = $state(false);
  /** What each finger is pressing. The mouse is one more. */
  private fingers = $state.raw<ReadonlyMap<string, number>>(new Map());

  /** The track that can be played: the one that is open, if it has notes. */
  private track = $derived.by((): number | null => {
    const { editor, mixerOpen } = studio;
    const plays = editor && !mixerOpen && editor.instrument.type !== "drums";
    return plays ? editor.track.id : null;
  });

  /** Whether the letters are notes instead of shortcuts. */
  on = $derived(this.wanted && this.track !== null);
  held = $derived<ReadonlySet<number>>(new Set(this.fingers.values()));

  /** The letter that plays each note, by pitch. */
  letters = $derived.by(() => {
    const letters = new Map<number, string>();
    if (!this.on) return letters;
    for (const [code, semitone] of Object.entries(KEYS)) {
      letters.set(this.firstPitch + semitone, code.slice(3));
    }
    return letters;
  });

  private get firstPitch() {
    return (this.octave + 1) * OCTAVE;
  }

  toggle = () => {
    if (this.track === null) {
      return studio.notify("Abre un piano, una guitarra o un sintetizador para tocarlo con el teclado.");
    }
    this.wanted = !this.wanted;
    if (!this.wanted) this.releaseAll();
  };

  /** Opens the sound card, so the first note is not late. */
  wake() {
    void this.send();
  }

  // ----- Fingers

  press(finger: string, pitch: number, velocity = this.velocity) {
    if (pitch < 0 || pitch >= PITCHES) return;
    const before = this.fingers.get(finger);
    if (before === pitch) return;
    void this.send({ type: "press", pitch, velocity });
    this.fingers = new Map(this.fingers).set(finger, pitch);
    if (before !== undefined) this.leave(before);
  }

  release(finger: string) {
    const pitch = this.fingers.get(finger);
    if (pitch === undefined) return;
    const fingers = new Map(this.fingers);
    fingers.delete(finger);
    this.fingers = fingers;
    this.leave(pitch);
  }

  /** The key goes up when the last finger leaves it. */
  private leave(pitch: number) {
    if (!this.held.has(pitch)) void this.send({ type: "release", pitch });
  }

  releaseAll = () => {
    if (this.fingers.size === 0 && !this.pedal) return;
    this.fingers = new Map();
    this.pedal = false;
    void this.send({ type: "releaseAll" });
  };

  setPedal(down: boolean) {
    if (down === this.pedal) return;
    this.pedal = down;
    void this.send({ type: "pedal", down });
  }

  /** A short note, to hear what is being written. While something else sounds
   *  it stays quiet: the note will be heard in its place. */
  tap(pitch: number, velocity: number) {
    if (!studio.isSounding) void this.send({ type: "tap", pitch, velocity });
  }

  /** The same with a whole chord. */
  strum(chord: Chord, capo: number) {
    if (!studio.isSounding) void this.send({ type: "strum", chord, capo });
  }

  private lastTrack: number | null = null;
  private waiting: { track: number; events: KeyEvent[] }[] = [];
  private sending = false;

  /** One message at a time: what happens meanwhile goes together in the next
   *  one. So everything arrives, and in order. */
  private async send(...events: KeyEvent[]) {
    // When the instrument has just been closed, its keys still have to go up.
    const track = this.track ?? this.lastTrack;
    if (track === null) return;
    this.lastTrack = track;
    const last = this.waiting.at(-1);
    if (last?.track === track) last.events.push(...events);
    else this.waiting.push({ track, events });
    if (this.sending) return;
    this.sending = true;
    for (let next = this.waiting.shift(); next; next = this.waiting.shift()) {
      await api.playKeys(next.track, next.events).catch((error) => studio.fail(error));
    }
    this.sending = false;
  }

  // ----- Keys of the computer

  /** Returns whether the key was for the piano. */
  handleDown(event: KeyboardEvent): boolean {
    if (!this.on || event.ctrlKey || event.metaKey || event.altKey) return false;
    const action = this.actionFor(event.code);
    if (!action) return false;
    event.preventDefault();
    if (!event.repeat) action();
    return true;
  }

  handleUp(event: KeyboardEvent) {
    if (event.code === "KeyB") this.setPedal(false);
    this.release(event.code);
  }

  private actionFor(code: string): (() => unknown) | null {
    const semitone = KEYS[code];
    if (semitone !== undefined) return () => this.press(code, this.firstPitch + semitone);
    switch (code) {
      case "KeyZ":
        return () => this.moveOctave(-1);
      case "KeyX":
        return () => this.moveOctave(1);
      case "KeyC":
        return () => this.changeVelocity(-VELOCITY_STEP);
      case "KeyV":
        return () => this.changeVelocity(VELOCITY_STEP);
      case "KeyB":
        return () => this.setPedal(true);
      case "Escape":
        return this.toggle;
    }
    return null;
  }

  moveOctave(octaves: number) {
    this.octave = Math.max(0, Math.min(MAX_OCTAVE, this.octave + octaves));
  }

  private changeVelocity(change: number) {
    this.velocity = Math.max(1, Math.min(127, this.velocity + change));
  }

  // ----- Recording

  /** While the piano is being played, it is what is recorded; if not, the
   *  microphone. */
  record = () => {
    const { editor } = studio;
    if (!this.on || !editor || studio.isRecording) return studio.record();
    return studio.recordKeys(editor.track.id, editor.pattern.id, pen.correct ? pen.grid : null);
  };
}

export const keyboard = new Keyboard();
