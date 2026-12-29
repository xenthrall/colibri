<!-- The effects of one track, in the order in which the sound goes through. -->
<script lang="ts">
  import Settings2 from "@lucide/svelte/icons/settings-2";
  import CleaningSettings from "$lib/components/mixer/CleaningSettings.svelte";
  import EffectSection from "$lib/components/mixer/EffectSection.svelte";
  import EqualizerCurve from "$lib/components/mixer/EqualizerCurve.svelte";
  import Reduction from "$lib/components/mixer/Reduction.svelte";
  import TuningSettings from "$lib/components/mixer/TuningSettings.svelte";
  import VoiceSettings from "$lib/components/mixer/VoiceSettings.svelte";
  import Choices from "$lib/components/ui/Choices.svelte";
  import NamedSlider from "$lib/components/ui/NamedSlider.svelte";
  import Popover from "$lib/components/ui/Popover.svelte";
  import Slider from "$lib/components/ui/Slider.svelte";
  import { EFFECTS_PRESETS } from "$lib/mixer";
  import { studio } from "$lib/studio.svelte";
  import { chosenIn, sectionId, sendsOf, stagesOf } from "$lib/track-sound";
  import type { Compressor, EffectsPreset, Key, Track } from "$lib/types";
  import { formatPercent, formatTime } from "$lib/units";

  let { track, songKey }: { track: Track; songKey: Key | null } = $props();

  const equalizer = $derived(track.effects.equalizer);
  const compressor = $derived(track.effects.compressor);

  const change = (changes: Partial<Compressor>) =>
    studio.editContinuously({
      type: "setCompressor",
      track: track.id,
      compressor: { ...compressor, ...changes },
    });

  /** Only what a starting point decides. */
  const starts = $derived(
    studio.presets &&
      Object.fromEntries(
        Object.entries(studio.presets.effects).map(([name, { equalizer, compressor }]) => [
          name,
          { equalizer, compressor },
        ]),
      ),
  );
  const chosen = $derived(
    chosenIn(starts ?? undefined, { equalizer, compressor }) as EffectsPreset | null,
  );
</script>

{#snippet light(name: string, on: boolean, hint: string, onclick: () => unknown)}
  <button
    type="button"
    class={[
      "h-6 rounded-full border px-2 text-[0.6875rem] font-semibold transition-colors",
      on
        ? "border-violet bg-violet text-on-violet"
        : "border-line text-faint hover:border-control hover:text-ink",
    ]}
    title={hint}
    aria-label={`${name}: ${on ? "encendido" : "apagado"}`}
    {onclick}>{name}</button
  >
{/snippet}

<div class="flex flex-col gap-1.5">
  <h2 class="truncate pr-8 font-semibold">{track.name}</h2>
  <div class="flex flex-wrap gap-1" role="group" aria-label="Qué está encendido">
    {#each stagesOf(track) as { id, name, on } (id)}
      {@render light(name, on, `${on ? "Encendido" : "Apagado"}. Clic para ir a sus ajustes`, () =>
        document.getElementById(sectionId(id))?.scrollIntoView({ block: "nearest" }),
      )}
    {/each}
    {#each sendsOf(track) as { id, name, on } (id)}
      {const amount = $derived(formatPercent(track.effects[id]))}
      {@render light(
        on ? `${name} ${amount}` : name,
        on,
        `Se manda ${amount}. Clic para ver sus ajustes, que son de toda la canción`,
        () => studio.openMixer(id),
      )}
    {/each}
  </div>
</div>
<hr class="border-line" />

{#if track.content.type === "audio"}
  <CleaningSettings track={track.id} cleaning={track.content.cleaning} />
  <hr class="border-line" />
  <TuningSettings
    track={track.id}
    tuning={track.content.tuning}
    clips={track.content.clips}
    {songKey}
  />
  <hr class="border-line" />
  <VoiceSettings track={track.id} voice={track.content.voice} />
  <hr class="border-line" />
{/if}

<div class="flex flex-col gap-1">
  <span class="text-label text-muted">Ecualizador y compresor para empezar</span>
  <Choices
    label="Puntos de partida"
    options={EFFECTS_PRESETS}
    {chosen}
    hint={(name) => `Empezar desde «${name}»: cambia el ecualizador y el compresor`}
    onchoose={(preset) => studio.edit({ type: "setEffectsPreset", track: track.id, preset })}
  />
</div>

<EqualizerCurve
  {equalizer}
  onslide={(equalizer) =>
    studio.editContinuously({ type: "setEqualizer", track: track.id, equalizer })}
/>

<EffectSection
  stage="compressor"
  title="Compresor"
  name="el compresor"
  on={compressor.enabled}
  ontoggle={() => change({ enabled: !compressor.enabled })}
>
  <div class="flex items-center gap-2">
    <div class="min-w-0 flex-1">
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
</EffectSection>
