<script lang="ts">
  import NamedSlider from "$lib/components/ui/NamedSlider.svelte";
  import { ECHO_TIMES } from "$lib/mixer";
  import { studio } from "$lib/studio.svelte";
  import type { Echo, EchoTime } from "$lib/types";
  import { formatFrequency, formatPercent } from "$lib/units";

  let { echo }: { echo: Echo } = $props();

  const times = Object.entries(ECHO_TIMES) as [EchoTime, string][];
  const change = (changes: Partial<Echo>) =>
    studio.editContinuously({ type: "setEcho", echo: { ...echo, ...changes } });
</script>

<h3 class="font-semibold">Eco</h3>
<p class="pr-6 text-label text-muted">
  Repite el sonido al ritmo de la canción. Cada pista decide cuánto manda con su control «Eco».
</p>
<label class="block">
  <span class="mb-0.5 block text-label text-muted">Tiempo</span>
  <select
    class="h-7 w-full rounded-control bg-raised px-2 text-label"
    title="Cada cuánto se repite. Sigue al tempo"
    value={echo.time}
    onchange={(event) =>
      studio.edit({
        type: "setEcho",
        echo: { ...echo, time: event.currentTarget.value as EchoTime },
      })}
  >
    {#each times as [time, name] (time)}<option value={time}>{name}</option>{/each}
  </select>
</label>
<div class="grid grid-cols-2 gap-x-6">
  <NamedSlider
    name="Repeticiones"
    hint="Cuánto queda de cada repetición en la siguiente"
    value={echo.feedback}
    min={0}
    max={0.85}
    resetTo={0.35}
    format={formatPercent}
    onslide={(feedback) => change({ feedback })}
  />
  <NamedSlider
    name="Brillo"
    hint="Las repeticiones pierden lo que está por encima"
    value={echo.tone}
    min={500}
    max={16000}
    resetTo={4000}
    proportions
    format={formatFrequency}
    onslide={(tone) => change({ tone })}
  />
</div>
