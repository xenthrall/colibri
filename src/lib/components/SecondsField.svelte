<!-- Edits a number of samples as seconds. -->
<script lang="ts">
  interface Props {
    label: string;
    samples: number;
    sampleRate: number;
    onchange: (samples: number) => unknown;
  }

  let { label, samples, sampleRate, onchange }: Props = $props();

  const seconds = $derived((samples / sampleRate).toFixed(3));

  function accept(event: Event & { currentTarget: HTMLInputElement }) {
    const value = event.currentTarget.valueAsNumber;
    if (Number.isFinite(value) && value >= 0) onchange(Math.round(value * sampleRate));
    else event.currentTarget.value = seconds;
  }
</script>

<label class="flex flex-col gap-0.5">
  <span class="text-label whitespace-nowrap text-faint">{label}</span>
  <span class="flex items-baseline gap-1">
    <input
      type="number"
      min="0"
      step="0.1"
      value={seconds}
      class="digits w-22 rounded-[4px] bg-raised px-1.5 py-0.5 text-body"
      onchange={accept}
      onkeydown={(event) => event.key === "Enter" && event.currentTarget.blur()}
    />
    <span class="text-label text-faint">s</span>
  </span>
</label>
