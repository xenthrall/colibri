<script lang="ts">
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
    /** Shows the value beside the slider instead of below. */
    inline?: boolean;
  }

  let { value, min, max, step, label, format, onslide, resetTo = 0, inline = false }: Props = $props();

  // While dragging, the value under the finger wins over older answers.
  let dragged = $state<number | null>(null);
  const shown = $derived(dragged ?? value);

  async function slide(next: number) {
    dragged = next;
    await onslide(next);
    if (dragged === next) dragged = null;
  }
</script>

<label class={["flex min-w-0", inline ? "items-center gap-2" : "flex-col gap-0.5"]}
  title="{label}. Doble clic para volver a {resetTo}">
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
  <span class={["digits truncate text-[0.6875rem] text-faint", { "w-14 shrink-0": inline }]}>{format(shown)}</span>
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
    background: var(--color-cream);
  }

  input:hover::-webkit-slider-thumb {
    background: var(--color-violet-bright);
  }
</style>
