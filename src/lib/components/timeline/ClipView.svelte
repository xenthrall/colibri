<script lang="ts">
  import { t } from "$lib/i18n/index.svelte";
  import { ClipDrag, limitRows } from "$lib/clip-drag.svelte";
  import { createMagnet, dragClip, editFor, visibleLength, type DragMode } from "$lib/dragging";
  import { getPeaks, levelFor } from "$lib/peaks";
  import { getSinging } from "$lib/singing";
  import { studio } from "$lib/studio.svelte";
  import { formatLength } from "$lib/time";
  import type { Clip, Fade, Project, Singing, Track } from "$lib/types";
  import SungNotes from "$lib/components/timeline/SungNotes.svelte";
  import Waveform from "$lib/components/timeline/Waveform.svelte";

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

  const drag = new ClipDrag<Clip>({
    select: () => (studio.selectedClipId = savedClip.id),
    canDrag: () => !studio.isRecording,
    preview: (mode, pixels, free) => {
      const magnet =
        studio.settings?.snap && !free
          ? createMagnet(project, savedClip.id, studio.cursor, gridSamples, pixelsPerSample)
          : null;
      const sourceLength = studio.sourceLength(savedClip.source);
      return dragClip(savedClip, mode, pixels / pixelsPerSample, sourceLength, magnet);
    },
    limitRows: (rows) => {
      const kinds = project.tracks.map((track) => track.content.type);
      return limitRows(kinds, trackIndex, rows);
    },
    commit: (mode, clip, rows) =>
      studio.edit(editFor(mode, clip, project.tracks[trackIndex + rows].id)),
  });

  const clip = $derived(drag.clip ?? savedClip);
  const targetTrack = $derived(project.tracks[trackIndex + drag.rows] ?? track);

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

  const tuned = $derived(track.content.type === "audio" && track.content.tuning.enabled);
  let singing = $state.raw<Singing | null>(null);

  $effect(() => {
    let current = true;
    if (!tuned) singing = null;
    else {
      getSinging(source, project.key).then(
        (found) => {
          if (current) singing = found;
        },
        // The wave is still there.
        () => {},
      );
    }
    return () => (current = false);
  });

  function fadeLine(fade: Fade): number {
    return fade.length > 0 ? 1 - fade.skipped / fade.length : 1;
  }
</script>

{#snippet handle(mode: DragMode, className: string, title: string, style: string)}
  <span
    class={className}
    {style}
    {title}
    role="presentation"
    onpointerdown={(event) => drag.start(event, mode)}
    onpointermove={(event) => drag.move(event)}
    onpointerup={(event) => drag.end(event)}
    onpointercancel={() => drag.cancel()}
  ></span>
{/snippet}

<div
  class={["clip", { selected, muted: targetTrack.muted, dragging: drag.clip }]}
  style:left={`${left}px`}
  style:width={`${width}px`}
  style:transform={drag.offsetY ? `translateY(${drag.offsetY}px)` : undefined}
  style:--track={`var(--color-track-${targetTrack.color})`}
  data-clip={savedClip.id}
  role="button"
  tabindex="0"
  aria-pressed={selected}
  aria-label={t.timeline.clipLabel(
    name,
    track.name,
    formatLength(clip.length, project.sampleRate),
  )}
  onfocus={() => (studio.selectedClipId = savedClip.id)}
  onpointerdown={(event) => drag.start(event, "move")}
  onpointermove={(event) => drag.move(event)}
  onpointerup={(event) => drag.end(event)}
  onpointercancel={() => drag.cancel()}
>
  <span class="clip-content inset-x-0">
    {#if to > from && loaded}
      <span class={{ "opacity-30": singing }}>
        <Waveform
          peaks={loaded.peaks}
          samplesPerPeak={loaded.level}
          {clip}
          {pixelsPerSample}
          {from}
          {to}
        />
      </span>
    {/if}
    {#if to > from && singing?.notes.length}
      <SungNotes {singing} {clip} {pixelsPerSample} {from} {to} />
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
  <span class="clip-name">
    {failed ? t.timeline.missingAudio(name) : name}
  </span>

  {@render handle("trimStart", "clip-edge left-0", t.timeline.trimStart, "")}
  {@render handle("trimEnd", "clip-edge right-0", t.timeline.trimEnd, "")}
  {#if selected && width > 40}
    {@render handle(
      "fadeIn",
      "knob",
      t.timeline.dragFadeIn,
      `left: ${Math.min(width - 14, visibleLength(clip.fadeIn) * pixelsPerSample)}px`,
    )}
    {@render handle(
      "fadeOut",
      "knob",
      t.timeline.dragFadeOut,
      `right: ${Math.min(width - 14, visibleLength(clip.fadeOut) * pixelsPerSample)}px`,
    )}
  {/if}
</div>

<style>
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

  .knob {
    position: absolute;
    top: 1.25rem;
    width: 14px;
    height: 14px;
    border: 2px solid var(--color-magenta);
    border-radius: 50%;
    background: var(--color-ink);
    cursor: ew-resize;
    touch-action: none;
  }
</style>
