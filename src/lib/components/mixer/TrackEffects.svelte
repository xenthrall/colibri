<!-- The effects of one track, in the order in which the sound goes through. -->
<script lang="ts">
  import Settings2 from "@lucide/svelte/icons/settings-2";
  import CleaningSettings from "$lib/components/mixer/CleaningSettings.svelte";
  import EqualizerCurve from "$lib/components/mixer/EqualizerCurve.svelte";
  import PowerButton from "$lib/components/mixer/PowerButton.svelte";
  import Reduction from "$lib/components/mixer/Reduction.svelte";
  import VoiceSettings from "$lib/components/mixer/VoiceSettings.svelte";
  import Choices from "$lib/components/ui/Choices.svelte";
  import NamedSlider from "$lib/components/ui/NamedSlider.svelte";
  import Popover from "$lib/components/ui/Popover.svelte";
  import Slider from "$lib/components/ui/Slider.svelte";
  import { EFFECTS_PRESETS } from "$lib/mixer";
  import { studio } from "$lib/studio.svelte";
  import type { Compressor, Track } from "$lib/types";
  import { formatPercent, formatTime } from "$lib/units";

  let { track }: { track: Track } = $props();

  const equalizer = $derived(track.effects.equalizer);
  const compressor = $derived(track.effects.compressor);

  /** Moving a control also turns it on: it is what the user wants to hear. */
  const change = (changes: Partial<Compressor>) =>
    studio.editContinuously({
      type: "setCompressor",
      track: track.id,
      compressor: { ...compressor, enabled: true, ...changes },
    });
</script>

{#if track.content.type === "audio"}
  <CleaningSettings track={track.id} cleaning={track.content.cleaning} />
  <hr class="border-line" />
  <VoiceSettings track={track.id} voice={track.content.voice} />
  <hr class="border-line" />
{/if}

<div class={track.content.type === "audio" ? "" : "pr-8"}>
  <Choices
    label="Puntos de partida"
    options={EFFECTS_PRESETS}
    hint={(name) => `Empezar desde «${name}»: cambia el ecualizador y el compresor`}
    onchoose={(preset) => studio.edit({ type: "setEffectsPreset", track: track.id, preset })}
  />
</div>

<EqualizerCurve
  {equalizer}
  onslide={(equalizer) =>
    studio.editContinuously({ type: "setEqualizer", track: track.id, equalizer })}
/>

<div class="flex flex-col gap-1.5">
  <div class="flex items-center gap-2">
    <PowerButton
      name="el compresor"
      on={compressor.enabled}
      onclick={() => change({ enabled: !compressor.enabled })}
    />
    <h3 class="font-semibold">Compresor</h3>
    <div class="ml-2 min-w-0 flex-1">
      <Slider
        label="Cuánto empareja el volumen"
        inline
        min={0}
        max={1}
        step={0.01}
        value={compressor.amount}
        resetTo={0.4}
        format={formatPercent}
        onslide={(amount) => change({ amount })}
      />
    </div>
    <Popover label="Ajustes finos del compresor">
      {#snippet trigger()}<Settings2 size={16} />{/snippet}
      <div class="grid w-56 gap-2 p-2">
        <NamedSlider
          name="Firmeza"
          hint="Cuántos decibeles deben entrar para que salga uno más"
          value={compressor.ratio}
          min={1}
          max={20}
          resetTo={3}
          proportions
          format={(ratio) => `${ratio.toFixed(1).replace(".", ",")} : 1`}
          onslide={(ratio) => change({ ratio })}
        />
        <NamedSlider
          name="Ataque"
          hint="Lo que tarda en bajar un sonido fuerte. Más lento deja pasar los golpes"
          value={compressor.attack}
          min={0.0005}
          max={0.2}
          resetTo={0.01}
          proportions
          format={formatTime}
          onslide={(attack) => change({ attack })}
        />
        <NamedSlider
          name="Salida"
          hint="Lo que tarda en soltar el sonido"
          value={compressor.release}
          min={0.02}
          max={2}
          resetTo={0.15}
          proportions
          format={formatTime}
          onslide={(release) => change({ release })}
        />
      </div>
    </Popover>
  </div>
  <Reduction
    label="Actuando"
    hint="Cuánto baja ahora mismo los sonidos fuertes"
    value={studio.levels.tracks[track.id]?.reduction ?? 0}
  />
</div>
