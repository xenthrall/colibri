<!-- One row per pitch and time from left to right. Click writes a note, drag
     moves it, its right edge stretches it and right click erases it. With the
     keyboard there is a cursor: arrows, Enter and the usual shortcuts. -->
<script lang="ts">
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import ChevronUp from "@lucide/svelte/icons/chevron-up";
  import { untrack } from "svelte";
  import PianoKeys from "$lib/components/piano/PianoKeys.svelte";
  import { formatBar, ticksPerBar, ticksPerBeat } from "$lib/music";
  import { keyboard } from "$lib/keyboard.svelte";
  import type { NoteEditor } from "$lib/note-editor.svelte";
  import {
    inKey,
    isBlackKey,
    MIN_NOTE,
    movePitch,
    moveNotes,
    noteName,
    PITCHES,
    placeOf,
    stepsBetween,
    stretchNotes,
  } from "$lib/notes";
  import { pen } from "$lib/pen.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { Key, Note, Tempo } from "$lib/types";

  interface Props {
    editor: NoteEditor;
    /** Notes of a take that has not ended. */
    recorded: Note[];
    tempo: Tempo;
    songKey: Key | null;
  }

  let { editor, recorded, tempo, songKey }: Props = $props();

  const ROW = 16;
  const KEYS_WIDTH = 76;
  const RULER = 18;
  const EDGE = 7;
  const MAX_ZOOM = 16;
  /** Pointers tremble; less than this is a click, not a drag. */
  const DRAG_THRESHOLD = 3;
  const OCTAVE = 12;
  const VELOCITY_STEP = 8;

  interface Place {
    tick: number;
    pitch: number;
  }

  type Gesture = { x: number; y: number; from: Place; moved: boolean } & (
    | {
        type: "draw" | "move" | "stretch";
        /** The one under the pointer. */
        note: Note;
        group: Note[];
        others: Note[];
        /** Last pitch that was played. */
        heard: number;
      }
    | { type: "select"; to: Place; kept: Note[] }
  );

  let scroller: HTMLDivElement;
  let lane: HTMLDivElement;
  let viewWidth = $state(0);
  let viewHeight = $state(0);
  let scrollTop = $state(0);
  /** 1 shows the whole pattern. */
  let zoom = $state(1);
  let gesture = $state.raw<Gesture | null>(null);
  let hovered = $state<number | null>(null);
  /** Where the keyboard writes. */
  let cursor = $state.raw<Place>({ tick: 0, pitch: 60 });

  const width = $derived(Math.max(1, viewWidth - KEYS_WIDTH) * zoom);
  const perTick = $derived(width / editor.length);
  const bar = $derived(ticksPerBar(tempo));
  const bars = $derived(Math.round(editor.length / bar));
  const top = (pitch: number) => (PITCHES - 1 - pitch) * ROW;

  /** The vertical lines, as SVG paths. Drawn one by one because repeated
   *  backgrounds are rounded, and end up away from the notes. */
  const lines = $derived.by(() => {
    const levels = [bar, ticksPerBeat(tempo), pen.grid];
    return levels.map((ticks, level) => {
      // Lines too close together would become a stain.
      if (ticks * perTick < 6) return "";
      let path = "";
      for (let tick = 0; tick < editor.length; tick += ticks) {
        const drawn = levels.slice(0, level).some((coarser) => tick % coarser === 0);
        if (!drawn) path += `M${Math.round(tick * perTick) + 0.5} 0V${PITCHES * ROW}`;
      }
      return path;
    });
  });

  const box = $derived.by(() => {
    if (gesture?.type !== "select" || !gesture.moved) return null;
    const { from, to } = gesture;
    return {
      start: Math.min(from.tick, to.tick),
      end: Math.max(from.tick, to.tick),
      low: Math.min(from.pitch, to.pitch),
      high: Math.max(from.pitch, to.pitch),
    };
  });

  /** The keys that are down, whoever plays them. */
  const lit = $derived.by((): ReadonlySet<number> => {
    const tick = studio.patternTick;
    if (tick === null) return keyboard.held;
    const sounding = editor.notes.filter(
      (note) => note.start <= tick && tick < note.start + note.length,
    );
    return new Set([...keyboard.held, ...sounding.map((note) => note.pitch)]);
  });
  /** The closest ones that sound out of sight. */
  const above = $derived.by(() => {
    const hidden = [...lit].filter((pitch) => top(pitch) + ROW / 2 < scrollTop);
    return hidden.length ? Math.min(...hidden) : null;
  });
  const below = $derived.by(() => {
    const bottom = scrollTop + viewHeight - RULER;
    const hidden = [...lit].filter((pitch) => top(pitch) + ROW / 2 > bottom);
    return hidden.length ? Math.max(...hidden) : null;
  });

  // The keys that have a letter are always in sight.
  $effect(() => {
    if (keyboard.letters.size === 0) return;
    const pitches = [...keyboard.letters.keys()];
    const [low, high] = [Math.min(...pitches), Math.max(...pitches)];
    untrack(() => {
      const [first, last] = [top(high), top(low) + ROW];
      const height = scroller.clientHeight - RULER;
      if (first < scroller.scrollTop || last > scroller.scrollTop + height) {
        // If they do not all fit, the first ones.
        scroller.scrollTop = Math.max((first + last - height) / 2, last - height);
      }
    });
  });

  // Begins where the notes are, or around the middle C.
  $effect(() => {
    untrack(() => {
      const pitches = editor.notes.map((note) => note.pitch);
      const middle = pitches.length ? (Math.min(...pitches) + Math.max(...pitches)) / 2 : 60;
      cursor = { tick: 0, pitch: Math.round(middle) };
      scroller.scrollTop = top(middle) - scroller.clientHeight / 2 + ROW;
    });
  });

  // ----- Mouse

  function placeAt(event: PointerEvent): Place {
    const { left, top } = lane.getBoundingClientRect();
    const row = Math.floor((event.clientY - top) / ROW);
    return {
      tick: Math.max(0, Math.min(editor.length - 1, (event.clientX - left) / perTick)),
      pitch: Math.max(0, Math.min(PITCHES - 1, PITCHES - 1 - row)),
    };
  }

  function noteUnder(event: PointerEvent | MouseEvent): Note | undefined {
    const place = (event.target as Element).closest<HTMLElement>("[data-place]")?.dataset.place;
    return editor.notes.find((note) => placeOf(note) === place);
  }

  function onpointerdown(event: PointerEvent) {
    if (event.button !== 0 || studio.isRecording) return;
    const from = placeAt(event);
    const note = noteUnder(event);
    const adds = event.shiftKey || event.ctrlKey || event.metaKey;
    const start = { x: event.clientX, y: event.clientY, from, moved: false };
    cursor = { tick: Math.floor(from.tick / pen.grid) * pen.grid, pitch: from.pitch };
    lane.setPointerCapture(event.pointerId);
    scroller.focus({ preventScroll: true });

    if (note && adds) {
      editor.toggle(note);
    } else if (note) {
      if (!editor.isSelected(note)) editor.select([note]);
      const group = editor.selection;
      const right = (note.start + note.length - from.tick) * perTick;
      const edge = Math.min(EDGE, (note.length * perTick) / 3);
      const type = right <= edge ? "stretch" : "move";
      gesture = { ...start, type, note, group, others: editor.without(group), heard: note.pitch };
      editor.hear(note.pitch, note.velocity);
    } else if (adds) {
      gesture = { ...start, type: "select", to: from, kept: editor.selection };
    } else {
      const written = editor.noteAt(from.tick, from.pitch);
      const others = editor.without([]);
      gesture = { ...start, type: "draw", note: written, group: [written], others, heard: written.pitch };
      editor.preview(others, [written]);
      editor.hear(written.pitch);
    }
  }

  function onpointermove(event: PointerEvent) {
    const place = placeAt(event);
    hovered = place.pitch;
    if (!gesture) return;
    const far = Math.hypot(event.clientX - gesture.x, event.clientY - gesture.y);
    if (!gesture.moved && far < DRAG_THRESHOLD) return;
    const current = { ...gesture, moved: true };
    gesture = current;
    if (current.type === "select") {
      gesture = { ...current, to: place };
      const { start, end, low, high } = box ?? { start: 0, end: 0, low: 0, high: -1 };
      const inside = editor.notes.filter(
        (note) =>
          note.start < end &&
          note.start + note.length > start &&
          note.pitch >= low &&
          note.pitch <= high,
      );
      editor.select([...current.kept, ...inside]);
      return;
    }

    const { note, group, others } = current;
    // The note under the pointer goes to the grid and takes the rest along.
    const stick = (tick: number) =>
      event.altKey ? Math.round(tick) : Math.round(tick / pen.grid) * pen.grid;
    const end = note.start + note.length;
    const ticks = place.tick - current.from.tick;
    if (current.type === "move") {
      const steps = stepsBetween(current.from.pitch, place.pitch, editor.limit);
      const shift = stick(note.start + ticks) - note.start;
      const moved = moveNotes(group, shift, steps, editor.limit, editor.length);
      const { pitch } = moved[group.indexOf(note)];
      if (pitch !== current.heard) editor.hear(pitch, note.velocity);
      gesture = { ...current, heard: pitch };
      editor.preview(others, moved);
    } else {
      const drawing = current.type === "draw";
      // A new note covers the cell of the pointer and is never cut by a tremble.
      const target = drawing ? Math.max(end, stick(place.tick + pen.grid / 2)) : stick(end + ticks);
      const shortest = event.altKey ? MIN_NOTE : pen.grid;
      const stretched = stretchNotes(group, target - end, shortest, editor.length);
      editor.preview(others, stretched);
    }
  }

  function onpointerup() {
    const finished = gesture;
    gesture = null;
    if (!finished || finished.type === "select") return;
    if (finished.type === "draw" || finished.moved) void editor.commit();
    else editor.select([finished.note]);
    const after = editor.selection[0];
    if (after && finished.type !== "move") pen.length = after.length;
  }

  function onpointercancel() {
    if (gesture && gesture.type !== "select") {
      editor.cancel();
      editor.select(gesture.type === "draw" ? [] : gesture.group);
    }
    gesture = null;
  }

  function oncontextmenu(event: MouseEvent) {
    event.preventDefault();
    const note = noteUnder(event);
    if (!note || gesture) return;
    editor.erase(editor.isSelected(note) ? editor.selection : [note]);
  }

  function onwheel(event: WheelEvent) {
    if (!event.ctrlKey) return;
    event.preventDefault();
    const pointer = event.clientX - scroller.getBoundingClientRect().left - KEYS_WIDTH;
    const tick = (scroller.scrollLeft + pointer) / perTick;
    zoom = Math.max(1, Math.min(MAX_ZOOM, zoom * Math.exp(-event.deltaY * 0.002)));
    // After the lane has its new width, the same tick stays under the pointer.
    requestAnimationFrame(() => (scroller.scrollLeft = tick * perTick - pointer));
  }

  // ----- Keyboard

  function onkeydown(event: KeyboardEvent) {
    // While something is dragged, the mouse is in charge.
    if (event.altKey || gesture) return;
    const action =
      event.ctrlKey || event.metaKey ? commandFor(event.key.toLowerCase()) : actionFor(event);
    if (!action) return;
    event.preventDefault();
    event.stopPropagation();
    action();
  }

  function commandFor(key: string): (() => unknown) | null {
    switch (key) {
      case "a":
        return () => editor.select(editor.notes);
      case "c":
        return () => editor.copy();
      case "x":
        return () => editor.cut();
      case "v":
        return () => editor.paste();
      case "d":
        return () => editor.duplicate();
    }
    return null;
  }

  function actionFor({ key, shiftKey }: KeyboardEvent): (() => unknown) | null {
    const selected = editor.selection.length > 0;
    switch (key) {
      case "ArrowLeft":
      case "ArrowRight": {
        const ticks = key === "ArrowLeft" ? -pen.grid : pen.grid;
        if (!selected) return () => moveCursor(ticks, 0);
        if (shiftKey) return () => editor.stretchSelection(ticks);
        return () => moveSelection(ticks, 0);
      }
      case "ArrowUp":
      case "ArrowDown": {
        const direction = key === "ArrowUp" ? 1 : -1;
        if (selected) return () => moveSelection(0, direction, shiftKey);
        return () => moveCursor(0, direction, shiftKey);
      }
      case "Enter":
        return () => writeAtCursor();
      // Never reaches the clip that is selected in the timeline.
      case "Delete":
      case "Backspace":
        return () => editor.erase();
      case "+":
        return () => editor.setVelocity((velocity) => velocity + VELOCITY_STEP);
      case "-":
        return () => editor.setVelocity((velocity) => velocity - VELOCITY_STEP);
      case "Escape":
        return selected ? leaveSelection : null;
    }
    return null;
  }

  /** An octave has as many steps as notes there are in the key. */
  const stepsIn = (octave: boolean) =>
    octave ? stepsBetween(0, OCTAVE, editor.limit) : 1;

  function moveSelection(ticks: number, direction: number, octave = false) {
    editor.moveSelection(ticks, direction * stepsIn(octave));
    const note = editor.selection[0];
    if (note) reveal({ tick: note.start, pitch: note.pitch });
  }

  function moveCursor(ticks: number, direction: number, octave = false) {
    const pitch = movePitch(cursor.pitch, direction * stepsIn(octave), editor.limit);
    cursor = {
      tick: Math.max(0, Math.min(editor.length - pen.grid, cursor.tick + ticks)),
      pitch: pitch >= 0 && pitch < PITCHES ? pitch : cursor.pitch,
    };
    reveal(cursor);
    if (direction !== 0) editor.hear(cursor.pitch);
  }

  /** Writes a note and goes to the next place, or selects the one that is
   *  already there. */
  function writeAtCursor() {
    if (editor.selection.length > 0) return leaveSelection();
    const { tick, pitch } = cursor;
    const there = editor.notes.find(
      (note) => note.pitch === pitch && note.start <= tick && tick < note.start + note.length,
    );
    if (there) return editor.select([there]);
    editor.add(editor.noteAt(tick, pitch));
    editor.select([]);
    moveCursor(pen.length, 0);
  }

  function leaveSelection() {
    const note = editor.selection[0];
    if (note) cursor = { tick: Math.floor(note.start / pen.grid) * pen.grid, pitch: note.pitch };
    editor.select([]);
  }

  function reveal({ tick, pitch }: Place) {
    const [x, y] = [tick * perTick, top(pitch)];
    const [viewX, viewY] = [scroller.clientWidth - KEYS_WIDTH, scroller.clientHeight - RULER];
    const margin = ROW * 2;
    if (x < scroller.scrollLeft) scroller.scrollLeft = x - margin;
    else if (x > scroller.scrollLeft + viewX - margin) scroller.scrollLeft = x - viewX / 2;
    if (y < scroller.scrollTop) scroller.scrollTop = y - margin;
    else if (y > scroller.scrollTop + viewY - margin) scroller.scrollTop = y - viewY + margin;
  }

  const spoken = $derived.by(() => {
    const [note] = editor.selection;
    const { tick, pitch } = note ? { tick: note.start, pitch: note.pitch } : cursor;
    return `${noteName(pitch)}, compás ${formatBar(tick, tempo)}`;
  });
</script>

{#snippet beyond(pitch: number, up: boolean)}
  <button
    type="button"
    class={["beyond", up ? "up" : "down"]}
    style:width={`${KEYS_WIDTH}px`}
    style:top={up ? `${RULER + 1}px` : undefined}
    title={`Suena ${noteName(pitch)}. Clic para verla`}
    aria-label={`Suena ${noteName(pitch)}. Clic para verla`}
    onclick={() => (scroller.scrollTop = top(pitch) - scroller.clientHeight / 2 + ROW)}
  >
    {#if up}<ChevronUp size={13} />{:else}<ChevronDown size={13} />{/if}
    {noteName(pitch)}
  </button>
{/snippet}

<div class="frame">
  <!-- An application role is meant to be focused and to handle its own keys. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    bind:this={scroller}
    bind:clientWidth={viewWidth}
    bind:clientHeight={viewHeight}
    onscroll={() => (scrollTop = scroller.scrollTop)}
    class="roll"
    role="application"
    aria-label="Notas. Flechas para moverte, Entrar para escribir, Escape para soltar la selección"
    tabindex="0"
    {onkeydown}
    {onwheel}
  >
    <p class="sr-only" aria-live="polite">{spoken}</p>
    <div class="ruler" style:width={`${KEYS_WIDTH + width}px`} style:height={`${RULER}px`}>
      <span class="corner" style:width={`${KEYS_WIDTH}px`}></span>
      {#each { length: bars }, index}
        <span class="digits bar-number" style:left={`${KEYS_WIDTH + index * bar * perTick}px`}
          >{index + 1}</span
        >
      {/each}
    </div>
    <div class="flex" style:width={`${KEYS_WIDTH + width}px`}>
      <PianoKeys width={KEYS_WIDTH} row={ROW} {songKey} {hovered} {lit} />
      <div
        bind:this={lane}
        class={["lane", gesture?.type]}
        style:width={`${width}px`}
        style:height={`${PITCHES * ROW}px`}
        role="presentation"
        {onpointerdown}
        {onpointermove}
        {onpointerup}
        {onpointercancel}
        onpointerleave={() => (hovered = null)}
        {oncontextmenu}
      >
        {#each { length: PITCHES }, pitch}
          <div
            class={[
              "row",
              {
                lit: songKey ? inKey(pitch, songKey) : !isBlackKey(pitch),
                root: songKey && pitch % 12 === songKey.root,
                octave: pitch % 12 === 0,
              },
            ]}
            style:top={`${top(pitch)}px`}
            style:height={`${ROW}px`}
          ></div>
        {/each}
        <svg class="lines" width="100%" height="100%" aria-hidden="true">
          <path class="step" d={lines[2]} />
          <path class="beat" d={lines[1]} />
          <path class="bar" d={lines[0]} />
        </svg>

        {#each editor.notes as note (placeOf(note))}
          <div
            class={["note", { selected: editor.isSelected(note) }]}
            style:left={`${note.start * perTick}px`}
            style:top={`${top(note.pitch) + 1}px`}
            style:width={`${Math.max(3, Math.min(note.length, editor.length - note.start) * perTick - 1)}px`}
            style:height={`${ROW - 2}px`}
            style:--level={note.velocity / 127}
            data-place={placeOf(note)}
            title={gesture ? undefined : `${noteName(note.pitch)}, intensidad ${note.velocity}. Clic derecho para borrar`}
          >
            <span class="edge"></span>
          </div>
        {/each}

        {#each recorded as note (placeOf(note))}
          <div
            class="note recorded"
            style:left={`${note.start * perTick}px`}
            style:top={`${top(note.pitch) + 1}px`}
            style:width={`${Math.max(3, note.length * perTick - 1)}px`}
            style:height={`${ROW - 2}px`}
            style:--level={note.velocity / 127}
          ></div>
        {/each}

        {#if editor.selection.length === 0}
          <div
            class="cursor"
            style:left={`${cursor.tick * perTick}px`}
            style:top={`${top(cursor.pitch)}px`}
            style:width={`${pen.grid * perTick}px`}
            style:height={`${ROW}px`}
          ></div>
        {/if}
        {#if box}
          <div
            class="box"
            style:left={`${box.start * perTick}px`}
            style:top={`${top(box.high)}px`}
            style:width={`${(box.end - box.start) * perTick}px`}
            style:height={`${(box.high - box.low + 1) * ROW}px`}
          ></div>
        {/if}
        {#if studio.patternTick !== null}
          <div class="playhead" style:left={`${studio.patternTick * perTick}px`}></div>
        {/if}
      </div>
    </div>
    {#if editor.notes.length === 0 && recorded.length === 0}
      <p class="hint">
        Haz clic para escribir una nota y arrastra para alargarla
      </p>
    {/if}
  </div>
  {#if above !== null}{@render beyond(above, true)}{/if}
  {#if below !== null}{@render beyond(below, false)}{/if}
</div>

<style>
  .frame {
    position: relative;
    display: flex;
    min-height: 0;
    flex: 1;
  }
  .roll {
    position: relative;
    min-height: 0;
    flex: 1;
    overflow: auto;
    border: 1px solid var(--color-line);
    border-radius: var(--radius-control);
    background: var(--color-canvas);
  }

  .ruler {
    position: sticky;
    top: 0;
    z-index: 3;
    background: var(--color-panel);
    border-bottom: 1px solid var(--color-line);
  }

  .corner {
    position: sticky;
    left: 0;
    z-index: 1;
    display: block;
    height: 100%;
    background: var(--color-panel);
  }

  .bar-number {
    position: absolute;
    top: 1px;
    padding-left: 4px;
    font-size: 0.6875rem;
    color: var(--color-muted);
  }

  .lane {
    position: relative;
    flex-shrink: 0;
    overflow: clip;
    cursor: crosshair;
    touch-action: none;
  }

  .row,
  .lines {
    position: absolute;
    inset-inline: 0;
    pointer-events: none;
  }

  .row.lit {
    background: color-mix(in oklab, var(--color-raised) 65%, transparent);
  }

  .row.root {
    background: var(--color-hover);
  }

  .row.octave {
    border-bottom: 1px solid var(--color-control);
  }

  .lines {
    inset-block: 0;
  }

  .step {
    stroke: var(--color-line);
  }

  .beat {
    stroke: color-mix(in oklab, var(--color-control) 45%, var(--color-line));
  }

  .bar {
    stroke: var(--color-control);
  }

  .note {
    position: absolute;
    border-radius: 3px;
    background: color-mix(
      in oklab,
      var(--track) calc(30% + 70% * var(--level)),
      var(--color-canvas)
    );
    box-shadow: inset 0 0 0 1px var(--track);
    cursor: grab;
  }

  .note.selected {
    outline: 2px solid var(--color-magenta);
    z-index: 1;
  }

  .note.recorded {
    pointer-events: none;
  }

  /* A key that sounds out of sight. */
  .beyond {
    position: absolute;
    left: 1px;
    z-index: 4;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 2px;
    height: 16px;
    background: var(--track);
    color: var(--color-on-track);
    font-size: 0.625rem;
    font-weight: 700;
  }

  .beyond.down {
    bottom: 1px;
  }

  .edge {
    position: absolute;
    inset-block: 0;
    right: 0;
    width: min(7px, 33%);
    cursor: ew-resize;
  }

  .lane.move,
  .lane.move .note {
    cursor: grabbing;
  }

  .lane.stretch,
  .lane.draw,
  .lane.stretch .note,
  .lane.draw .note {
    cursor: ew-resize;
  }

  .box {
    position: absolute;
    border: 1px solid var(--color-magenta);
    background: color-mix(in oklab, var(--color-magenta) 14%, transparent);
    pointer-events: none;
  }

  /* Only useful to who writes with the keyboard. */
  .cursor {
    display: none;
    position: absolute;
    outline: 2px solid var(--color-violet-bright);
    outline-offset: -1px;
    pointer-events: none;
  }

  .roll:focus-visible .cursor {
    display: block;
  }

  .playhead {
    position: absolute;
    inset-block: 0;
    width: 1px;
    z-index: 2;
    background: var(--color-ink);
    pointer-events: none;
  }

  .hint {
    position: sticky;
    bottom: 0.75rem;
    width: fit-content;
    margin: -2.5rem auto 0;
    padding: 0.25rem 0.75rem;
    border-radius: var(--radius-control);
    background: var(--color-panel);
    color: var(--color-muted);
    pointer-events: none;
  }
</style>
