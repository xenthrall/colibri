<!-- Decibels that a compressor or the limiter is removing right now. -->
<script lang="ts">
  import { formatDb } from "$lib/units";

  interface Props {
    label: string;
    hint: string;
    value: number;
  }

  let { label, hint, value }: Props = $props();

  const MAX = 18;
  const rounded = $derived(value < 0.05 ? 0 : value);
</script>

<div class="flex items-center gap-2.5 text-label" title={hint}>
  <span class="text-muted">{label}</span>
  <div
    class="h-1.5 flex-1 overflow-hidden rounded-full bg-line"
    role="meter"
    aria-label={label}
    aria-valuemin={0}
    aria-valuemax={MAX}
    aria-valuenow={Math.min(MAX, Math.round(rounded))}
  >
    <div
      class="h-full origin-left bg-violet-bright"
      style:transform={`scaleX(${Math.min(1, rounded / MAX)})`}
    ></div>
  </div>
  <span class="digits w-14 text-right text-[0.6875rem] text-faint">{formatDb(-rounded)}</span>
</div>
