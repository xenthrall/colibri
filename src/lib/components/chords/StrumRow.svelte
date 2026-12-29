<!-- One bar of the right hand, which repeats in every bar. A click writes the
     chosen stroke, or erases it if it was already there. -->
<script lang="ts">
  import { t } from "$lib/i18n/index.svelte";
  import { TICKS_PER_STEP } from "$lib/music";
  import { STROKES } from "$lib/strumming";
  import { studio } from "$lib/studio.svelte";
  import type { Stroke } from "$lib/types";

  interface Props {
    /** One for each step of the bar. */
    strokes: Stroke[];
    /** What a click writes. */
    brush: Exclude<Stroke, "rest">;
    onwrite: (step: number, stroke: Stroke) => void;
  }

  let { strokes, brush, onwrite }: Props = $props();

  let row: HTMLDivElement;
  let wanted = $state(0);
  // The focus could be left outside when the bar gets shorter.
  const focused = $derived(Math.min(wanted, strokes.length - 1));
  const playing = $derived(
    studio.patternTick === null
      ? -1
      : Math.floor(studio.patternTick / TICKS_PER_STEP) % strokes.length,
  );

  function onkeydown(event: KeyboardEvent) {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const last = strokes.length - 1;
    const next = {
      ArrowLeft: focused - 1,
      ArrowRight: focused + 1,
      Home: 0,
      End: last,
    }[event.key];
    if (next !== undefined) {
      wanted = Math.max(0, Math.min(last, next));
      row.querySelector<HTMLElement>(`[data-step="${wanted}"]`)?.focus();
    } else if (event.key === "Delete" || event.key === "Backspace") onwrite(focused, "rest");
    else return;
    event.preventDefault();
    event.stopPropagation();
  }
</script>

<div
  bind:this={row}
  class="flex shrink-0"
  role="toolbar"
  tabindex="-1"
  aria-label={t.chords.strumming}
  {onkeydown}
>
  {#each strokes as stroke, step (step)}
    {const known = $derived(stroke === "rest" ? null : stroke)}
    <button
      type="button"
      class={["step", { on: known, group: step % 4 === 0 && step > 0, playing: step === playing }]}
      data-step={step}
      tabindex={step === focused ? 0 : -1}
      aria-label={t.chords.step(step + 1, known ? t.chords.strokes[known] : undefined)}
      title={known
        ? `${t.chords.strokes[known]}. ${t.chords.strokeHints[known]}`
        : t.chords.writeStroke(t.chords.strokes[brush])}
      onfocus={() => (wanted = step)}
      onclick={() => onwrite(step, stroke === brush ? "rest" : brush)}>{known ? STROKES[known] : ""}</button
    >
  {/each}
</div>

<style>
  .step {
    flex: 1 1 0;
    min-width: 0;
    max-width: 4rem;
    height: 2.25rem;
    margin-right: 3px;
    border-radius: 5px;
    background: var(--color-raised);
    font-size: 1rem;
    font-weight: 600;
  }

  .step.group {
    margin-left: 7px;
  }

  .step:hover {
    box-shadow: inset 0 0 0 1px var(--color-control);
  }

  .step:focus-visible {
    outline-offset: -2px;
  }

  .step.on {
    background: var(--track);
    color: var(--color-on-track);
  }

  .step.playing {
    background: var(--color-control);
  }

  .step.playing.on {
    background: color-mix(in oklab, var(--track) 60%, var(--color-ink));
  }
</style>
