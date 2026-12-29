<!-- Turns the voice of an audio track into another one. The recording stays. -->
<script lang="ts">
  import EffectSection from "$lib/components/mixer/EffectSection.svelte";
  import Choices from "$lib/components/ui/Choices.svelte";
  import NamedSlider from "$lib/components/ui/NamedSlider.svelte";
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
    VOICE_PRESETS,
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
  title="Cambiar la voz"
  name="el cambio de voz"
  on={voice.enabled}
  ontoggle={() => change({ enabled: !voice.enabled })}
>
  {#snippet starts()}
    <Choices
      label="Voces para empezar"
      options={VOICE_PRESETS}
      chosen={chosenIn(studio.presets?.voice, voice)}
      hint={(name) => `Empezar desde «${name}»: cambia el tono, el timbre y el aire`}
      onchoose={(preset) => studio.edit({ type: "setVoicePreset", track, preset })}
    />
  {/snippet}

  <div class="grid grid-cols-3 gap-3">
    <NamedSlider
      name="Tono"
      hint="Qué tan aguda es la voz. Con 12 semitonos sigue afinada con la canción"
      value={voice.pitch}
      min={-MAX_PITCH}
      max={MAX_PITCH}
      step={1}
      resetTo={0}
      format={formatPitch}
      onslide={(pitch) => change({ pitch })}
    />
    <NamedSlider
      name="Timbre"
      hint="El tamaño de la boca y la garganta. Más alto suena a una persona más pequeña"
      value={voice.timbre}
      min={MIN_TIMBRE}
      max={MAX_TIMBRE}
      step={0.01}
      resetTo={1}
      format={formatTimbre}
      onslide={(timbre) => change({ timbre })}
    />
    <NamedSlider
      name="Aire"
      hint="Un soplo que acompaña a la voz"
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
