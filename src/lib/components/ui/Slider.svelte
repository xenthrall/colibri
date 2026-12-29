<script lang="ts">
  import { t } from "$lib/i18n/index.svelte";
  interface Props {
    value: number;
    min: number;
    max: number;
    step: number;
    label: string;
    format: (value: number) => string;
    /** Called while dragging. The slider waits for the last call to finish. */
    onslide: (value: number) => Promise<void>;
    /** Value of a double click. */
    resetTo?: number;
    /** Shown before the slider, with the value after it. */
    name?: string;
    /** Shows the value beside the slider instead of below. */
    inline?: boolean;
    /** Shows the value only while the slider is being used. */
    quiet?: boolean;
  }

  let { value, min, max, step, label, format, onslide, resetTo = 0, name, inline = name !== undefined, quiet = false }: Props = $props();

  // While dragging, the value under the finger wins over older answers.
  let dragged = $state<number | null>(null);
  const shown = $derived(dragged ?? value);

  async function slide(next: number) {
    dragged = next;
    await onslide(next);
    if (dragged === next) dragged = null;
  }
</script>

<label class={["relative flex min-w-0", { quiet }, inline ? "items-center gap-2" : "flex-col gap-0.5"]}
  title={t.common.resetTo(label, resetTo)}>
  {#if name}<span class="shrink-0 text-label text-muted">{name}</span>{/if}
  <input
    type="range"
    {min}
    {max}
    {step}
    value={shown}
    aria-label={label}
    aria-valuetext={format(shown)}
    oninput={(event) => slide(event.currentTarget.valueAsNumber)}
    ondblclick={() => slide(resetTo)}
  />
  <span class={["value digits truncate text-[0.6875rem] text-faint", { "shrink-0": inline }, inline && (name ? "w-9" : "w-14")]}>{format(shown)}</span>
</label>

<style>
  input {
    appearance: none;
    width: 100%;
    height: 1rem;
    border-radius: 4px;
    background: linear-gradient(var(--color-control), var(--color-control)) center / 100% 2px
      no-repeat;
  }

  input::-webkit-slider-thumb {
    appearance: none;
    width: 6px;
    height: 16px;
    border-radius: 3px;
    background: var(--color-ink);
  }

  input:hover::-webkit-slider-thumb {
    background: var(--color-violet-bright);
  }
  .quiet .value {
    position: absolute;
    right: 0;
    bottom: 100%;
    z-index: 1;
    display: none;
    padding: 0 0.375rem;
    border-radius: 4px;
    background: var(--color-hover);
    color: var(--color-ink);
    pointer-events: none;
  }

  .quiet:hover .value,
  .quiet:focus-within:has(:focus-visible) .value {
    display: block;
  }
</style>
