<script lang="ts">
  import Copy from "@lucide/svelte/icons/copy";
  import ListMusic from "@lucide/svelte/icons/list-music";
  import Play from "@lucide/svelte/icons/play";
  import Plus from "@lucide/svelte/icons/plus";
  import Square from "@lucide/svelte/icons/square";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import X from "@lucide/svelte/icons/x";
  import StepGrid from "$lib/components/drums/StepGrid.svelte";
  import EditableName from "$lib/components/ui/EditableName.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import MenuItem from "$lib/components/ui/MenuItem.svelte";
  import Popover from "$lib/components/ui/Popover.svelte";
  import Slider from "$lib/components/ui/Slider.svelte";
  import TextButton from "$lib/components/ui/TextButton.svelte";
  import ToggleButton from "$lib/components/ui/ToggleButton.svelte";
  import { DRUM_SOUNDS, EXAMPLE_PATTERNS } from "$lib/drums";
  import { TICKS_PER_STEP, ticksPerBar } from "$lib/music";
  import { studio } from "$lib/studio.svelte";
  import { formatDb } from "$lib/time";
  import type {
    DrumSound,
    ExamplePattern,
    Instrument,
    Pad,
    Pattern,
    Project,
    Track,
  } from "$lib/types";

  interface Props {
    track: Track;
    pattern: Pattern;
    kit: Instrument;
    project: Project;
  }

  let { track, pattern, kit, project }: Props = $props();

  let brush = $state(100);
  const examples = Object.entries(EXAMPLE_PATTERNS) as [ExamplePattern, string][];
  const stepsPerBar = $derived(ticksPerBar(project.tempo) / TICKS_PER_STEP);
  const alone = $derived(studio.transport === "pattern");
  const blocked = $derived(studio.isRecording);
  const anySolo = $derived(kit.pads.some((pad) => pad.soloed));

  function padOf(sound: DrumSound): Pad {
    const found = kit.pads.find((pad) => pad.sound === sound);
    return found ?? { sound, volumeDb: 0, muted: false, soloed: false };
  }

  function isHeard(sound: DrumSound): boolean {
    const pad = padOf(sound);
    return !pad.muted && (pad.soloed || !anySolo);
  }
</script>

<section
  class="flex max-h-[55%] shrink-0 flex-col gap-3 overflow-y-auto border-t-2 border-violet bg-panel px-4 pt-2.5 pb-3"
  style:--track={`var(--color-track-${track.color})`}
  aria-label="Caja de ritmos de {track.name}"
>
  <div class="flex items-center gap-1.5">
    <button
      type="button"
      class="mr-1 flex h-9 shrink-0 items-center gap-2 rounded-control bg-violet px-3 font-semibold text-on-violet hover:bg-violet/80 disabled:pointer-events-none disabled:opacity-40"
      title="Repetir solo este patrón (Mayús + Espacio)"
      aria-pressed={alone}
      disabled={blocked}
      onclick={studio.togglePattern}
    >
      {#if alone}<Square size={15} fill="currentColor" /> Detener
      {:else}<Play size={15} fill="currentColor" /> Patrón{/if}
    </button>

    <Popover label="Elegir patrón">
      {#snippet trigger()}<ListMusic size={18} />{/snippet}
      {#snippet children(close)}
        {const choose = (action: () => unknown) => () => {
          close();
          action();
        }}
        <div class="max-h-72 min-w-48 overflow-y-auto">
          {#each project.patterns as other (other.id)}
            <MenuItem onclick={choose(() => studio.showPattern(other.id))}>
              <span
                class="size-2 rounded-full {other.id === pattern.id ? 'bg-violet-bright' : ''}"
              ></span>
              {other.name}
            </MenuItem>
          {/each}
          <hr class="my-1.5 border-line" />
          <p class="px-2.5 py-1 text-label text-faint">Empezar desde un ejemplo</p>
          {#each examples as [example, name] (example)}
            <MenuItem
              disabled={blocked}
              onclick={choose(() => studio.createPattern({ type: "addExamplePattern", example }))}
            >
              <Plus size={14} />
              {name}
            </MenuItem>
          {/each}
        </div>
      {/snippet}
    </Popover>
    <h2 class="w-44 min-w-20 shrink font-semibold">
      <EditableName
        value={pattern.name}
        label="Nombre del patrón"
        onrename={(name) => studio.edit({ type: "renamePattern", pattern: pattern.id, name })}
      />
    </h2>
    <IconButton
      label="Patrón nuevo"
      disabled={blocked}
      onclick={() => studio.createPattern({ type: "addPattern" })}><Plus size={17} /></IconButton
    >
    <IconButton
      label="Duplicar el patrón para hacer una variación"
      disabled={blocked}
      onclick={() => studio.createPattern({ type: "duplicatePattern", pattern: pattern.id })}
    >
      <Copy size={16} />
    </IconButton>
    <IconButton
      label="Eliminar el patrón y sus clips"
      disabled={blocked || project.patterns.length < 2}
      onclick={() => studio.edit({ type: "deletePattern", pattern: pattern.id })}
    >
      <Trash2 size={16} />
    </IconButton>

    <div
      class="ml-2 flex shrink-0 rounded-control bg-raised p-0.5"
      role="group"
      aria-label="Compases del patrón"
    >
      {#each [1, 2, 4] as bars (bars)}
        <button
          type="button"
          class="digits h-7 min-w-8 rounded-[6px] px-2 {bars === pattern.bars
            ? 'bg-violet text-on-violet'
            : 'text-muted hover:text-ink'}"
          title={bars === 1 ? "1 compás" : `${bars} compases`}
          aria-pressed={bars === pattern.bars}
          disabled={blocked}
          onclick={() => studio.edit({ type: "setPatternBars", pattern: pattern.id, bars })}
          >{bars}</button
        >
      {/each}
    </div>

    <div class="ml-3 w-26 min-w-16">
      <Slider
        label="Swing: retrasa las semicorcheas pares"
        min={0}
        max={100}
        step={1}
        value={pattern.swing}
        format={(swing) => `Swing ${swing} %`}
        onslide={(swing) =>
          studio.editContinuously({ type: "setSwing", pattern: pattern.id, swing })}
      />
    </div>
    <div class="ml-2 w-26 min-w-16">
      <Slider
        label="Intensidad de los pasos nuevos"
        min={1}
        max={127}
        step={1}
        value={brush}
        resetTo={100}
        format={(value) => `Intensidad ${value}`}
        onslide={async (value) => {
          brush = value;
        }}
      />
    </div>

    <div class="ml-auto flex shrink-0 items-center gap-1">
      <TextButton
        title="Coloca el patrón en la línea de tiempo, en el compás del cursor"
        disabled={blocked}
        onclick={() => studio.placePattern()}><Plus size={16} /> Poner en la pista</TextButton
      >
      <IconButton label="Cerrar la caja de ritmos" onclick={studio.closeDrums}>
        <X size={18} />
      </IconButton>
    </div>
  </div>

  <div class="flex gap-4">
    <div class="grid shrink-0 content-start gap-y-1">
      {#each DRUM_SOUNDS as { sound, name } (sound)}
        {const pad = $derived(padOf(sound))}
        <div class="flex h-7.5 items-center gap-0.5">
          <span class="w-28 truncate {isHeard(sound) ? '' : 'text-faint'}">{name}</span>
          <ToggleButton
            label="Silenciar {name}"
            tone="gold"
            pressed={pad.muted}
            onclick={() =>
              studio.edit({ type: "setPadMuted", track: track.id, sound, muted: !pad.muted })}
            >M</ToggleButton
          >
          <ToggleButton
            label="Escuchar solo {name}"
            pressed={pad.soloed}
            onclick={() =>
              studio.edit({ type: "setPadSoloed", track: track.id, sound, soloed: !pad.soloed })}
            >S</ToggleButton
          >
          <div class="ml-1.5 w-32">
            <Slider
              inline
              label="Volumen de {name}"
              min={-60}
              max={6}
              step={0.5}
              value={pad.volumeDb}
              format={(db) => (db <= -60 ? "Silencio" : formatDb(db))}
              onslide={(db) =>
                studio.editContinuously({ type: "setPadVolume", track: track.id, sound, db })}
            />
          </div>
        </div>
      {/each}
    </div>
    <StepGrid {pattern} steps={pattern.bars * stepsPerBar} {stepsPerBar} {brush} {isHeard} />
  </div>
</section>
