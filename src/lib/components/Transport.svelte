<script lang="ts">
  import Play from "@lucide/svelte/icons/play";
  import SkipBack from "@lucide/svelte/icons/skip-back";
  import Square from "@lucide/svelte/icons/square";
  import { studio } from "$lib/studio.svelte";
  import { formatClock } from "$lib/time";
  import IconButton from "./IconButton.svelte";

  const clock = $derived(formatClock(studio.cursor, studio.project?.sampleRate ?? 48_000));
</script>

<div class="flex items-center gap-5">
  <div class="flex items-center gap-1.5">
    <IconButton label="Ir al inicio" onclick={() => studio.seek(0)}>
      <SkipBack size={18} />
    </IconButton>
    <IconButton label="Detener" onclick={() => studio.announce("Detener", 2)}>
      <Square size={17} />
    </IconButton>
    <button
      type="button"
      class="grid size-12 place-items-center rounded-full bg-violet text-cream transition-transform duration-(--duration-quick) ease-settle hover:scale-105 active:scale-95"
      title="Reproducir (Espacio)"
      aria-label="Reproducir"
      onclick={() => studio.announce("Reproducir", 2)}
    >
      <Play size={21} fill="currentColor" class="translate-x-px" />
    </button>
    <button
      type="button"
      class={[
        "ml-1 grid size-12 place-items-center rounded-full border-2 border-line transition-colors duration-(--duration-quick) hover:border-rec",
        { recording: studio.isRecording },
      ]}
      title={studio.isRecording ? "Terminar la grabación (R)" : "Grabar (R)"}
      aria-label={studio.isRecording ? "Terminar la grabación" : "Grabar"}
      onclick={() => studio.announce("Grabar", 2)}
    >
      <span class="dot size-4.5 rounded-full bg-rec"></span>
    </button>
  </div>

  <div class="flex flex-col gap-1.5">
    <span
      class={["digits text-clock font-medium", { "text-rec": studio.isRecording }]}
      role="timer"
      aria-label="Posición del cursor">{clock}</span
    >
    {#if studio.isRecording}
      <span class="text-label font-semibold text-rec">Grabando</span>
    {/if}
  </div>
</div>

<style>
  .dot {
    transition: border-radius var(--duration-quick) var(--ease-settle);
  }

  .recording {
    border-color: var(--color-rec);
    background: var(--color-rec-dim);
  }

  .recording .dot {
    border-radius: 4px;
    animation: breathe 1.4s ease-in-out infinite;
  }

  @keyframes breathe {
    50% {
      opacity: 0.45;
    }
  }
</style>
