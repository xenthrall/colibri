<script lang="ts">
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
  <div
    class="relative h-1.5 w-44 overflow-hidden rounded-full bg-line"
    role="meter"
    aria-label="Nivel del micrófono"
    aria-valuemin={FLOOR_DB}
    aria-valuemax={0}
    aria-valuenow={Math.round(db)}
    aria-valuetext={`${Math.round(db)} decibelios`}
  >
    <div class="level absolute inset-0" style:clip-path={`inset(0 ${(1 - fill) * 100}% 0 0)`}></div>
  </div>
  <span
    class="text-label font-semibold {clipped ? 'text-rec' : 'invisible'}"
    title="El sonido llega demasiado fuerte y se distorsiona. Baja la ganancia o aléjate."
  >
    Satura
  </span>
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
