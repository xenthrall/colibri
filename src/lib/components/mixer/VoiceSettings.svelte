<!-- Turns the voice of an audio track into another one. The recording stays. -->
<script lang="ts">
  import EffectSection from "$lib/components/mixer/EffectSection.svelte";
  import Choices from "$lib/components/ui/Choices.svelte";
  import NamedSlider from "$lib/components/ui/NamedSlider.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import { chosenIn } from "$lib/track-sound";
  import type { VoiceChange } from "$lib/types";
  import { formatPercent } from "$lib/units";
  import {
    formatPitch,
    formatTimbre,
    MAX_PITCH,
    MAX_TIMBRE,
    MIN_TIMBRE,
  } from "$lib/voice";

  let { track, voice }: { track: number; voice: VoiceChange } = $props();

  const change = (changes: Partial<VoiceChange>) =>
    studio.editContinuously({
      type: "setVoice",
      track,
      voice: { ...voice, ...changes },
    });
</script>

<EffectSection
  stage="voice"
  title={t.voice.change}
  name={t.voice.theChange}
  on={voice.enabled}
  ontoggle={() => change({ enabled: !voice.enabled })}
>
  {#snippet starts()}
    <Choices
      label={t.voice.voices}
      options={t.voice.presets}
      chosen={chosenIn(studio.presets?.voice, voice)}
      hint={t.voice.startFrom}
      onchoose={(preset) => studio.edit({ type: "setVoicePreset", track, preset })}
    />
  {/snippet}

  <div class="grid grid-cols-3 gap-3">
    <NamedSlider
      name={t.voice.pitch}
      hint={t.voice.pitchHint}
      value={voice.pitch}
      min={-MAX_PITCH}
      max={MAX_PITCH}
      step={1}
      resetTo={0}
      format={formatPitch}
      onslide={(pitch) => change({ pitch })}
    />
    <NamedSlider
      name={t.voice.timbre}
      hint={t.voice.timbreHint}
      value={voice.timbre}
      min={MIN_TIMBRE}
      max={MAX_TIMBRE}
      step={0.01}
      resetTo={1}
      format={formatTimbre}
      onslide={(timbre) => change({ timbre })}
    />
    <NamedSlider
      name={t.voice.breath}
      hint={t.voice.breathHint}
      value={voice.air}
      min={0}
      max={1}
      step={0.01}
      resetTo={0}
      format={formatPercent}
      onslide={(air) => change({ air })}
    />
  </div>
</EffectSection>
