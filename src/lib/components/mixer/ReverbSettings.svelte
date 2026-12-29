<script lang="ts">
  import Choices from "$lib/components/ui/Choices.svelte";
  import NamedSlider from "$lib/components/ui/NamedSlider.svelte";
  import { SPACES } from "$lib/mixer";
  import { studio } from "$lib/studio.svelte";
  import type { Reverb } from "$lib/types";
  import { formatFrequency, formatTime } from "$lib/units";

  let { reverb }: { reverb: Reverb } = $props();

  const change = (changes: Partial<Reverb>) =>
    studio.editContinuously({ type: "setReverb", reverb: { ...reverb, ...changes } });
</script>

<h3 class="font-semibold">Reverb</h3>
<p class="pr-6 text-label text-muted">
  Pone las pistas en un mismo lugar. Cada una decide cuánto manda con su control «Rev».
</p>
<Choices
  label="Lugar"
  options={SPACES}
  chosen={reverb.space}
  hint={(name) => `${name}: cambia también la duración y el brillo`}
  onchoose={(space) => studio.edit({ type: "setSpace", space })}
/>
<div class="grid grid-cols-2 gap-x-6">
  <NamedSlider
    name="Duración"
    hint="Lo que tarda en apagarse"
    value={reverb.seconds}
    min={0.2}
    max={12}
    resetTo={2}
    proportions
    format={formatTime}
    onslide={(seconds) => change({ seconds })}
  />
  <NamedSlider
    name="Brillo"
    hint="Las paredes absorben lo que está por encima"
    value={reverb.tone}
    min={1000}
    max={16000}
    resetTo={6000}
    proportions
    format={formatFrequency}
    onslide={(tone) => change({ tone })}
  />
</div>
