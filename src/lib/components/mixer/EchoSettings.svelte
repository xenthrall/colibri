<script lang="ts">
  import NamedSlider from "$lib/components/ui/NamedSlider.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { Echo, EchoTime } from "$lib/types";
  import { formatFrequency, formatPercent } from "$lib/units";

  let { echo }: { echo: Echo } = $props();

  const TIMES: EchoTime[] = [
    "sixteenth",
    "eighthTriplet",
    "eighth",
    "dottedEighth",
    "quarterTriplet",
    "quarter",
    "half",
  ];
  const change = (changes: Partial<Echo>) =>
    studio.editContinuously({ type: "setEcho", echo: { ...echo, ...changes } });
</script>

<h3 class="font-semibold">{t.mixer.stages.echo}</h3>
<p class="@wide:pr-6 text-label text-muted">
  {t.mixer.echoText}
</p>
<label class="block">
  <span class="mb-0.5 block text-label text-muted">{t.mixer.echoTime}</span>
  <select
    class="h-7 w-full rounded-control bg-raised px-2 text-label"
    title={t.mixer.echoTimeHint}
    value={echo.time}
    onchange={(event) =>
      studio.edit({
        type: "setEcho",
        echo: { ...echo, time: event.currentTarget.value as EchoTime },
      })}
  >
    {#each TIMES as time (time)}<option value={time}>{t.notes.grids[time]}</option>{/each}
  </select>
</label>
<div class="grid grid-cols-2 gap-x-6">
  <NamedSlider
    name={t.mixer.repeats}
    hint={t.mixer.repeatsHint}
    value={echo.feedback}
    min={0}
    max={0.85}
    resetTo={0.35}
    format={formatPercent}
    onslide={(feedback) => change({ feedback })}
  />
  <NamedSlider
    name={t.mixer.brightness}
    hint={t.mixer.echoBrightnessHint}
    value={echo.tone}
    min={500}
    max={16000}
    resetTo={4000}
    proportions
    format={formatFrequency}
    onslide={(tone) => change({ tone })}
  />
</div>
