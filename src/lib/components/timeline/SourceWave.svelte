<!-- The wave of a recording, with the detail that the zoom needs. -->
<script lang="ts">
  import type { ComponentProps } from "svelte";
  import { getPeaks, levelFor } from "$lib/peaks";
  import Waveform from "$lib/components/timeline/Waveform.svelte";

  interface Props extends Omit<ComponentProps<typeof Waveform>, "peaks" | "samplesPerPeak"> {
    source: string;
    /** Whether its file could not be read. */
    missing?: boolean;
  }

  let { source, missing = $bindable(false), pixelsPerSample, ...rest }: Props = $props();

  const density = window.devicePixelRatio || 1;
  const level = $derived(levelFor(1 / (pixelsPerSample * density)));
  let loaded = $state.raw<{ peaks: Int16Array; level: number } | null>(null);

  $effect(() => {
    const wanted = level;
    let current = true;
    getPeaks(source, wanted).then(
      (peaks) => {
        if (!current) return;
        loaded = { peaks, level: wanted };
        missing = false;
      },
      () => {
        if (current) missing = true;
      },
    );
    return () => (current = false);
  });
</script>

{#if loaded && rest.to > rest.from}
  <Waveform peaks={loaded.peaks} samplesPerPeak={loaded.level} {pixelsPerSample} {...rest} />
{/if}
