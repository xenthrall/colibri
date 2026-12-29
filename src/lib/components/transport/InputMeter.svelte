<script lang="ts">
  import { t } from "$lib/i18n/index.svelte";
  interface Props {
    /** Loudest recent sample, from 0 (silence) to 1 (maximum). */
    level: number;
    clipped: boolean;
  }

  let { level, clipped }: Props = $props();

  const FLOOR_DB = -60;
  const db = $derived(level > 0 ? Math.max(FLOOR_DB, 20 * Math.log10(level)) : FLOOR_DB);
  const fill = $derived(1 - db / FLOOR_DB);
</script>

<div class="flex items-center gap-2">
  {#if clipped}
    <span
      class="text-label font-semibold text-rec"
      role="status"
      title={t.transport.clippingHint}
    >
      {t.transport.clipping}
    </span>
  {/if}
  <div
    class="relative h-1.5 w-24 max-[1240px]:w-12 overflow-hidden rounded-full bg-line"
    role="meter"
    aria-label={t.transport.inputLevel}
    aria-valuemin={FLOOR_DB}
    aria-valuemax={0}
    aria-valuenow={Math.round(db)}
    aria-valuetext={t.transport.decibels(Math.round(db))}
  >
    <div
      class="level absolute inset-0"
      style:clip-path={`inset(0 ${(1 - fill) * 100}% 0 0)`}
    ></div>
  </div>
</div>

<style>
  .level {
    background: linear-gradient(
      90deg,
      var(--color-track-leaf) 0 70%,
      var(--color-track-gold) 88%,
      var(--color-rec) 98%
    );
  }
</style>
