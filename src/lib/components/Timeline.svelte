<script lang="ts">
  import Layers from "@lucide/svelte/icons/layers";
  import FileMusic from "@lucide/svelte/icons/file-music";
  import Plus from "@lucide/svelte/icons/plus";
  import { studio } from "$lib/studio.svelte";
  import { gridSamples, gridStepFor } from "$lib/time";
  import type { Project } from "$lib/types";
  import ClipView from "./ClipView.svelte";
  import EmptyState from "./EmptyState.svelte";
  import IconButton from "./IconButton.svelte";
  import LiveClip from "./LiveClip.svelte";
  import Ruler from "./Ruler.svelte";
  import TextButton from "./TextButton.svelte";
  import TrackHeader from "./TrackHeader.svelte";

  let { project }: { project: Project } = $props();

  /** Free space after the last clip, in seconds. */
  const TAIL_SECONDS = 20;
  /** Waves are drawn in blocks this wide, so scrolling rarely redraws. */
  const DRAW_BLOCK = 600;

  let scroller: HTMLDivElement;
  let headerWidth = $state(0);
  let viewportWidth = $state(0);
  let scrollLeft = $state(0);

  const sampleRate = $derived(project.sampleRate);
  const pixelsPerSample = $derived(studio.pixelsPerSecond / sampleRate);
  const laneWidth = $derived(
    Math.max(
      viewportWidth - headerWidth,
      studio.length * pixelsPerSample + TAIL_SECONDS * studio.pixelsPerSecond,
    ),
  );

  const block = $derived(Math.floor(scrollLeft / DRAW_BLOCK));
  const visibleFrom = $derived((block - 1) * DRAW_BLOCK);
  const visibleTo = $derived((block + 2) * DRAW_BLOCK + viewportWidth);

  const step = $derived(gridStepFor(studio.pixelsPerSecond));
  const marks = $derived.by(() => {
    const spacing = step.seconds * studio.pixelsPerSecond;
    const first = Math.max(0, Math.floor(visibleFrom / spacing));
    const last = Math.ceil(Math.min(laneWidth, visibleTo) / spacing);
    return Array.from({ length: last - first }, (_, index) => (first + index) * step.seconds);
  });

  // When the zoom changes, the point under the pointer (or the center of the
  // screen) stays where it was.
  let zoomAnchor: number | null = null;
  let previousZoom = studio.pixelsPerSecond;

  $effect(() => {
    const zoom = studio.pixelsPerSecond;
    if (zoom === previousZoom) return;
    const anchor = zoomAnchor ?? (viewportWidth - headerWidth) / 2;
    const target = ((scroller.scrollLeft + anchor) * zoom) / previousZoom - anchor;
    previousZoom = zoom;
    zoomAnchor = null;
    scroller.scrollLeft = target;
    scrollLeft = scroller.scrollLeft;
  });

  // The view follows the playhead by pages while something sounds.
  $effect(() => {
    if (!studio.isSounding) return;
    const x = studio.cursor * pixelsPerSample;
    const visible = viewportWidth - headerWidth;
    if (x < scroller.scrollLeft || x > scroller.scrollLeft + visible - 24) {
      scroller.scrollLeft = x - visible * 0.1;
    }
  });

  const addTrack = () => studio.edit({ type: "addTrack" });

  function onwheel(event: WheelEvent) {
    if (!event.ctrlKey) return;
    event.preventDefault();
    const pointer = event.clientX - scroller.getBoundingClientRect().left - headerWidth;
    zoomAnchor = Math.max(0, pointer);
    studio.zoomTo(studio.pixelsPerSecond * Math.exp(-event.deltaY * 0.002));
  }

  function clearSelection(event: PointerEvent) {
    const target = event.target as Element;
    if (target.closest(".lane") || target === event.currentTarget) studio.selectedClipId = null;
  }
</script>

<div
  bind:this={scroller}
  bind:clientWidth={viewportWidth}
  class="timeline relative min-h-0 flex-1 overflow-auto"
  onscroll={() => (scrollLeft = scroller.scrollLeft)}
  {onwheel}
>
  <div
    class="sticky top-0 z-20 flex h-(--ruler-height) border-b border-line bg-panel"
    style:width={`${headerWidth + laneWidth}px`}
  >
    <div
      bind:offsetWidth={headerWidth}
      class="sticky left-0 z-10 flex w-(--track-header-width) shrink-0 items-center justify-between border-r border-line bg-panel pr-3 pl-4"
    >
      <span class="font-semibold text-muted">Pistas</span>
      <div class="flex">
        <IconButton
          label="Importar audio en pistas nuevas"
          disabled={studio.isRecording || studio.busy !== ""}
          onclick={() => studio.importAudio()}
        >
          <FileMusic size={17} />
        </IconButton>
        <IconButton label="Agregar pista" disabled={studio.isRecording} onclick={addTrack}>
          <Plus size={18} />
        </IconButton>
      </div>
    </div>
    <div class="relative flex-1">
      <Ruler {sampleRate} {pixelsPerSample} {step} {marks} />
      <div
        class={["playhead-cap", { recording: studio.isRecording }]}
        style:transform={`translateX(${studio.cursor * pixelsPerSample}px)`}
      ></div>
    </div>
  </div>

  {#if project.tracks.length === 0}
    <div class="body sticky left-0 flex" style:width={`${viewportWidth}px`}>
      <EmptyState
        title="Tu primera capa empieza aquí"
        text="Graba con el micrófono o importa un audio. Después podrás sumar otra capa mientras escuchas la primera."
      >
        {#snippet icon()}<Layers size={36} strokeWidth={1.5} />{/snippet}
        <TextButton primary onclick={addTrack}><Plus size={17} /> Agregar pista</TextButton>
        <TextButton onclick={() => studio.importAudio()}>
          <FileMusic size={17} /> Importar audio
        </TextButton>
      </EmptyState>
    </div>
  {:else}
    <!-- Clicking the empty space only clears the selection; Escape does the same. -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="body relative"
      style:width={`${headerWidth + laneWidth}px`}
      onpointerdown={clearSelection}
    >
      {#each project.tracks as track, index (track.id)}
        <div class="flex">
          <div class="sticky left-0 z-10 w-(--track-header-width) shrink-0 border-r border-line">
            <TrackHeader {track} {index} count={project.tracks.length} />
          </div>
          <div
            class={[
              "lane relative h-(--track-height) flex-1 border-b border-line",
              { recording: studio.isRecording && studio.armedTrack === track.id },
            ]}
            data-track={track.id}
          >
            {#if studio.showGrid}
              {#each marks as seconds (seconds)}
                <span
                  class="absolute inset-y-0 border-l border-line"
                  style:left={`${seconds * studio.pixelsPerSecond}px`}
                ></span>
              {/each}
            {/if}
            <!-- Short clips go last, on top, so none is ever hidden by another. -->
            {#each track.clips.toSorted((a, b) => b.length - a.length) as clip (clip.id)}
              <ClipView
                {clip}
                {track}
                trackIndex={index}
                {project}
                {pixelsPerSample}
                gridSamples={gridSamples(step, sampleRate)}
                {visibleFrom}
                {visibleTo}
              />
            {/each}
            {#if studio.take?.track === track.id}
              <LiveClip take={studio.take} {pixelsPerSample} {visibleFrom} {visibleTo} />
            {/if}
          </div>
        </div>
      {/each}
      <div
        class={["playhead", { recording: studio.isRecording }]}
        style:left={`${headerWidth}px`}
        style:transform={`translateX(${studio.cursor * pixelsPerSample}px)`}
      ></div>
    </div>
  {/if}
</div>

<style>
  /* At least as tall as the screen, so the playhead reaches the bottom. */
  .body {
    min-height: calc(100% - var(--ruler-height));
  }

  .lane.recording {
    background: var(--color-rec-dim);
  }

  .playhead,
  .playhead-cap {
    position: absolute;
    pointer-events: none;
    background: var(--color-cream);
  }

  .playhead {
    top: 0;
    bottom: 0;
    width: 1px;
  }

  /* A slender drop that ends in the line, like the bird's beak. */
  .playhead-cap {
    bottom: 0;
    left: -5px;
    width: 11px;
    height: 16px;
    clip-path: polygon(0 0, 100% 0, 100% 35%, 55% 100%, 45% 100%, 0 35%);
  }

  .playhead.recording,
  .playhead-cap.recording {
    background: var(--color-rec);
  }
</style>
