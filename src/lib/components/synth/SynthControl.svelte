<!-- A slider with its name in sight. With `proportions`, equal distances mean
     equal proportions, as the ear hears times and frequencies. -->
<script lang="ts">
  import Slider from "$lib/components/ui/Slider.svelte";
  import { proportional } from "$lib/synth";

  interface Props {
    name: string;
    hint: string;
    value: number;
    min: number;
    max: number;
    step?: number;
    proportions?: boolean;
    format: (value: number) => string;
    onslide: (value: number) => Promise<void>;
    /** Value of a double click. */
    resetTo: number;
  }

  let {
    name,
    hint,
    value,
    min,
    max,
    step = (max - min) / 100,
    proportions = false,
    format,
    onslide,
    resetTo,
  }: Props = $props();

  const scale = $derived(proportional(min, max));
</script>

<div class="min-w-0">
  <span class="block truncate text-label text-muted">{name}</span>
  {#if proportions}
    <Slider
      label={hint}
      min={0}
      max={1}
      step={0.005}
      value={scale.place(value)}
      resetTo={scale.place(resetTo)}
      format={(place) => format(scale.value(place))}
      onslide={(place) => onslide(scale.value(place))}
    />
  {:else}
    <Slider label={hint} {min} {max} {step} {value} {resetTo} {format} {onslide} />
  {/if}
</div>
