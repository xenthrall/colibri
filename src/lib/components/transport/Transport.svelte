<script lang="ts">
  import Pause from "@lucide/svelte/icons/pause";
  import Play from "@lucide/svelte/icons/play";
  import SkipBack from "@lucide/svelte/icons/skip-back";
  import Square from "@lucide/svelte/icons/square";
  import { t } from "$lib/i18n/index.svelte";
  import { keyboard } from "$lib/keyboard.svelte";
  import { studio } from "$lib/studio.svelte";
  import { formatBar } from "$lib/music";
  import { formatClock } from "$lib/time";
  import type { Project, Settings } from "$lib/types";
  import TempoControls from "$lib/components/transport/TempoControls.svelte";
  import TempoDisplay from "$lib/components/transport/TempoDisplay.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";

  let { project, settings }: { project: Project; settings: Settings } = $props();

  const clock = $derived(formatClock(studio.cursor, project.sampleRate));
  const playing = $derived(studio.transport === "playing");
</script>

<div class="flex items-center gap-3">
  <div class="flex items-center gap-1">
    <IconButton
      label={t.transport.toStart}
      disabled={studio.isRecording}
      onclick={() => studio.seek(0)}
    >
      <SkipBack size={18} />
    </IconButton>
    <IconButton
      label={t.transport.stop}
      disabled={!studio.isSounding}
      onclick={studio.stop}
    >
      <Square size={17} />
    </IconButton>
    <button
      type="button"
      class="grid size-9 place-items-center rounded-full bg-violet text-on-violet transition-transform duration-(--duration-quick) ease-settle hover:scale-105 active:scale-95 disabled:pointer-events-none disabled:opacity-40"
      title={playing ? t.transport.pauseHint : t.transport.playHint}
      aria-label={playing ? t.transport.pause : t.transport.play}
      disabled={studio.isRecording}
      onclick={studio.togglePlay}
    >
      {#if playing}
        <Pause size={18} fill="currentColor" />
      {:else}
        <Play size={18} fill="currentColor" class="translate-x-px" />
      {/if}
    </button>
    <button
      type="button"
      class={[
        "grid size-9 place-items-center rounded-full border-2 border-line transition-colors duration-(--duration-quick) hover:border-rec disabled:pointer-events-none disabled:opacity-40",
        { recording: studio.isRecording },
      ]}
      title={studio.isRecording ? t.transport.finishHint : keyboard.on
          ? t.transport.recordKeysHint
          : t.transport.recordHint}
      aria-label={studio.isRecording ? t.transport.finish : t.transport.record}
      onclick={keyboard.record}
    >
      <span class="dot size-3.5 rounded-full bg-rec"></span>
    </button>
  </div>

  <!-- Everything that tells where the song is, in a single display. -->
  <div class="flex h-10 items-stretch rounded-control border border-line bg-canvas">
    <span
      class={[
        "digits flex w-33 items-center justify-center text-[1.25rem] font-medium",
        { "text-rec": studio.isRecording },
      ]}
      role="timer"
      aria-label={t.transport.cursor}>{clock}</span
    >
    <!-- As wide as its longest text, so nothing moves around it. -->
    <div class="cell w-20" title={t.transport.barAndBeat}>
      {#if studio.isRecording}
        <span class="truncate text-label font-semibold text-rec" role="status">
          {studio.countdown ? t.transport.countdown(studio.countdown) : t.transport.recording}
        </span>
      {:else}
        <span class="digits">
          {formatBar(Math.round(studio.cursor / studio.samplesPerTick), project.tempo)}
        </span>
        <span class="caption">{t.transport.bar}</span>
      {/if}
    </div>
    <TempoDisplay {project} />
  </div>

  <TempoControls {project} {settings} />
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
