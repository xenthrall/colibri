<script lang="ts">
  import ArrowDown from "@lucide/svelte/icons/arrow-down";
  import ArrowUp from "@lucide/svelte/icons/arrow-up";
  import Download from "@lucide/svelte/icons/download";
  import Drum from "@lucide/svelte/icons/drum";
  import EllipsisVertical from "@lucide/svelte/icons/ellipsis-vertical";
  import FileMusic from "@lucide/svelte/icons/file-music";
  import Guitar from "@lucide/svelte/icons/guitar";
  import KeyboardMusic from "@lucide/svelte/icons/keyboard-music";
  import Layers from "@lucide/svelte/icons/layers";
  import Piano from "@lucide/svelte/icons/piano";
  import SlidersVertical from "@lucide/svelte/icons/sliders-vertical";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import { entriesOf, t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import { takesOf } from "$lib/takes";
  import { activeIn } from "$lib/track-sound";
  import { formatPan, formatVolume, MAX_VOLUME_DB, MIN_VOLUME_DB } from "$lib/units";
  import type { Track, TrackSize } from "$lib/types";
  import EditableName from "$lib/components/ui/EditableName.svelte";
  import MenuItem from "$lib/components/ui/MenuItem.svelte";
  import Popover from "$lib/components/ui/Popover.svelte";
  import ToggleButton from "$lib/components/ui/ToggleButton.svelte";
  import Slider from "$lib/components/ui/Slider.svelte";

  interface Props {
    track: Track;
    index: number;
    count: number;
    size: TrackSize;
  }

  const ICONS = {
    drums: Drum,
    piano: Piano,
    guitar: Guitar,
    synth: KeyboardMusic,
  };

  let { track, index, count, size }: Props = $props();

  const armed = $derived(studio.armedTrack === track.id);
  const colors = $derived(entriesOf(t.timeline.colors));
  const instrument = $derived(
    track.content.type === "instrument" ? track.content.instrument.type : null,
  );
  const showingEditor = $derived(studio.editorShown && studio.editor?.track.id === track.id);
  const active = $derived(activeIn(track));
  const takes = $derived(takesOf(track));
  const showingTakes = $derived(studio.openTakes.includes(track.id));
  const toggle =
    "grid size-6 shrink-0 place-items-center rounded-control text-label font-bold transition-colors duration-(--duration-quick) hover:bg-hover disabled:pointer-events-none";

  function choose(close: () => void, action: () => unknown) {
    return () => {
      close();
      action();
    };
  }
</script>

<div
  class={[
    "header relative flex h-(--track-height) flex-col border-b border-line bg-panel pr-2 pl-4",
    size === "large" ? "justify-between py-2.5" : "justify-center gap-1",
  ]}
  style:--track={`var(--color-track-${track.color})`}
>
  <span class="absolute inset-y-0.75 left-1 w-1 rounded-full bg-(--track)"></span>
  <div class="flex items-center gap-0.5">
    <h2 class="min-w-0 flex-1 font-semibold">
      <EditableName
        value={track.name}
        label={t.timeline.trackName}
        onrename={(name) => studio.edit({ type: "renameTrack", track: track.id, name })}
      />
    </h2>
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
    <ToggleButton
      label={(instrument ? t.timeline.effectsOf : t.timeline.voiceAndEffectsOf)(
          track.name,
          active.join(", ").toLowerCase(),
        )}
      pressed={active.length > 0}
      onclick={() => studio.openMixer(track.id)}
    >
      <SlidersVertical size={15} />
    </ToggleButton>
    {#if takes.length > 0}
      <ToggleButton
        label={showingTakes ? t.takes.hide(track.name) : t.takes.show(takes.length, track.name)}
        pressed={showingTakes}
        onclick={() => studio.toggleTakes(track.id)}
      >
        <Layers size={15} />
      </ToggleButton>
    {/if}
    {#if !instrument}
      <ToggleButton
        label={armed ? t.timeline.armed(track.name) : t.timeline.arm(track.name)}
        pressed={armed}
        disabled={studio.isRecording}
        onclick={() => studio.arm(armed ? null : track.id)}
      >
        <span
          class="size-3 rounded-full border-2 {armed ? 'border-rec bg-rec' : 'border-control'}"
        ></span>
      </ToggleButton>
    {:else}
      {const Icon = $derived(ICONS[instrument])}
      {const name = $derived(t.timeline.instruments[instrument])}
      <ToggleButton
        label={showingEditor ? t.timeline.closeInstrument(name) : t.timeline.openInstrument(name)}
        pressed={showingEditor}
        onclick={() => (showingEditor ? studio.closeEditor() : studio.openEditor(track.id))}
      >
        <Icon size={15} />
      </ToggleButton>
    {/if}

    <Popover label={t.timeline.optionsOf(track.name)} triggerClass="{toggle} text-faint">
      {#snippet trigger()}<EllipsisVertical size={16} />{/snippet}
      {#snippet children(close)}
        <div class="flex gap-1 p-1.5" role="group" aria-label={t.timeline.color}>
          {#each colors as [color, name] (color)}
            <button
              type="button"
              class="grid size-7 place-items-center rounded-full border-2 {color === track.color
                ? 'border-ink'
                : 'border-transparent hover:border-control'}"
              title={name}
              aria-label={name}
              aria-pressed={color === track.color}
              onclick={choose(close, () => studio.edit({ type: "setColor", track: track.id, color }))}
            >
              <span
                class="size-4.5 rounded-full"
                style:background={`var(--color-track-${color})`}
              ></span>
            </button>
          {/each}
        </div>
        <hr class="my-1.5 border-line" />
        <MenuItem onclick={choose(close, () => studio.openMixer(track.id))}>
          <SlidersVertical size={16} />
          {instrument ? t.timeline.trackEffects : t.timeline.voiceAndEffects}
        </MenuItem>
        {#if track.content.type === "audio"}
          <MenuItem onclick={choose(close, () => studio.importAudio(null, track.id))}>
            <FileMusic size={16} /> {t.timeline.importHere}
          </MenuItem>
        {/if}
        <MenuItem
          disabled={track.content.clips.length === 0 || studio.isRecording || studio.busy !== ""}
          onclick={choose(close, () => (studio.exporting = { type: "track", track: track.id }))}
        >
          <Download size={16} /> {t.timeline.exportTrack}
        </MenuItem>
        <MenuItem
          disabled={index === 0}
          onclick={choose(close, () =>
            studio.edit({ type: "moveTrack", track: track.id, index: index - 1 }),
          )}
        >
          <ArrowUp size={16} /> {t.timeline.moveUp}
        </MenuItem>
        <MenuItem
          disabled={index === count - 1}
          onclick={choose(close, () =>
            studio.edit({ type: "moveTrack", track: track.id, index: index + 1 }),
          )}
        >
          <ArrowDown size={16} /> {t.timeline.moveDown}
        </MenuItem>
        <MenuItem onclick={choose(close, () => studio.edit({ type: "deleteTrack", track: track.id }))}>
          <Trash2 size={16} /> {t.timeline.deleteTrack}
        </MenuItem>
      {/snippet}
    </Popover>
  </div>

  <!-- Compact tracks have no room for them. -->
  {#if size !== "compact"}
    <div class="grid grid-cols-[1fr_4.5rem] gap-x-4 px-1">
      <Slider
        label={t.common.volumeOf(track.name)}
        quiet={size === "normal"}
        min={MIN_VOLUME_DB}
        max={MAX_VOLUME_DB}
        step={0.5}
        value={track.volumeDb}
        format={formatVolume}
        onslide={(db) => studio.editContinuously({ type: "setVolume", track: track.id, db })}
      />
      <Slider
        label={t.common.panOf(track.name)}
        quiet={size === "normal"}
        min={-1}
        max={1}
        step={0.05}
        value={track.pan}
        format={formatPan}
        onslide={(pan) => studio.editContinuously({ type: "setPan", track: track.id, pan })}
      />
    </div>
  {/if}
</div>
