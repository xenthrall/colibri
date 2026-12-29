<script lang="ts">
  import { createMagnet, dragClip, editFor, visibleLength, type DragMode } from "$lib/dragging";
  import { getPeaks, levelFor } from "$lib/peaks";
  import { studio } from "$lib/studio.svelte";
  import { formatLength } from "$lib/time";
  import type { Clip, Fade, Project, Track } from "$lib/types";
  import Waveform from "./Waveform.svelte";

  interface Props {
    clip: Clip;
    track: Track;
    trackIndex: number;
    project: Project;
    pixelsPerSample: number;
    gridSamples: number;
    /** Part of the timeline worth drawing, in pixels. */
    visibleFrom: number;
    visibleTo: number;
  }

  let {
    clip: savedClip,
    track,
    trackIndex,
    project,
    pixelsPerSample,
    gridSamples,
    visibleFrom,
    visibleTo,
  }: Props = $props();

  interface Drag {
    mode: DragMode;
    x: number;
    y: number;
    scrollLeft: number;
    laneHeight: number;
    /** What is shown. `null` until the pointer really moves. */
    clip: Clip | null;
    rows: number;
  }

  /** Pointers tremble; less than this is a click, not a drag. */
  const DRAG_THRESHOLD = 3;

  let drag = $state.raw<Drag | null>(null);
  const clip = $derived(drag?.clip ?? savedClip);
  const rows = $derived(drag?.rows ?? 0);
  const targetTrack = $derived(project.tracks[trackIndex + rows] ?? track);

  const left = $derived(clip.timelineStart * pixelsPerSample);
  const width = $derived(clip.length * pixelsPerSample);
  const from = $derived(Math.min(width, Math.max(0, visibleFrom - left)));
  const to = $derived(Math.max(0, Math.min(width, visibleTo - left)));
  const selected = $derived(studio.selectedClipId === savedClip.id);
  const name = $derived(clip.source.replace(/\.wav$/, ""));

  const density = window.devicePixelRatio || 1;
  const level = $derived(levelFor(1 / (pixelsPerSample * density)));
  const source = $derived(savedClip.source);
  let loaded = $state.raw<{ peaks: Int16Array; level: number } | null>(null);
  let failed = $state(false);

  $effect(() => {
    const wanted = level;
    let current = true;
    getPeaks(source, wanted).then(
      (peaks) => {
        if (!current) return;
        loaded = { peaks, level: wanted };
        failed = false;
      },
      () => (failed = current),
    );
    return () => (current = false);
  });

  function startDrag(event: PointerEvent & { currentTarget: HTMLElement }, mode: DragMode) {
    if (event.button !== 0) return;
    event.stopPropagation();
    studio.selectedClipId = savedClip.id;
    if (studio.isRecording) return;

    const lane = event.currentTarget.closest<HTMLElement>(".lane");
    const scroller = event.currentTarget.closest<HTMLElement>(".timeline");
    event.currentTarget.setPointerCapture(event.pointerId);
    drag = {
      mode,
      x: event.clientX,
      y: event.clientY,
      scrollLeft: scroller?.scrollLeft ?? 0,
      laneHeight: lane?.offsetHeight ?? 1,
      clip: null,
      rows: 0,
    };
  }

  function moveDrag(event: PointerEvent & { currentTarget: HTMLElement }) {
    if (!drag) return;
    event.stopPropagation();
    const scroller = event.currentTarget.closest<HTMLElement>(".timeline");
    const dx = event.clientX - drag.x + (scroller?.scrollLeft ?? 0) - drag.scrollLeft;
    const dy = event.clientY - drag.y;
    if (!drag.clip && Math.hypot(dx, dy) < DRAG_THRESHOLD) return;

    const snap = studio.settings?.snap && !event.altKey;
    const magnet = snap
      ? createMagnet(project, savedClip.id, studio.cursor, gridSamples, pixelsPerSample)
      : null;
    const rows = drag.mode === "move" ? Math.round(dy / drag.laneHeight) : 0;
    drag = {
      ...drag,
      clip: dragClip(
        savedClip,
        drag.mode,
        dx / pixelsPerSample,
        studio.sourceLength(savedClip.source),
        magnet,
      ),
      rows: Math.max(-trackIndex, Math.min(project.tracks.length - 1 - trackIndex, rows)),
    };
  }

  /** The preview stays on screen until Rust answers, so nothing jumps. */
  async function endDrag(event: PointerEvent) {
    event.stopPropagation();
    const finished = drag;
    if (finished?.clip) await studio.edit(editFor(finished.mode, finished.clip, targetTrack.id));
    if (drag === finished) drag = null;
  }

  function fadeLine(fade: Fade): number {
    return fade.length > 0 ? 1 - fade.skipped / fade.length : 1;
  }
</script>

{#snippet handle(mode: DragMode, className: string, title: string, style: string)}
  <span
    class="handle {className}"
    {style}
    {title}
    role="presentation"
    onpointerdown={(event) => startDrag(event, mode)}
    onpointermove={moveDrag}
    onpointerup={endDrag}
    onpointercancel={() => (drag = null)}
  ></span>
{/snippet}

<div
  class={[
    "clip absolute inset-y-1.5 flex items-start overflow-clip rounded-clip text-left text-(--track)",
    { selected, muted: targetTrack.muted, dragging: drag?.clip },
  ]}
  style:left={`${left}px`}
  style:width={`${width}px`}
  style:transform={rows ? `translateY(${rows * (drag?.laneHeight ?? 0)}px)` : undefined}
  style:--track={`var(--color-track-${targetTrack.color})`}
  role="button"
  tabindex="0"
  aria-pressed={selected}
  aria-label={`${name}, en ${track.name}, ${formatLength(clip.length, project.sampleRate)}`}
  onfocus={() => (studio.selectedClipId = savedClip.id)}
  onpointerdown={(event) => startDrag(event, "move")}
  onpointermove={moveDrag}
  onpointerup={endDrag}
  onpointercancel={() => (drag = null)}
>
  <span class="absolute inset-x-0 top-5 bottom-1.5">
    {#if to > from && loaded}
      <Waveform
        peaks={loaded.peaks}
        samplesPerPeak={loaded.level}
        {clip}
        {pixelsPerSample}
        {from}
        {to}
      />
    {/if}
  </span>
  <svg
    class="fade left-0"
    width={visibleLength(clip.fadeIn) * pixelsPerSample}
    viewBox="0 0 1 1"
    preserveAspectRatio="none"
  >
    <path d={`M0 ${fadeLine(clip.fadeIn)} 1 0`} />
  </svg>
  <svg
    class="fade right-0"
    width={visibleLength(clip.fadeOut) * pixelsPerSample}
    viewBox="0 0 1 1"
    preserveAspectRatio="none"
  >
    <path d={`M0 0 1 ${fadeLine(clip.fadeOut)}`} />
  </svg>
  <span
    class="name pointer-events-none sticky left-(--track-header-width) max-w-full truncate px-2 pt-1 text-label font-semibold"
  >
    {failed ? `Falta el audio: ${name}` : name}
  </span>

  {@render handle("trimStart", "edge left-0", "Arrastra para recortar el inicio", "")}
  {@render handle("trimEnd", "edge right-0", "Arrastra para recortar el final", "")}
  {#if selected && width > 40}
    {@render handle(
      "fadeIn",
      "knob",
      "Arrastra para cambiar el fundido de entrada",
      `left: ${Math.min(width - 14, visibleLength(clip.fadeIn) * pixelsPerSample)}px`,
    )}
    {@render handle(
      "fadeOut",
      "knob",
      "Arrastra para cambiar el fundido de salida",
      `right: ${Math.min(width - 14, visibleLength(clip.fadeOut) * pixelsPerSample)}px`,
    )}
  {/if}
</div>

<style>
  .clip {
    background: color-mix(in oklab, var(--track) 17%, var(--color-night));
    box-shadow: inset 0 0 0 1px color-mix(in oklab, var(--track) 38%, transparent);
    transition: background-color var(--duration-quick);
    cursor: grab;
    touch-action: none;
  }

  .clip:hover {
    background: color-mix(in oklab, var(--track) 24%, var(--color-night));
  }

  .clip:focus-visible {
    outline-offset: 1px;
  }

  .muted {
    --track: var(--color-faint) !important;
    opacity: 0.6;
  }

  .selected {
    opacity: 1;
    z-index: 1;
    background: color-mix(in oklab, var(--color-magenta) 20%, var(--color-night));
    box-shadow: inset 0 0 0 2px var(--color-magenta);
  }

  .dragging {
    z-index: 5;
    opacity: 0.88;
    cursor: grabbing;
  }

  .selected .name {
    color: var(--color-cream);
  }

  .fade {
    position: absolute;
    top: 1.25rem;
    height: calc(100% - 1.25rem);
    fill: none;
    stroke: currentColor;
    opacity: 0.7;
    pointer-events: none;
  }

  .fade path {
    vector-effect: non-scaling-stroke;
  }

  .handle {
    position: absolute;
    touch-action: none;
  }

  /* At most a third of the clip, so short clips can still be moved. */
  .edge {
    top: 0;
    bottom: 0;
    width: min(9px, 33%);
    cursor: ew-resize;
  }

  .edge:hover,
  .selected .edge {
    background: linear-gradient(currentColor, currentColor) center / 2px 40% no-repeat;
  }

  .selected .edge {
    color: var(--color-magenta);
  }

  .knob {
    top: 1.25rem;
    width: 14px;
    height: 14px;
    border: 2px solid var(--color-magenta);
    border-radius: 50%;
    background: var(--color-cream);
    cursor: ew-resize;
  }
</style>
