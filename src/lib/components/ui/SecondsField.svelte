<!-- Edits a number of samples as seconds. -->
<script lang="ts">
  interface Props {
    label: string;
    hint: string;
    samples: number;
    sampleRate: number;
    onchange: (samples: number) => unknown;
  }

  let { label, hint, samples, sampleRate, onchange }: Props = $props();

  const seconds = $derived((samples / sampleRate).toFixed(3));

  function accept(event: Event & { currentTarget: HTMLInputElement }) {
    const value = event.currentTarget.valueAsNumber;
    if (Number.isFinite(value) && value >= 0) onchange(Math.round(value * sampleRate));
    else event.currentTarget.value = seconds;
  }
</script>

<label class="flex items-baseline gap-1.5 text-label" title={hint}>
  <span class="whitespace-nowrap text-faint">{label}</span>
  <input
    type="number"
    min="0"
    step="0.1"
    value={seconds}
    class="digits w-19 rounded-[4px] bg-raised px-1.5"
    aria-label={hint}
    onchange={accept}
    onkeydown={(event) => event.key === "Enter" && event.currentTarget.blur()}
  />
  <span class="text-faint">s</span>
</label>
