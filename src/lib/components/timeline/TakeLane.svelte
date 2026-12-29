<!-- One take of a track: a click or a drag over it chooses what is heard. -->
<script lang="ts">
  import SourceWave from "$lib/components/timeline/SourceWave.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import { heardParts, partAt, type Part } from "$lib/takes";
  import type { Clip, KeptTake } from "$lib/types";

  interface Props {
    take: KeptTake;
    track: number;
    clips: Clip[];
    pixelsPerSample: number;
    /** Part of the timeline worth drawing, in pixels. */
    visibleFrom: number;
    visibleTo: number;
  }

  let { take, track, clips, pixelsPerSample, visibleFrom, visibleTo }: Props = $props();

  const NO_FADE = { length: 0, skipped: 0 };
  /** Pointers tremble; less than this is a click, not a drag. */
  const DRAG_THRESHOLD = 3;

  let pressed: number | null = null;
  /** What is being chosen. It stays on screen until Rust answers. */
  let chosen = $state.raw<Part | null>(null);

  const heard = $derived(heardParts(take, clips));
  const left = $derived(take.timelineStart * pixelsPerSample);
  const width = $derived(take.length * pixelsPerSample);

  /** What is on screen of a piece of the timeline, from its left edge. */
  function visible({ timelineStart, length }: { timelineStart: number; length: number }) {
    const start = timelineStart * pixelsPerSample;
    const width = length * pixelsPerSample;
    return {
      from: Math.min(width, Math.max(0, visibleFrom - start)),
      to: Math.max(0, Math.min(width, visibleTo - start)),
    };
  }

  function placeOf(event: PointerEvent & { currentTarget: HTMLElement }): number {
    const x = event.clientX - event.currentTarget.getBoundingClientRect().left;
    const inTake = Math.max(0, Math.min(take.length, x / pixelsPerSample));
    return Math.round(take.timelineStart + inTake);
  }

  function onpointerdown(event: PointerEvent & { currentTarget: HTMLElement }) {
    if (event.button !== 0 || studio.isRecording) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    pressed = placeOf(event);
  }

  function onpointermove(event: PointerEvent & { currentTarget: HTMLElement }) {
    if (pressed === null) return;
    const at = placeOf(event);
    if (!chosen && Math.abs(at - pressed) * pixelsPerSample < DRAG_THRESHOLD) return;
    chosen = { from: Math.min(at, pressed), to: Math.max(at, pressed) };
  }

  async function onpointerup() {
    if (pressed === null) return;
    const at = pressed;
    pressed = null;
    if (chosen) await use(chosen);
    else await usePartAt(at);
    chosen = null;
  }

  function cancel() {
    pressed = null;
    chosen = null;
  }

  const use = ({ from, to }: Part) => studio.edit({ type: "useTake", track, take: take.id, from, to });

  async function usePartAt(at: number) {
    const isHeard = ({ timelineStart, length }: Clip) =>
      at >= timelineStart && at < timelineStart + length;
    if (!heard.some(isHeard)) await use(partAt(at, take, clips));
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape") cancel();
    if (event.key !== "Enter" || studio.isRecording) return;
    event.preventDefault();
    event.stopPropagation();
    void usePartAt(studio.cursor);
  }
</script>

<div
  class="take"
  style:left={`${left}px`}
  style:width={`${width}px`}
  role="button"
  tabindex="0"
  title={t.takes.hint}
  aria-label={t.takes.label(take.id)}
  aria-disabled={studio.isRecording}
  {onpointerdown}
  {onpointermove}
  {onpointerup}
  onpointercancel={cancel}
  {onkeydown}
>
  <span class="absolute inset-0 text-faint opacity-60">
    <SourceWave
      source={take.source}
      clip={{ ...take, fadeIn: NO_FADE, fadeOut: NO_FADE }}
      {pixelsPerSample}
      {...visible(take)}
    />
  </span>
  {#each heard as clip (clip.id)}
    <span
      class="heard"
      style:left={`${(clip.timelineStart - take.timelineStart) * pixelsPerSample}px`}
      style:width={`${clip.length * pixelsPerSample}px`}
    >
      <SourceWave source={take.source} {clip} {pixelsPerSample} {...visible(clip)} />
    </span>
  {/each}
  {#if chosen}
    <span
      class="absolute inset-y-0 rounded-clip bg-magenta/25 ring-2 ring-magenta ring-inset"
      style:left={`${(chosen.from - take.timelineStart) * pixelsPerSample}px`}
      style:width={`${(chosen.to - chosen.from) * pixelsPerSample}px`}
    ></span>
  {/if}
</div>

<style>
  .take {
    position: absolute;
    inset-block: 0.125rem;
    overflow: clip;
    border-radius: var(--radius-clip);
    box-shadow: inset 0 0 0 1px var(--color-line);
    cursor: pointer;
    touch-action: none;
  }

  .take:focus-visible {
    outline-offset: 1px;
  }

  .take:hover {
    background: var(--color-hover);
  }

  .heard {
    position: absolute;
    inset-block: 0;
    overflow: clip;
    border-radius: var(--radius-clip);
    color: var(--track);
    background: color-mix(in oklab, var(--track) 24%, var(--color-canvas));
    box-shadow: inset 0 0 0 1px color-mix(in oklab, var(--track) 50%, transparent);
  }
</style>
