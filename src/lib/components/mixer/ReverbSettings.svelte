<script lang="ts">
  import Choices from "$lib/components/ui/Choices.svelte";
  import NamedSlider from "$lib/components/ui/NamedSlider.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { Reverb } from "$lib/types";
  import { formatFrequency, formatTime } from "$lib/units";

  let { reverb }: { reverb: Reverb } = $props();

  const change = (changes: Partial<Reverb>) =>
    studio.editContinuously({ type: "setReverb", reverb: { ...reverb, ...changes } });
</script>

<h3 class="font-semibold">{t.mixer.reverb}</h3>
<p class="@wide:pr-6 text-label text-muted">
  {t.mixer.reverbText}
</p>
<Choices
  label={t.mixer.space}
  options={t.mixer.spaces}
  chosen={reverb.space}
  hint={t.mixer.spaceHint}
  onchoose={(space) => studio.edit({ type: "setSpace", space })}
/>
<div class="grid grid-cols-2 gap-x-6">
  <NamedSlider
    name={t.mixer.duration}
    hint={t.mixer.durationHint}
    value={reverb.seconds}
    min={0.2}
    max={12}
    resetTo={2}
    proportions
    format={formatTime}
    onslide={(seconds) => change({ seconds })}
  />
  <NamedSlider
    name={t.mixer.brightness}
    hint={t.mixer.reverbBrightnessHint}
    value={reverb.tone}
    min={1000}
    max={16000}
    resetTo={6000}
    proportions
    format={formatFrequency}
    onslide={(tone) => change({ tone })}
  />
</div>
