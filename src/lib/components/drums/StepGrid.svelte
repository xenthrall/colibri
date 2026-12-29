<!-- One row per sound and one column per sixteenth. Click turns a step on or
     off and dragging paints. With the keyboard: arrows, Enter + or − and, for
     rolls, the numbers from 1 to 4. -->
<script lang="ts">
  import { t } from "$lib/i18n/index.svelte";
  import { DRUM_SOUNDS } from "$lib/drums";
  import { TICKS_PER_STEP } from "$lib/music";
  import { studio } from "$lib/studio.svelte";
  import type { DrumSound, Pattern, Step } from "$lib/types";

  interface Props {
    pattern: Pattern;
    steps: number;
    stepsPerBar: number;
    /** Intensity of the steps that are turned on. */
    brush: number;
    /** Hits of the steps that are turned on. */
    hits: number;
    isHeard: (sound: DrumSound) => boolean;
  }

  let { pattern, steps, stepsPerBar, brush, hits, isHeard }: Props = $props();

  const KEY_CHANGE = 10;
  let grid: HTMLDivElement;
  let focused = $state({ row: 0, step: 0 });
  /** Steps of the current stroke, shown before Rust knows about them. */
  let stroke = $state.raw<Map<string, Step> | null>(null);
  let painting: { velocity: number; row: number; step: number } | null = null;

  const key = (sound: DrumSound, step: number) => `${sound} ${step}`;
  const written = $derived.by(() => {
    const found = new Map<string, Step>();
    for (const note of pattern.notes) {
      const row = DRUM_SOUNDS.find(({ pitch }) => pitch === note.pitch);
      if (!row) continue;
      const step = Math.floor(note.start / TICKS_PER_STEP);
      const at = key(row.sound, step);
      const hits = (found.get(at)?.hits ?? 0) + 1;
      found.set(at, { sound: row.sound, step, velocity: note.velocity, hits });
    }
    return found;
  });
  const stepOf = (sound: DrumSound, step: number): Step =>
    stroke?.get(key(sound, step)) ??
    written.get(key(sound, step)) ?? { sound, step, velocity: 0, hits: 1 };

  const playing = $derived(
    studio.patternTick === null ? -1 : Math.floor(studio.patternTick / TICKS_PER_STEP),
  );
  // The focus could be left outside when the pattern gets shorter.
  const focusStep = $derived(Math.min(focused.step, steps - 1));

  function cellAt(x: number, y: number): { row: number; step: number } | null {
    const cell = grid.ownerDocument.elementFromPoint(x, y)?.closest<HTMLElement>("[data-step]");
    if (!cell || !grid.contains(cell)) return null;
    return { row: Number(cell.dataset.row), step: Number(cell.dataset.step) };
  }

  function paint(row: number, step: number, velocity: number) {
    const { sound } = DRUM_SOUNDS[row];
    stroke = new Map(stroke).set(key(sound, step), { sound, step, velocity, hits });
  }

  function onpointerdown(event: PointerEvent) {
    const cell = cellAt(event.clientX, event.clientY);
    if (event.button !== 0 || !cell || studio.isRecording) return;
    // The first step decides: the stroke turns on or erases. Shift always
    // paints, to change the intensity and the hits of what is already there.
    const isOn = stepOf(DRUM_SOUNDS[cell.row].sound, cell.step).velocity > 0;
    painting = { velocity: isOn && !event.shiftKey ? 0 : brush, ...cell };
    focused = cell;
    grid.setPointerCapture(event.pointerId);
    paint(cell.row, cell.step, painting.velocity);
  }

  function onpointermove(event: PointerEvent) {
    const cell = painting && cellAt(event.clientX, event.clientY);
    if (!painting || !cell) return;
    if (cell.row === painting.row && cell.step === painting.step) return;
    // A quick movement skips cells; the ones in between are painted too.
    const [from, to] = [painting.step, cell.step];
    for (let step = Math.min(from, to); step <= Math.max(from, to); step++) {
      if (step !== from) paint(cell.row, step, painting.velocity);
    }
    paint(cell.row, cell.step, painting.velocity);
    painting = { ...painting, ...cell };
  }

  async function finish() {
    if (!painting || !stroke) return;
    painting = null;
    const finished = stroke;
    await studio.edit({ type: "setSteps", pattern: pattern.id, steps: [...finished.values()] });
    if (stroke === finished) stroke = null;
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const { row } = focused;
    const step = focusStep;
    const { sound } = DRUM_SOUNDS[row];
    const current = stepOf(sound, step);
    const { velocity } = current;
    const change = (changes: Partial<Step>) =>
      studio.edit({
        type: "setSteps",
        pattern: pattern.id,
        steps: [{ ...current, ...changes }],
      });

    switch (event.key) {
      case "ArrowLeft":
        focus(row, step - 1);
        break;
      case "ArrowRight":
        focus(row, step + 1);
        break;
      case "ArrowUp":
        focus(row - 1, step);
        break;
      case "ArrowDown":
        focus(row + 1, step);
        break;
      case "Home":
        focus(row, 0);
        break;
      case "End":
        focus(row, steps - 1);
        break;
      case "Enter":
        void change(velocity > 0 ? { velocity: 0 } : { velocity: brush, hits });
        break;
      case "+":
        void change({ velocity: Math.min(127, velocity + KEY_CHANGE) });
        break;
      case "-":
        if (velocity > 0) void change({ velocity: Math.max(1, velocity - KEY_CHANGE) });
        break;
      case "1":
      case "2":
      case "3":
      case "4":
        void change({ velocity: velocity || brush, hits: Number(event.key) });
        break;
      default:
        return;
    }
    event.preventDefault();
    event.stopPropagation();
  }

  function focus(row: number, step: number) {
    focused = {
      row: Math.max(0, Math.min(DRUM_SOUNDS.length - 1, row)),
      step: Math.max(0, Math.min(steps - 1, step)),
    };
    grid
      .querySelector<HTMLElement>(`[data-row="${focused.row}"][data-step="${focused.step}"]`)
      ?.focus();
  }
</script>

<div
  bind:this={grid}
  class="grid min-w-0 flex-1 touch-none grid-rows-(--rows) content-start gap-y-px overflow-x-auto pb-1"
  role="grid"
  tabindex="-1"
  aria-label={t.drums.stepsOf(pattern.name)}
  {onpointerdown}
  {onpointermove}
  onpointerup={finish}
  onpointercancel={() => {
    painting = null;
    stroke = null;
  }}
  {onkeydown}
  onfocusin={(event) => {
    const { row, step } = (event.target as HTMLElement).dataset;
    if (row && step) focused = { row: Number(row), step: Number(step) };
  }}
>
  {#each DRUM_SOUNDS as { sound }, row (sound)}
    {const name = $derived(t.drums.sounds[sound])}
    <div class={["flex", { unheard: !isHeard(sound) }]} role="row" aria-label={name}>
      {#each { length: steps }, step}
        {const { velocity, hits } = $derived(stepOf(sound, step))}
        <div
          class={[
            "cell",
            {
              on: velocity > 0,
              alternate: Math.floor(step / 4) % 2 === 1,
              group: step % 4 === 0 && step > 0,
              bar: step % stepsPerBar === 0 && step > 0,
              playing: step === playing,
            },
          ]}
          style:--level={velocity / 127}
          data-row={row}
          data-step={step}
          role="gridcell"
          tabindex={focused.row === row && focusStep === step ? 0 : -1}
          aria-selected={velocity > 0}
          aria-label={[
            t.drums.step(name, step + 1),
            ...(velocity ? [t.drums.stepDetail(velocity, hits)] : []),
          ].join(", ")}
          title={velocity ? t.drums.stepHint(velocity, hits) : undefined}
        >
          {#if velocity > 0 && hits > 1}
            {#each { length: hits }, hit (hit)}<span></span>{/each}
          {/if}
        </div>
      {/each}
    </div>
  {/each}
</div>

<style>
  .cell {
    display: flex;
    gap: 2px;
    padding: 4px 3px;
    flex: 1 0 1.375rem;
    max-width: 4rem;
    margin-right: 3px;
    border-radius: 5px;
    background: var(--color-raised);
    cursor: pointer;
  }

  /* One mark for each hit of a roll. */
  .cell span {
    flex: 1;
    border-radius: 2px;
    background: var(--color-canvas);
    opacity: 0.55;
    pointer-events: none;
  }

  .cell.alternate {
    background: var(--color-hover);
  }

  /* The groups of four are also separated by space, not only by tone. */
  .cell.group {
    margin-left: 7px;
  }

  .cell.bar {
    margin-left: 18px;
  }

  .cell:hover {
    box-shadow: inset 0 0 0 1px var(--color-control);
  }

  .cell:focus-visible {
    outline-offset: -2px;
  }

  .cell.on {
    background: color-mix(
      in oklab,
      var(--track) calc(22% + 78% * var(--level)),
      var(--color-canvas)
    );
  }

  .unheard .cell.on {
    --track: var(--color-faint);
  }

  .cell.playing {
    background: var(--color-control);
  }

  .cell.playing.on {
    background: color-mix(in oklab, var(--track) 45%, var(--color-ink));
    box-shadow: 0 0 10px color-mix(in oklab, var(--track) 70%, transparent);
  }
</style>
