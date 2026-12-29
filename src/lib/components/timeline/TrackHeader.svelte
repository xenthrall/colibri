<script lang="ts">
  import ArrowDown from "@lucide/svelte/icons/arrow-down";
  import ArrowUp from "@lucide/svelte/icons/arrow-up";
  import Drum from "@lucide/svelte/icons/drum";
  import EllipsisVertical from "@lucide/svelte/icons/ellipsis-vertical";
  import FileMusic from "@lucide/svelte/icons/file-music";
  import Guitar from "@lucide/svelte/icons/guitar";
  import KeyboardMusic from "@lucide/svelte/icons/keyboard-music";
  import Piano from "@lucide/svelte/icons/piano";
  import SlidersVertical from "@lucide/svelte/icons/sliders-vertical";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import { studio } from "$lib/studio.svelte";
  import { activeIn } from "$lib/track-sound";
  import { formatPan, formatVolume, MAX_VOLUME_DB, MIN_VOLUME_DB } from "$lib/units";
  import { TRACK_COLORS, type Track, type TrackColor, type TrackSize } from "$lib/types";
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

  const INSTRUMENTS = {
    drums: { name: "la caja de ritmos", icon: Drum },
    piano: { name: "el piano", icon: Piano },
    guitar: { name: "la guitarra", icon: Guitar },
    synth: { name: "el sintetizador", icon: KeyboardMusic },
  };

  let { track, index, count, size }: Props = $props();

  const armed = $derived(studio.armedTrack === track.id);
  const colors = Object.entries(TRACK_COLORS) as [TrackColor, string][];
  const instrument = $derived(
    track.content.type === "instrument" ? INSTRUMENTS[track.content.instrument.type] : null,
  );
  const showingEditor = $derived(!studio.mixerOpen && studio.editor?.track.id === track.id);
  const active = $derived(activeIn(track));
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
        label="Nombre de la pista"
        onrename={(name) => studio.edit({ type: "renameTrack", track: track.id, name })}
      />
    </h2>
    <ToggleButton
      label="Silenciar {track.name}"
      tone="gold"
      pressed={track.muted}
      onclick={() => studio.edit({ type: "setMuted", track: track.id, muted: !track.muted })}
      >M</ToggleButton
    >
    <ToggleButton
      label="Escuchar solo {track.name}"
      pressed={track.soloed}
      onclick={() => studio.edit({ type: "setSoloed", track: track.id, soloed: !track.soloed })}
      >S</ToggleButton
    >
    <ToggleButton
      label={`${instrument ? "Efectos" : "Voz y efectos"} de ${track.name}: ${active.join(", ").toLowerCase() || "nada encendido"}`}
      pressed={active.length > 0}
      onclick={() => studio.openMixer(track.id)}
    >
      <SlidersVertical size={15} />
    </ToggleButton>
    {#if !instrument}
      <ToggleButton
        label={armed
          ? `${track.name} está armada: aquí se grabará. Haz clic para cerrar el micrófono`
          : `Armar ${track.name}: abre el micrófono y graba en esta pista`}
        pressed={armed}
        disabled={studio.isRecording}
        onclick={() => studio.arm(armed ? null : track.id)}
      >
        <span
          class="size-3 rounded-full border-2 {armed ? 'border-rec bg-rec' : 'border-control'}"
        ></span>
      </ToggleButton>
    {:else}
      <ToggleButton
        label={`${showingEditor ? "Cerrar" : "Abrir"} ${instrument.name} (E)`}
        pressed={showingEditor}
        onclick={() => (showingEditor ? studio.closeEditor() : studio.openEditor(track.id))}
      >
        <instrument.icon size={15} />
      </ToggleButton>
    {/if}

    <Popover label="Opciones de {track.name}" triggerClass="{toggle} text-faint">
      {#snippet trigger()}<EllipsisVertical size={16} />{/snippet}
      {#snippet children(close)}
        <div class="flex gap-1 p-1.5" role="group" aria-label="Color">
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
          {instrument ? "Efectos de la pista" : "Voz y efectos"}
        </MenuItem>
        {#if track.content.type === "audio"}
          <MenuItem onclick={choose(close, () => studio.importAudio(null, track.id))}>
            <FileMusic size={16} /> Importar audio aquí…
          </MenuItem>
        {/if}
        <MenuItem
          disabled={index === 0}
          onclick={choose(close, () =>
            studio.edit({ type: "moveTrack", track: track.id, index: index - 1 }),
          )}
        >
          <ArrowUp size={16} /> Subir
        </MenuItem>
        <MenuItem
          disabled={index === count - 1}
          onclick={choose(close, () =>
            studio.edit({ type: "moveTrack", track: track.id, index: index + 1 }),
          )}
        >
          <ArrowDown size={16} /> Bajar
        </MenuItem>
        <MenuItem onclick={choose(close, () => studio.edit({ type: "deleteTrack", track: track.id }))}>
          <Trash2 size={16} /> Eliminar pista
        </MenuItem>
      {/snippet}
    </Popover>
  </div>

  <!-- Compact tracks have no room for them. -->
  {#if size !== "compact"}
    <div class="grid grid-cols-[1fr_4.5rem] gap-x-4 px-1">
      <Slider
        label="Volumen de {track.name}"
        quiet={size === "normal"}
        min={MIN_VOLUME_DB}
        max={MAX_VOLUME_DB}
        step={0.5}
        value={track.volumeDb}
        format={formatVolume}
        onslide={(db) => studio.editContinuously({ type: "setVolume", track: track.id, db })}
      />
      <Slider
        label="Paneo de {track.name}"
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
