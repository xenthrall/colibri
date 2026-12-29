<!-- Brings the voice of an audio track to the notes of the song. -->
<script lang="ts">
  import EffectSection from "$lib/components/mixer/EffectSection.svelte";
  import KeyPicker from "$lib/components/pattern/KeyPicker.svelte";
  import Choices from "$lib/components/ui/Choices.svelte";
  import NamedSlider from "$lib/components/ui/NamedSlider.svelte";
  import { getSinging, sungAt, TUNING_PRESETS } from "$lib/singing";
  import { studio } from "$lib/studio.svelte";
  import { chosenIn } from "$lib/track-sound";
  import type { Clip, Key, Singing, Tuning } from "$lib/types";
  import { formatPercent } from "$lib/units";

  interface Props {
    track: number;
    tuning: Tuning;
    clips: Clip[];
    songKey: Key | null;
  }

  let { track, tuning, clips, songKey }: Props = $props();

  const change = (changes: Partial<Tuning>) =>
    studio.editContinuously({ type: "setTuning", track, tuning: { ...tuning, ...changes } });

  const clip = $derived(
    clips.find(
      ({ timelineStart, length }) =>
        studio.cursor >= timelineStart && studio.cursor < timelineStart + length,
    ),
  );
  const source = $derived(tuning.enabled ? clip?.source : undefined);
  let singing = $state.raw<Singing | null>(null);

  $effect(() => {
    let current = true;
    singing = null;
    if (source) {
      getSinging(source, songKey).then(
        (found) => {
          if (current) singing = found;
        },
        (error) => studio.fail(error),
      );
    }
    return () => (current = false);
  });

  const sung = $derived(singing && clip ? sungAt(singing, clip, studio.cursor) : null);
</script>

<EffectSection
  stage="tuning"
  title="Afinar"
  name="la afinación"
  on={tuning.enabled}
  ontoggle={() => change({ enabled: !tuning.enabled })}
>
  {#snippet starts()}
    <Choices
      label="Afinaciones para empezar"
      options={TUNING_PRESETS}
      chosen={chosenIn(studio.presets?.tuning, tuning)}
      hint={(name) => `Afinar de forma «${name}»`}
      onchoose={(preset) => studio.edit({ type: "setTuningPreset", track, preset })}
    />
  {/snippet}

  <div class="grid grid-cols-2 gap-3">
    <NamedSlider
      name="Cuánto"
      hint="Qué tan cerca queda cada nota de la correcta"
      value={tuning.amount}
      min={0}
      max={1}
      step={0.01}
      resetTo={0.8}
      format={formatPercent}
      onslide={(amount) => change({ amount })}
    />
    <NamedSlider
      name="Rapidez"
      hint="Despacio conserva el vibrato y las subidas; al máximo suena a robot"
      value={tuning.quickness}
      min={0}
      max={1}
      step={0.01}
      resetTo={0.4}
      format={formatPercent}
      onslide={(quickness) => change({ quickness })}
    />
  </div>
  <div class="flex items-center gap-1.5">
    <KeyPicker {songKey} />
    <span
      class="digits ml-auto truncate text-[0.6875rem] text-faint"
      title="Lo que cantaste donde está el cursor: la nota de la canción más cercana y a cuántas centésimas de semitono quedaste"
    >
      {#if sung}
        {sung.note}
        {sung.away > 0 ? "+" : sung.away < 0 ? "−" : ""}{Math.abs(sung.away)}
      {:else}—{/if}
    </span>
  </div>
  {#if !songKey}
    <p class="text-label text-muted">
      Sin tonalidad, cada nota va al semitono más cercano. Elígela para que quede en la canción.
    </p>
  {/if}
</EffectSection>
