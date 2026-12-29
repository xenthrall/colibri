<script lang="ts">
  import StepGrid from "$lib/components/drums/StepGrid.svelte";
  import PatternBar from "$lib/components/pattern/PatternBar.svelte";
  import Slider from "$lib/components/ui/Slider.svelte";
  import ToggleButton from "$lib/components/ui/ToggleButton.svelte";
  import Choices from "$lib/components/ui/Choices.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { DRUM_SOUNDS, RHYTHMS } from "$lib/drums";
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

<PatternBar {pattern} {project} examples={RHYTHMS}>
  <!-- In a narrow panel there is only room for its name. -->
  <div class="ml-2 w-44 min-w-20 @max-[72rem]:[&_.value]:hidden">
    <Slider
      name={t.drums.velocity}
      label={t.drums.newVelocity}
      min={1}
      max={127}
      step={1}
      value={brush}
      resetTo={100}
      format={String}
      onslide={async (value) => {
        brush = value;
      }}
    />
  </div>
  <select
    class="ml-1 h-7 shrink-0 rounded-control bg-raised px-1.5 text-label"
    aria-label={t.drums.newHits}
    title={t.drums.newHitsHint}
    value={hits}
    onchange={(event) => (hits = Number(event.currentTarget.value))}
  >
    <option value={1}>{t.drums.oneHit}</option>
    {#each [2, 3, 4] as count (count)}<option value={count}>{t.drums.roll(count)}</option>{/each}
  </select>
</PatternBar>

<div class="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-2">
  <Choices
    label={t.drums.kit}
    options={t.drums.presets}
    chosen={kit.preset}
    hint={t.drums.chooseKit}
    onchoose={(preset) => studio.chooseDrums(track.id, preset)}
  />
  <div class="flex shrink-0 items-center gap-2">
    <span class="text-label text-muted">{t.drums.humanize}</span>
    <div class="w-36">
      <Slider
        inline
        label={t.drums.humanizeHint}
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
  <p class="min-w-0 max-w-full truncate text-label text-faint" title={t.drums.credits[kit.preset]}>
    {t.drums.credits[kit.preset]}
  </p>
</div>

<!-- Both sides share their rows, which grow with the panel. -->
<div
  class="flex min-h-0 flex-1 gap-4"
  style:--rows={`repeat(${DRUM_SOUNDS.length}, minmax(1.375rem, 3rem))`}
>
  <div class="grid shrink-0 grid-rows-(--rows) content-start gap-y-px pb-1">
    {#each DRUM_SOUNDS as { sound } (sound)}
      {const name = $derived(t.drums.sounds[sound])}
      {const pad = $derived(padOf(sound))}
      <div class="flex items-center gap-0.5">
        <span class="w-24 truncate @3xl:w-32 {isHeard(sound) ? '' : 'text-faint'}">{name}</span>
        <ToggleButton
          label={t.common.mute(name)}
          tone="gold"
          pressed={pad.muted}
          onclick={() =>
            studio.edit({ type: "setPadMuted", track: track.id, sound, muted: !pad.muted })}
          >M</ToggleButton
        >
        <ToggleButton
          label={t.common.solo(name)}
          pressed={pad.soloed}
          onclick={() =>
            studio.edit({ type: "setPadSoloed", track: track.id, sound, soloed: !pad.soloed })}
          >S</ToggleButton
        >
        <div class="ml-1.5 hidden w-32 @3xl:block">
          <Slider
            inline
            label={t.common.volumeOf(name)}
            min={-60}
            max={6}
            step={0.5}
            value={pad.volumeDb}
            format={(db) => (db <= -60 ? t.common.silence : formatDb(db))}
            onslide={(db) =>
              studio.editContinuously({ type: "setPadVolume", track: track.id, sound, db })}
          />
        </div>
      </div>
    {/each}
  </div>
  <StepGrid {pattern} steps={pattern.bars * stepsPerBar} {stepsPerBar} {brush} {hits} {isHeard} />
</div>
