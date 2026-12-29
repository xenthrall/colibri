<script lang="ts">
  import AudioLines from "@lucide/svelte/icons/audio-lines";
  import Drum from "@lucide/svelte/icons/drum";
  import Guitar from "@lucide/svelte/icons/guitar";
  import KeyboardMusic from "@lucide/svelte/icons/keyboard-music";
  import Layers from "@lucide/svelte/icons/layers";
  import FileMusic from "@lucide/svelte/icons/file-music";
  import Piano from "@lucide/svelte/icons/piano";
  import Plus from "@lucide/svelte/icons/plus";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import { createGrid } from "$lib/grid";
  import type { Project, Settings } from "$lib/types";
  import ClipMenu from "$lib/components/timeline/ClipMenu.svelte";
  import ClipView from "$lib/components/timeline/ClipView.svelte";
  import EmptyState from "$lib/components/ui/EmptyState.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import MenuItem from "$lib/components/ui/MenuItem.svelte";
  import Popover from "$lib/components/ui/Popover.svelte";
  import LoopRegion from "$lib/components/timeline/LoopRegion.svelte";
  import PatternClipView from "$lib/components/timeline/PatternClipView.svelte";
  import LiveClip from "$lib/components/timeline/LiveClip.svelte";
  import TakeRows from "$lib/components/timeline/TakeRows.svelte";
  import Ruler from "$lib/components/timeline/Ruler.svelte";
  import TextButton from "$lib/components/ui/TextButton.svelte";
  import TrackHeader from "$lib/components/timeline/TrackHeader.svelte";

  let { project, settings }: { project: Project; settings: Settings } = $props();

  /** Free space after the last clip, in seconds. */
  const TAIL_SECONDS = 20;
  /** Waves are drawn in blocks this wide, so scrolling rarely redraws. */
  const DRAW_BLOCK = 600;

  let scroller: HTMLDivElement;
  let menu: ClipMenu;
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

  const pixelsPerTick = $derived(studio.samplesPerTick * pixelsPerSample);
  const grid = $derived(createGrid(project, settings, studio.pixelsPerSecond));
  const marks = $derived(grid.marks(visibleFrom, Math.min(laneWidth, visibleTo)));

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
    if (!studio.isSounding || studio.patternStatus) return;
    const x = studio.cursor * pixelsPerSample;
    const visible = viewportWidth - headerWidth;
    if (x < scroller.scrollLeft || x > scroller.scrollLeft + visible - 24) {
      scroller.scrollLeft = x - visible * 0.1;
    }
  });


  // The editor of patterns takes part of the screen; its track must stay in sight.
  const openTrack = $derived(studio.editor?.track.id);
  $effect(() => {
    if (openTrack === undefined) return;
    const lane = scroller.querySelector(`[data-track="${openTrack}"]`);
    requestAnimationFrame(() => {
      if (!lane) return;
      const bottom = scroller.getBoundingClientRect().top + scroller.clientHeight;
      scroller.scrollTop += Math.max(0, lane.getBoundingClientRect().bottom - bottom);
    });
  });

  /** Double click on an empty place of an instrument track. */
  function placePattern(event: MouseEvent & { currentTarget: HTMLElement }, track: number) {
    if (studio.isRecording) return;
    const x = event.clientX - event.currentTarget.getBoundingClientRect().left;
    if (studio.editor?.track.id !== track) studio.openEditor(track);
    void studio.placePattern(x / pixelsPerTick);
  }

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
  data-track-size={settings.trackSize}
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
      <span class="font-semibold text-muted">{t.timeline.tracks}</span>
      <div class="flex">
        <IconButton
          label={t.timeline.importNew}
          disabled={studio.isRecording || studio.busy !== ""}
          onclick={() => studio.importAudio()}
        >
          <FileMusic size={17} />
        </IconButton>
        <Popover label={t.timeline.addTrack}>
          {#snippet trigger()}<Plus size={18} />{/snippet}
          {#snippet children(close)}
            <MenuItem
              disabled={studio.isRecording}
              onclick={() => {
                close();
                void studio.addTrack();
              }}><AudioLines size={16} /> {t.timeline.audioTrack}</MenuItem
            >
            <MenuItem
              disabled={studio.isRecording}
              onclick={() => {
                close();
                void studio.addInstrument("drums");
              }}><Drum size={16} /> {t.timeline.drumMachine}</MenuItem
            >
            <MenuItem
              disabled={studio.isRecording}
              onclick={() => {
                close();
                void studio.addInstrument("piano");
              }}><Piano size={16} /> {t.timeline.piano}</MenuItem
            >
            <MenuItem
              disabled={studio.isRecording}
              onclick={() => {
                close();
                void studio.addInstrument("chords");
              }}><Guitar size={16} /> {t.timeline.guitarChords}</MenuItem
            >
            <MenuItem
              disabled={studio.isRecording}
              onclick={() => {
                close();
                void studio.addInstrument("guitar");
              }}><Guitar size={16} /> {t.timeline.guitarMelody}</MenuItem
            >
            <MenuItem
              disabled={studio.isRecording}
              onclick={() => {
                close();
                void studio.addInstrument("synth");
              }}><KeyboardMusic size={16} /> {t.timeline.synth}</MenuItem
            >
          {/snippet}
        </Popover>
      </div>
    </div>
    <div class="relative flex-1">
      <Ruler {sampleRate} {pixelsPerSample} {marks} jump={Math.round(grid.snapSamples)} />
      <LoopRegion
        region={project.loop}
        tempo={project.tempo}
        {pixelsPerTick}
        snapTicks={grid.snapTicks}
      />
      <div
        class={["playhead-cap", { recording: studio.isRecording }]}
        style:transform={`translateX(${studio.cursor * pixelsPerSample}px)`}
      ></div>
    </div>
  </div>

  {#if project.tracks.length === 0}
    <div class="body sticky left-0 flex" style:width={`${viewportWidth}px`}>
      <EmptyState
        title={t.timeline.emptyTitle}
        text={t.timeline.emptyText}
      >
        {#snippet icon()}<Layers size={36} strokeWidth={1.5} />{/snippet}
        <TextButton primary onclick={studio.addTrack}><Plus size={17} /> {t.timeline.addTrack}</TextButton>
        <TextButton onclick={() => studio.addInstrument("drums")}>
          <Drum size={17} /> {t.timeline.drumMachine}
        </TextButton>
        <TextButton onclick={() => studio.addInstrument("piano")}>
          <Piano size={17} /> {t.timeline.piano}
        </TextButton>
        <TextButton onclick={() => studio.addInstrument("chords")}>
          <Guitar size={17} /> {t.timeline.guitar}
        </TextButton>
        <TextButton onclick={() => studio.addInstrument("synth")}>
          <KeyboardMusic size={17} /> {t.timeline.synth}
        </TextButton>
        <TextButton onclick={() => studio.importAudio()}>
          <FileMusic size={17} /> {t.timeline.importAudio}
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
      oncontextmenu={(event) => {
        event.preventDefault();
        menu.show(event);
      }}
    >
      {#each project.tracks as track, index (track.id)}
        <div class="flex">
          <div class="sticky left-0 z-10 w-(--track-header-width) shrink-0 border-r border-line">
            <TrackHeader {track} {index} count={project.tracks.length} size={settings.trackSize} />
          </div>
          <!-- The same can be done from the editor's own button. -->
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class={[
              "lane relative h-(--track-height) flex-1 border-b border-line",
              { recording: studio.isRecording && studio.armedTrack === track.id },
            ]}
            data-track={track.id}
            ondblclick={track.content.type === "instrument"
              ? (event) => placePattern(event, track.id)
              : undefined}
          >
            {#if studio.showGrid}
              {#each marks as mark (mark.x)}
                <span
                  class="pointer-events-none absolute inset-y-0 border-l border-line"
                  style:left={`${mark.x}px`}
                  style:opacity={mark.label ? 0.8 : 0.35}
                ></span>
              {/each}
            {/if}
            <!-- Short clips go last, on top, so none is ever hidden by another. -->
            {#if track.content.type === "audio"}
              {#each track.content.clips.toSorted((a, b) => b.length - a.length) as clip (clip.id)}
                <ClipView
                  {clip}
                  {track}
                  trackIndex={index}
                  {project}
                  {pixelsPerSample}
                  gridSamples={grid.snapSamples}
                  {visibleFrom}
                  {visibleTo}
                />
              {/each}
            {:else}
              {#each track.content.clips.toSorted((a, b) => b.length - a.length) as clip (clip.id)}
                {const pattern = $derived(project.patterns.find(({ id }) => id === clip.pattern))}
                {#if pattern}
                  <PatternClipView
                    {clip}
                    {pattern}
                    {track}
                    trackIndex={index}
                    {project}
                    {pixelsPerTick}
                    snapTicks={grid.snapTicks}
                    {visibleFrom}
                    {visibleTo}
                  />
                {/if}
              {/each}
            {/if}
            {#if studio.take?.track === track.id}
              <LiveClip take={studio.take} {pixelsPerSample} {visibleFrom} {visibleTo} />
            {/if}
          </div>
        </div>
        {#if track.content.type === "audio" && studio.openTakes.includes(track.id)}
          <TakeRows
            {track}
            takes={track.content.takes}
            clips={track.content.clips}
            {pixelsPerSample}
            {visibleFrom}
            {visibleTo}
          />
        {/if}
      {/each}
      <div
        class={["playhead", { recording: studio.isRecording }]}
        style:left={`${headerWidth}px`}
        style:transform={`translateX(${studio.cursor * pixelsPerSample}px)`}
      ></div>
    </div>
  {/if}
</div>
<ClipMenu bind:this={menu} />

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
    background: var(--color-ink);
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
