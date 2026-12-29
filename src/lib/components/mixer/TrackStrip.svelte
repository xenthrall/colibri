<script lang="ts">
  import Strip from "$lib/components/mixer/Strip.svelte";
  import Slider from "$lib/components/ui/Slider.svelte";
  import ToggleButton from "$lib/components/ui/ToggleButton.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { Track } from "$lib/types";
  import { formatPan, formatPercent } from "$lib/units";

  let { track }: { track: Track } = $props();

  const sends = $derived([
    ["echo", t.mixer.echoSend, t.mixer.toEcho],
    ["reverb", t.mixer.reverbSend, t.mixer.toReverb],
  ] as const);
</script>

<Strip
  channel={track.id}
  name={track.name}
  color={`var(--color-track-${track.color})`}
  volumeDb={track.volumeDb}
  level={studio.levels.tracks[track.id]}
  onvolume={(db) => studio.editContinuously({ type: "setVolume", track: track.id, db })}
>
  <div class="grid grid-cols-[auto_1fr] items-center gap-x-1.5 text-[0.6875rem] text-muted">
    {#each sends as [send, short, where] (send)}
      <span>{short}</span>
      <Slider
        label={where(track.name)}
        quiet
        min={0}
        max={1}
        step={0.01}
        value={track.effects[send]}
        format={formatPercent}
        onslide={(amount) =>
          studio.editContinuously({ type: "setSend", track: track.id, send, amount })}
      />
    {/each}
    <span>{t.mixer.pan}</span>
    <Slider
      label={t.common.panOf(track.name)}
      quiet
      min={-1}
      max={1}
      step={0.05}
      value={track.pan}
      format={formatPan}
      onslide={(pan) => studio.editContinuously({ type: "setPan", track: track.id, pan })}
    />
  </div>
  <div class="flex justify-center gap-1">
    <ToggleButton
      label={t.common.mute(track.name)}
      tone="gold"
      pressed={track.muted}
      onclick={() => studio.edit({ type: "setMuted", track: track.id, muted: !track.muted })}
      >M</ToggleButton
    >
    <ToggleButton
      label={t.common.solo(track.name)}
      pressed={track.soloed}
      onclick={() => studio.edit({ type: "setSoloed", track: track.id, soloed: !track.soloed })}
      >S</ToggleButton
    >
  </div>
</Strip>
