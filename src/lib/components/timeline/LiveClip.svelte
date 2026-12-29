<!-- The clip that is being recorded right now. -->
<script lang="ts">
  import { studio } from "$lib/studio.svelte";
  import type { LiveTake } from "$lib/types";
  import Waveform from "$lib/components/timeline/Waveform.svelte";

  interface Props {
    take: LiveTake;
    pixelsPerSample: number;
    visibleFrom: number;
    visibleTo: number;
  }

  let { take, pixelsPerSample, visibleFrom, visibleTo }: Props = $props();

  const NO_FADE = { length: 0, skipped: 0 };
  const left = $derived(take.timelineStart * pixelsPerSample);
  const width = $derived(take.length * pixelsPerSample);
  const from = $derived(Math.min(width, Math.max(0, visibleFrom - left)));
  const to = $derived(Math.max(0, Math.min(width, visibleTo - left)));
</script>

<div
  class="absolute inset-y-1.5 overflow-clip rounded-clip bg-rec-dim text-rec ring-1 ring-rec ring-inset"
  style:left={`${left}px`}
  style:width={`${width}px`}
>
  <div class="absolute inset-x-0 top-5 bottom-1.5">
    {#if to > from}
      <Waveform
        peaks={studio.livePeaks}
        samplesPerPeak={take.samplesPerPeak}
        clip={{
          sourceStart: take.sourceStart,
          length: take.length,
          fadeIn: NO_FADE,
          fadeOut: NO_FADE,
        }}
        {pixelsPerSample}
        {from}
        {to}
      />
    {/if}
  </div>
</div>
