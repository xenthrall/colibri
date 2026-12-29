<script lang="ts">
  import { studio } from "$lib/studio.svelte";
  import { formatDb, formatPan } from "$lib/time";
  import type { Track } from "$lib/types";

  let { track }: { track: Track } = $props();

  const toggle =
    "grid size-7 place-items-center rounded-control text-label font-bold transition-colors duration-(--duration-quick) hover:bg-hover";
</script>

<div
  class="flex h-(--track-height) flex-col justify-between border-b border-line bg-panel py-3 pr-3 pl-4"
  style:--track={`var(--color-track-${track.color})`}
>
  <div class="flex items-center gap-2.5">
    <span class="size-2.5 shrink-0 rounded-full bg-(--track)"></span>
    <h2 class="min-w-0 flex-1 truncate font-semibold" title={track.name}>{track.name}</h2>
    <button
      type="button"
      class={[toggle, track.muted ? "bg-raised text-track-gold" : "text-faint"]}
      title="Silenciar la pista"
      aria-label="Silenciar {track.name}"
      aria-pressed={track.muted}
      onclick={() => studio.announce("Silenciar", 3)}>M</button
    >
    <button
      type="button"
      class={[toggle, track.soloed ? "bg-raised text-violet-bright" : "text-faint"]}
      title="Escuchar solo esta pista"
      aria-label="Escuchar solo {track.name}"
      aria-pressed={track.soloed}
      onclick={() => studio.announce("Solo", 3)}>S</button
    >
    <button
      type="button"
      class={toggle}
      title={track.armed ? "Aquí se grabará" : "Preparar la pista para grabar"}
      aria-label="Preparar {track.name} para grabar"
      aria-pressed={track.armed}
      onclick={() => studio.announce("Armar pista", 2)}
    >
      <span
        class="size-3 rounded-full border-2 {track.armed ? 'border-rec bg-rec' : 'border-control'}"
      ></span>
    </button>
  </div>

  <div class="grid grid-cols-[1fr_4.5rem] gap-x-4 gap-y-1">
    <input
      type="range"
      min="-60"
      max="6"
      step="0.5"
      value={track.volumeDb}
      disabled
      aria-label="Volumen de {track.name}"
      title="Volumen: disponible en la fase 3"
    />
    <input
      type="range"
      min="-1"
      max="1"
      step="0.05"
      value={track.pan}
      disabled
      aria-label="Paneo de {track.name}"
      title="Paneo: disponible en la fase 3"
    />
    <span class="digits text-[0.6875rem] text-faint">{formatDb(track.volumeDb)}</span>
    <span class="digits text-[0.6875rem] text-faint">{formatPan(track.pan)}</span>
  </div>
</div>

<style>
  input[type="range"] {
    appearance: none;
    width: 100%;
    height: 1rem;
    background: linear-gradient(var(--color-control), var(--color-control)) center / 100% 2px
      no-repeat;
  }

  input[type="range"]::-webkit-slider-thumb {
    appearance: none;
    width: 6px;
    height: 16px;
    border-radius: 3px;
    background: var(--color-cream);
  }
</style>
