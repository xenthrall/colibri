<script lang="ts">
  import Pause from "@lucide/svelte/icons/pause";
  import Play from "@lucide/svelte/icons/play";
  import SkipBack from "@lucide/svelte/icons/skip-back";
  import Square from "@lucide/svelte/icons/square";
  import { studio } from "$lib/studio.svelte";
  import { formatBar } from "$lib/music";
  import { formatClock } from "$lib/time";
  import TempoControls from "$lib/components/transport/TempoControls.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";

  const clock = $derived(formatClock(studio.cursor, studio.project?.sampleRate ?? 48_000));
  const playing = $derived(studio.transport === "playing");
  const disabled = $derived(!studio.project);
</script>

<div class="flex items-center gap-5">
  <div class="flex items-center gap-1.5">
    <IconButton
      label="Ir al inicio (Inicio)"
      disabled={disabled || studio.isRecording}
      onclick={() => studio.seek(0)}
    >
      <SkipBack size={18} />
    </IconButton>
    <IconButton
      label="Detener y volver a donde empezó"
      disabled={!studio.isSounding}
      onclick={studio.stop}
    >
      <Square size={17} />
    </IconButton>
    <button
      type="button"
      class="grid size-12 place-items-center rounded-full bg-violet text-on-violet transition-transform duration-(--duration-quick) ease-settle hover:scale-105 active:scale-95 disabled:pointer-events-none disabled:opacity-40"
      title={playing ? "Pausar (Espacio)" : "Reproducir (Espacio)"}
      aria-label={playing ? "Pausar" : "Reproducir"}
      disabled={disabled || studio.isRecording}
      onclick={studio.togglePlay}
    >
      {#if playing}
        <Pause size={21} fill="currentColor" />
      {:else}
        <Play size={21} fill="currentColor" class="translate-x-px" />
      {/if}
    </button>
    <button
      type="button"
      class={[
        "ml-1 grid size-12 place-items-center rounded-full border-2 border-line transition-colors duration-(--duration-quick) hover:border-rec disabled:pointer-events-none disabled:opacity-40",
        { recording: studio.isRecording },
      ]}
      title={studio.isRecording ? "Terminar la grabación (R)" : "Grabar desde el cursor (R)"}
      aria-label={studio.isRecording ? "Terminar la grabación" : "Grabar"}
      {disabled}
      onclick={studio.record}
    >
      <span class="dot size-4.5 rounded-full bg-rec"></span>
    </button>
  </div>

  <div class="relative w-52 max-[1240px]:w-37">
    <span
      class={["digits block text-clock font-medium max-[1240px]:text-[1.75rem]", { "text-rec": studio.isRecording }]}
      role="timer"
      aria-label="Posición del cursor">{clock}</span
    >
    {#if studio.isRecording}
      <span class="absolute top-full left-0 text-label font-semibold text-rec" role="status">
        {studio.countdown ? `Empieza en ${studio.countdown}…` : "Grabando"}
      </span>
    {:else if studio.project}
      <span class="digits absolute top-full left-0 text-label text-faint" title="Compás y pulso">
        {formatBar(Math.round(studio.cursor / studio.samplesPerTick), studio.project.tempo)}
      </span>
    {/if}
  </div>

  {#if studio.project && studio.settings}
    <TempoControls project={studio.project} settings={studio.settings} />
  {/if}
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
