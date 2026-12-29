<!-- The settings of the instruments that are made of recordings. -->
<script lang="ts">
  import Knobs from "$lib/components/ui/Knobs.svelte";
  import NamedSlider from "$lib/components/ui/NamedSlider.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import { formatPercent, formatTime } from "$lib/units";
  import type { Guitar, Piano, Track } from "$lib/types";

  type Recorded = ({ type: "piano" } & Piano) | ({ type: "guitar" } & Guitar);

  let { track, instrument }: { track: Track; instrument: Recorded } = $props();

  const credits = $derived(
    instrument.type === "piano"
      ? t.melodic.pianoCredits
      : t.melodic.guitarCredits[instrument.preset],
  );

  const change = (changes: Partial<Pick<Recorded, "brightness" | "dynamics" | "release">>) =>
    studio.editContinuously(
      instrument.type === "piano"
        ? { type: "setPiano", track: track.id, piano: { ...instrument, ...changes } }
        : { type: "setGuitar", track: track.id, guitar: { ...instrument, ...changes } },
    );
</script>

<div class="max-w-xl">
  <Knobs title={t.melodic.knobs} hint={t.melodic.knobsHint}>
    <NamedSlider
      name={t.melodic.brightness}
      hint={t.melodic.brightnessHint}
      value={instrument.brightness}
      min={0}
      max={1}
      resetTo={0.5}
      format={formatPercent}
      onslide={(brightness) => change({ brightness })}
    />
    <NamedSlider
      name={t.melodic.dynamics}
      hint={t.melodic.dynamicsHint}
      value={instrument.dynamics}
      min={0}
      max={1}
      resetTo={0.5}
      format={formatPercent}
      onslide={(dynamics) => change({ dynamics })}
    />
    <NamedSlider
      name={t.melodic.release}
      hint={t.melodic.releaseHint}
      value={instrument.release}
      min={0.05}
      max={3}
      resetTo={0.25}
      proportions
      format={formatTime}
      onslide={(release) => change({ release })}
    />
  </Knobs>
</div>
<p class="text-label text-faint">{credits}</p>
