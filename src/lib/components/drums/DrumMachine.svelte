<script lang="ts">
  import StepGrid from "$lib/components/drums/StepGrid.svelte";
  import PatternBar from "$lib/components/pattern/PatternBar.svelte";
  import Slider from "$lib/components/ui/Slider.svelte";
  import ToggleButton from "$lib/components/ui/ToggleButton.svelte";
  import Choices from "$lib/components/ui/Choices.svelte";
  import { DRUM_CREDITS, DRUM_PRESETS, DRUM_SOUNDS, RHYTHMS } from "$lib/drums";
  import { TICKS_PER_STEP, ticksPerBar } from "$lib/music";
  import { studio } from "$lib/studio.svelte";
  import { formatDb, formatPercent } from "$lib/units";
  import type { DrumKit, DrumSound, Pad, Pattern, Project, Track } from "$lib/types";

  interface Props {
    track: Track;
    pattern: Pattern;
    kit: DrumKit;
    project: Project;
  }

  let { track, pattern, kit, project }: Props = $props();

  let brush = $state(100);
  let hits = $state(1);
  const stepsPerBar = $derived(ticksPerBar(project.tempo) / TICKS_PER_STEP);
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

<PatternBar {pattern} {project} examples={RHYTHMS} closeLabel="Cerrar la caja de ritmos">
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
  <select
    class="ml-1 h-7 shrink-0 rounded-control bg-raised px-1.5 text-label"
    aria-label="Golpes de los pasos nuevos"
    title="Golpes de los pasos nuevos: más de uno es un redoble. En un paso, también con las teclas 1 a 4"
    value={hits}
    onchange={(event) => (hits = Number(event.currentTarget.value))}
  >
    <option value={1}>1 golpe</option>
    {#each [2, 3, 4] as count (count)}<option value={count}>Redoble de {count}</option>{/each}
  </select>
</PatternBar>

<div class="flex items-center gap-3">
  <Choices
    label="Batería"
    options={DRUM_PRESETS}
    chosen={kit.preset}
    hint={(name) => `Usar la batería ${name}. El ritmo no cambia`}
    onchoose={(preset) => studio.chooseDrums(track.id, preset)}
  />
  <div class="flex shrink-0 items-center gap-2">
    <span class="text-label text-muted">Humanizar</span>
    <div class="w-36">
      <Slider
        inline
        label="Humanizar: retrasa y varía un poco la fuerza de cada golpe, como una persona"
        min={0}
        max={1}
        step={0.01}
        value={kit.humanize}
        format={formatPercent}
        onslide={(amount) =>
          studio.editContinuously({ type: "setHumanize", track: track.id, amount })}
      />
    </div>
  </div>
  <p class="min-w-0 truncate text-label text-faint" title={DRUM_CREDITS[kit.preset]}>
    {DRUM_CREDITS[kit.preset]}
  </p>
</div>

<!-- Both sides share their rows, which grow with the panel. -->
<div
  class="flex min-h-0 flex-1 gap-4"
  style:--rows={`repeat(${DRUM_SOUNDS.length}, minmax(1.375rem, 3rem))`}
>
  <div class="grid shrink-0 grid-rows-(--rows) content-start gap-y-px pb-1">
    {#each DRUM_SOUNDS as { sound, name } (sound)}
      {const pad = $derived(padOf(sound))}
      <div class="flex items-center gap-0.5">
        <span class="w-32 truncate {isHeard(sound) ? '' : 'text-faint'}">{name}</span>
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
  <StepGrid {pattern} steps={pattern.bars * stepsPerBar} {stepsPerBar} {brush} {hits} {isHeard} />
</div>
