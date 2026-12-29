<!-- The strip above the ruler. Drag the region to move it, its edges to resize
     it, or an empty place to mark a new one. -->
<script lang="ts">
  import { t } from "$lib/i18n/index.svelte";
  import { formatBar, TICKS_PER_STEP } from "$lib/music";
  import { studio } from "$lib/studio.svelte";
  import type { LoopRegion, Tempo } from "$lib/types";

  interface Props {
    region: LoopRegion;
    tempo: Tempo;
    pixelsPerTick: number;
    snapTicks: number;
  }

  let { region, tempo, pixelsPerTick, snapTicks }: Props = $props();

  type Mode = "new" | "move" | "start" | "end";
  let drag = $state.raw<{ mode: Mode; from: number; preview: LoopRegion | null } | null>(null);
  const shown = $derived(drag?.preview ?? region);

  let strip: HTMLDivElement;
  const tickAt = (event: PointerEvent) =>
    Math.max(0, (event.clientX - strip.getBoundingClientRect().left) / pixelsPerTick);

  function snap(tick: number, free = false): number {
    const step = free || !studio.settings?.snap ? 1 : snapTicks;
    return Math.max(0, Math.round(tick / step) * step);
  }

  function start(event: PointerEvent, mode: Mode) {
    if (event.button !== 0 || studio.isRecording) return;
    event.stopPropagation();
    strip.setPointerCapture(event.pointerId);
    drag = { mode, from: tickAt(event), preview: null };
  }

  function move(event: PointerEvent) {
    if (!drag) return;
    const tick = tickAt(event);
    if (!drag.preview && Math.abs(tick - drag.from) * pixelsPerTick < 3) return;
    drag = { ...drag, preview: preview(drag.mode, drag.from, tick, event.altKey) };
  }

  function preview(mode: Mode, from: number, tick: number, free: boolean): LoopRegion {
    const length = region.end - region.start;
    switch (mode) {
      case "new": {
        const [a, b] = [snap(from, free), snap(tick, free)];
        const start = Math.min(a, b);
        return { enabled: true, start, end: Math.max(a, b, start + TICKS_PER_STEP) };
      }
      case "move": {
        const start = snap(region.start + tick - from, free);
        return { ...region, start, end: start + length };
      }
      case "start":
        return { ...region, start: Math.min(snap(tick, free), region.end - TICKS_PER_STEP) };
      case "end":
        return { ...region, end: Math.max(snap(tick, free), region.start + TICKS_PER_STEP) };
    }
  }

  async function finish() {
    const finished = drag;
    if (finished?.preview) await studio.edit({ type: "setLoop", loop: finished.preview });
    else if (finished?.mode === "move") await studio.toggleLoop();
    if (drag === finished) drag = null;
  }

  /** Arrows move the focused part one step of the grid. */
  function onkeydown(event: KeyboardEvent, mode: Mode) {
    const step = { ArrowLeft: -snapTicks, ArrowRight: snapTicks }[event.key];
    if (mode === "move" && event.key === "Enter") void studio.toggleLoop();
    else if (!step || studio.isRecording) return;
    else {
      const from = mode === "end" ? region.end : region.start;
      void studio.edit({ type: "setLoop", loop: preview(mode, from, from + step, true) });
    }
    event.preventDefault();
    event.stopPropagation();
  }
</script>

<div
  bind:this={strip}
  class="absolute inset-x-0 top-0 z-1 h-2.5 touch-none"
  role="group"
  aria-label={t.timeline.loop}
  title={t.timeline.loopHint}
  onpointerdown={(event) => start(event, "new")}
  onpointermove={move}
  onpointerup={finish}
  onpointercancel={() => (drag = null)}
>
  <div
    class={["region", { enabled: shown.enabled }]}
    style:left={`${shown.start * pixelsPerTick}px`}
    style:width={`${(shown.end - shown.start) * pixelsPerTick}px`}
  >
    <button
      type="button"
      class="absolute inset-0 cursor-grab"
      title={t.timeline.loopRegionHint}
      aria-label={t.timeline.loopRange(formatBar(shown.start, tempo), formatBar(shown.end, tempo))}
      aria-pressed={shown.enabled}
      onpointerdown={(event) => start(event, "move")}
      onkeydown={(event) => onkeydown(event, "move")}
    ></button>
    {#each ["start", "end"] as const as edge (edge)}
      <span
        class={["edge", edge === "start" ? "left-0" : "right-0"]}
        role="slider"
        tabindex="0"
        aria-label={edge === "start" ? t.timeline.loopStart : t.timeline.loopEnd}
        aria-valuenow={shown[edge]}
        aria-valuetext={formatBar(shown[edge], tempo)}
        onpointerdown={(event) => start(event, edge)}
        onkeydown={(event) => onkeydown(event, edge)}
      ></span>
    {/each}
  </div>
</div>

<style>
  .region {
    position: absolute;
    inset-block: 2px 1px;
    border-radius: 4px;
    background: var(--color-control);
    opacity: 0.55;
  }

  .region:hover {
    opacity: 0.8;
  }

  .region.enabled {
    background: var(--color-violet);
    opacity: 1;
  }

  .edge {
    position: absolute;
    inset-block: 0;
    width: min(8px, 33%);
    border-radius: 4px;
    background: var(--color-on-violet);
    opacity: 0.55;
    cursor: ew-resize;
  }

  .edge:hover {
    opacity: 1;
  }
</style>
