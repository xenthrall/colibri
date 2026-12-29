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
  import TempoControls from "$lib/components/transport/TempoControls.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";

  const clock = $derived(formatClock(studio.cursor, studio.project?.sampleRate ?? 48_000));
  const playing = $derived(studio.transport === "playing");
  const disabled = $derived(!studio.project);
</script>

<div class="flex items-center gap-4 max-[1240px]:gap-3">
  <div class="flex items-center gap-1.5">
    <IconButton
      label={t.transport.toStart}
      disabled={disabled || studio.isRecording}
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
      class="grid size-10 place-items-center rounded-full bg-violet text-on-violet transition-transform duration-(--duration-quick) ease-settle hover:scale-105 active:scale-95 disabled:pointer-events-none disabled:opacity-40"
      title={playing ? t.transport.pauseHint : t.transport.playHint}
      aria-label={playing ? t.transport.pause : t.transport.play}
      disabled={disabled || studio.isRecording}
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
        "grid size-10 place-items-center rounded-full border-2 border-line transition-colors duration-(--duration-quick) hover:border-rec disabled:pointer-events-none disabled:opacity-40",
        { recording: studio.isRecording },
      ]}
      title={studio.isRecording ? t.transport.finishHint : keyboard.on
          ? t.transport.recordKeysHint
          : t.transport.recordHint}
      aria-label={studio.isRecording ? t.transport.finish : t.transport.record}
      {disabled}
      onclick={keyboard.record}
    >
      <span class="dot size-3.5 rounded-full bg-rec"></span>
    </button>
  </div>

  <div class="flex items-baseline gap-2.5">
    <span
      class={["digits w-34 text-clock font-medium", { "text-rec": studio.isRecording }]}
      role="timer"
      aria-label={t.transport.cursor}>{clock}</span
    >
    <!-- As wide as its longest text, so nothing moves around it. -->
    <span class="w-24 truncate max-[1240px]:w-20">
      {#if studio.isRecording}
        <span class="text-label font-semibold text-rec" role="status">
          {studio.countdown ? t.transport.countdown(studio.countdown) : t.transport.recording}
        </span>
      {:else if studio.project}
        <span class="digits text-muted" title={t.transport.barAndBeat}>
          {formatBar(Math.round(studio.cursor / studio.samplesPerTick), studio.project.tempo)}
        </span>
      {/if}
    </span>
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
