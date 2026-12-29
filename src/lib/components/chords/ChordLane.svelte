<!-- The chords along the pattern. Each beat is a place where one can begin.
     With the keyboard: arrows to move and Delete to remove. -->
<script lang="ts">
  import { t } from "$lib/i18n/index.svelte";
  import { ticksPerBeat, ticksPerBar } from "$lib/music";
  import { chordLabel, chordTitle } from "$lib/strumming";
  import { studio } from "$lib/studio.svelte";
  import type { PlacedChord, Tempo } from "$lib/types";

  interface Props {
    chords: PlacedChord[];
    length: number;
    tempo: Tempo;
    /** Where the next chord goes, in ticks. */
    cursor: number;
    onmove: (tick: number) => void;
    onremove: () => void;
  }

  let { chords, length, tempo, cursor, onmove, onremove }: Props = $props();

  let lane: HTMLDivElement;
  const beat = $derived(ticksPerBeat(tempo));
  const bar = $derived(ticksPerBar(tempo));
  const beats = $derived(Math.round(length / beat));
  const visible = $derived(chords.filter(({ start }) => start < length));
  const blocks = $derived(
    visible.map((placed, index) => ({
      ...placed,
      end: visible[index + 1]?.start ?? length,
    })),
  );
  const at = (tick: number) => blocks.find(({ start, end }) => tick >= start && tick < end);
  const percent = (ticks: number) => `${(100 * ticks) / length}%`;

  function onkeydown(event: KeyboardEvent) {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const move = { ArrowLeft: -beat, ArrowRight: beat, ArrowUp: -bar, ArrowDown: bar }[event.key];
    if (move) focus(cursor + move);
    else if (event.key === "Home") focus(0);
    else if (event.key === "End") focus(length - beat);
    else if (event.key === "Delete" || event.key === "Backspace") onremove();
    else return;
    event.preventDefault();
    event.stopPropagation();
  }

  function focus(tick: number) {
    const place = Math.max(0, Math.min(length - beat, tick));
    onmove(place);
    lane.querySelector<HTMLElement>(`[data-beat="${Math.round(place / beat)}"]`)?.focus();
  }
</script>

<div
  bind:this={lane}
  class="lane"
  role="toolbar"
  tabindex="-1"
  aria-label={t.chords.lane}
  {onkeydown}
>
  {#each { length: beats }, index}
    {const tick = $derived(index * beat)}
    {const sounding = $derived(at(tick))}
    <button
      type="button"
      class={["beat", { bar: tick % bar === 0, chosen: tick === cursor }]}
      data-beat={index}
      tabindex={tick === cursor ? 0 : -1}
      aria-pressed={tick === cursor}
      aria-label={[
        t.chords.placeLabel(Math.floor(tick / bar) + 1, (tick % bar) / beat + 1),
        ...(sounding ? [chordTitle(sounding.chord)] : []),
      ].join(": ")}
      title={t.chords.choosePlace}
      onclick={() => onmove(tick)}
    >
      {#if tick % bar === 0}<span class="digits number">{tick / bar + 1}</span>{/if}
    </button>
  {/each}
  {#each blocks as { start, end, chord } (start)}
    {const playing = $derived(
      studio.patternTick !== null && studio.patternTick >= start && studio.patternTick < end,
    )}
    <span
      class={["chord", { playing }]}
      style:left={percent(start)}
      style:width={`calc(${percent(end - start)} - 3px)`}
    >
      {chordLabel(chord)}
    </span>
  {/each}
</div>

<style>
  .lane {
    position: relative;
    display: flex;
    flex-shrink: 0;
    height: 3.5rem;
    border-radius: var(--radius-clip);
    background: var(--color-raised);
  }

  .beat {
    flex: 1;
    min-width: 0;
    padding: 1px 4px;
    border-left: 1px solid var(--color-line);
    text-align: left;
    vertical-align: top;
  }

  .beat.bar {
    border-left-color: var(--color-control);
  }

  .beat:hover {
    background: var(--color-hover);
  }

  .beat.chosen {
    box-shadow: inset 0 0 0 2px var(--color-magenta);
  }

  .beat:focus-visible {
    outline-offset: -2px;
  }

  .number {
    display: block;
    height: 0.875rem;
    font-size: 0.625rem;
    line-height: 0.875rem;
    color: var(--color-faint);
  }

  /* The place under a chord can still be chosen. */
  .chord {
    position: absolute;
    top: 1.125rem;
    bottom: 5px;
    margin-left: 2px;
    overflow: hidden;
    padding: 0 0.5rem;
    border-radius: var(--radius-clip);
    background: var(--track);
    color: var(--color-on-track);
    font-weight: 600;
    line-height: 2rem;
    white-space: nowrap;
    pointer-events: none;
  }

  .chord.playing {
    background: color-mix(in oklab, var(--track) 60%, var(--color-ink));
  }
</style>
