import {
  lowerToKey,
  moveNotes,
  pasteNotes,
  placeOf,
  stretchNotes,
} from "./notes";
import { patternLength, ticksPerBeat } from "./music";
import { keyboard } from "./keyboard.svelte";
import { pen } from "./pen.svelte";
import { t } from "./i18n/index.svelte";
import { studio } from "./studio.svelte";
import type { Key, Note, Pattern, Project, Track } from "./types";

let clipboard: Note[] = [];

interface Open {
  track: Track;
  pattern: Pattern;
  project: Project;
}

/**
 * The notes of the open melody, which of them are selected and what can be
 * done with them. The mouse and the keyboard use the same actions.
 */
export class NoteEditor {
  /** Notes shown before Rust knows about them. */
  private draft = $state.raw<Note[] | null>(null);
  private selected = $state.raw<ReadonlySet<string>>(new Set());

  constructor(private open: () => Open) {}

  length = $derived.by(() => patternLength(this.open().pattern, this.open().project.tempo));
  /** The ones left outside when the pattern got shorter are kept, but hidden. */
  private all = $derived.by(() => this.draft ?? this.open().pattern.notes);
  notes = $derived(this.all.filter((note) => note.start < this.length));
  selection = $derived(this.notes.filter((note) => this.selected.has(placeOf(note))));
  /** The key that limits what is written, if there is one. */
  limit = $derived.by((): Key | null => (pen.onlyKey ? this.open().project.key : null));

  isSelected = (note: Note) => this.selected.has(placeOf(note));

  select(notes: Note[]) {
    this.selected = new Set(notes.map(placeOf));
  }

  toggle(note: Note) {
    const rest = this.selection.filter((other) => placeOf(other) !== placeOf(note));
    this.select(rest.length < this.selection.length ? rest : [...rest, note]);
  }

  // ----- Changes

  /** Every note but these. A drag takes it once, when it begins. */
  without(notes: Note[]): Note[] {
    const gone = new Set(notes.map(placeOf));
    return this.all.filter((note) => !gone.has(placeOf(note)));
  }

  /** Shows a change that is still being dragged. What lands on another note
   *  takes its place. */
  preview(others: Note[], changed: Note[]) {
    const taken = new Set(changed.map(placeOf));
    this.draft = [...others.filter((note) => !taken.has(placeOf(note))), ...changed];
    this.select(changed);
  }

  cancel() {
    this.draft = null;
  }

  /** Sends what is on screen to Rust. */
  async commit(continuous = false) {
    const notes = this.draft;
    if (!notes) return;
    const pattern = this.open().pattern.id;
    await studio.editContinuously({ type: "setNotes", pattern, notes, continuous });
    if (this.draft === notes) this.draft = null;
  }

  private change(before: Note[], after: Note[], continuous = false) {
    if (studio.isRecording) return;
    this.preview(this.without(before), after);
    void this.commit(continuous);
  }

  // ----- Actions

  hear = (pitch: number, velocity = pen.velocity) => keyboard.tap(pitch, velocity);

  /** A new note, as the pen says. */
  noteAt(tick: number, pitch: number): Note {
    const start = Math.floor(tick / pen.grid) * pen.grid;
    return {
      start,
      length: Math.min(pen.length, this.length - start),
      pitch: lowerToKey(pitch, this.limit),
      velocity: pen.velocity,
    };
  }

  add(note: Note) {
    this.change([], [note]);
    this.hear(note.pitch);
  }

  erase(notes = this.selection) {
    if (notes.length > 0) this.change(notes, []);
  }

  moveSelection(ticks: number, steps: number) {
    const before = this.selection;
    if (before.length === 0) return;
    const after = moveNotes(before, ticks, steps, this.limit, this.length);
    this.change(before, after, true);
    if (steps !== 0) this.hear(after[0].pitch, after[0].velocity);
  }

  stretchSelection(ticks: number) {
    const before = this.selection;
    if (before.length === 0) return;
    const after = stretchNotes(before, ticks, pen.grid, this.length);
    this.change(before, after, true);
    pen.length = after[0].length;
  }

  /** Moves to the closest line the beginning and the end of the selected notes,
   *  or of all of them. */
  correct() {
    const before = this.selection.length > 0 ? this.selection : this.notes;
    const closest = (tick: number) => Math.round(tick / pen.grid) * pen.grid;
    const last = this.length - pen.grid;
    const after = before.map((note) => ({
      ...note,
      start: Math.min(last, closest(note.start)),
      length: Math.max(pen.grid, closest(note.length)),
    }));
    const selected = this.selection.length > 0;
    this.change(before, after);
    if (!selected) this.select([]);
  }

  /** Changes each selected note, or the next ones if there is none. */
  setVelocity(change: (velocity: number) => number) {
    const limited = (velocity: number) => Math.max(1, Math.min(127, Math.round(change(velocity))));
    const before = this.selection;
    if (before.length === 0) pen.velocity = limited(pen.velocity);
    else {
      const after = before.map((note) => ({ ...note, velocity: limited(note.velocity) }));
      this.change(before, after, true);
    }
  }

  copy() {
    if (this.selection.length > 0) clipboard = this.selection;
  }

  cut() {
    this.copy();
    this.erase();
  }

  paste = (copied = clipboard) => {
    if (copied.length === 0) return;
    const beat = ticksPerBeat(this.open().project.tempo);
    const pasted = pasteNotes(copied, this.notes, this.length, pen.grid, beat);
    if (pasted) this.change([], pasted);
    else studio.notify(t.messages.pasteDoesNotFit);
  };

  duplicate() {
    this.paste(this.selection);
  }
}
