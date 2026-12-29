<script lang="ts">
  import { studio } from "$lib/studio.svelte";
  import { formatLength } from "$lib/time";
  import type { Clip, Track } from "$lib/types";
  import Waveform from "./Waveform.svelte";

  interface Props {
    clip: Clip;
    track: Track;
    sampleRate: number;
    pixelsPerSample: number;
    /** Part of the timeline worth drawing, in pixels. */
    visibleFrom: number;
    visibleTo: number;
  }

  let { clip, track, sampleRate, pixelsPerSample, visibleFrom, visibleTo }: Props = $props();

  const left = $derived(clip.timelineStart * pixelsPerSample);
  const width = $derived(clip.length * pixelsPerSample);
  const from = $derived(Math.min(width, Math.max(0, visibleFrom - left)));
  const to = $derived(Math.max(0, Math.min(width, visibleTo - left)));
  const selected = $derived(studio.selectedClipId === clip.id);
  const fadeInWidth = $derived(clip.fadeIn * pixelsPerSample);
  const fadeOutWidth = $derived(clip.fadeOut * pixelsPerSample);
</script>

<button
  type="button"
  class={[
    "clip absolute inset-y-1.5 flex items-start overflow-clip rounded-clip text-left text-(--track)",
    { selected, muted: track.muted },
  ]}
  style:left={`${left}px`}
  style:width={`${width}px`}
  style:--track={`var(--color-track-${track.color})`}
  aria-pressed={selected}
  aria-label={`Clip de ${track.name}, ${formatLength(clip.length, sampleRate)}`}
  onclick={() => (studio.selectedClipId = clip.id)}
>
  <span class="absolute inset-x-0 top-5 bottom-1.5">
    {#if to > from}
      <Waveform {clip} {pixelsPerSample} {from} {to} />
    {/if}
  </span>
  <svg class="fade left-0" width={fadeInWidth} viewBox="0 0 1 1" preserveAspectRatio="none">
    <path d="M0 1 1 0" />
  </svg>
  <svg class="fade right-0" width={fadeOutWidth} viewBox="0 0 1 1" preserveAspectRatio="none">
    <path d="M0 0 1 1" />
  </svg>
  <span class="name sticky left-(--track-header-width) max-w-full truncate px-2 pt-1 text-label font-semibold">
    {track.name}
  </span>
</button>

<style>
  .clip {
    background: color-mix(in oklab, var(--track) 17%, var(--color-night));
    box-shadow: inset 0 0 0 1px color-mix(in oklab, var(--track) 38%, transparent);
    transition: background-color var(--duration-quick);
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
    background: color-mix(in oklab, var(--color-magenta) 20%, var(--color-night));
    box-shadow: inset 0 0 0 2px var(--color-magenta);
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
  }

  .fade path {
    vector-effect: non-scaling-stroke;
  }
</style>
