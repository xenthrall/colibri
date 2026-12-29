<!-- Cleans the voice of an audio track. The recording stays. -->
<script lang="ts">
  import Sparkles from "@lucide/svelte/icons/sparkles";
  import EffectSection from "$lib/components/mixer/EffectSection.svelte";
  import NamedSlider from "$lib/components/ui/NamedSlider.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { Cleaning } from "$lib/types";
  import { formatPercent } from "$lib/units";

  let { track, cleaning }: { track: number; cleaning: Cleaning } = $props();

  type Remedy = Exclude<keyof Cleaning, "enabled">;

  const REMEDIES: [Remedy, string, string][] = [
    ["noise", "Quitar ruido", "Aprende cómo suena tu cuarto en los silencios de la toma y lo resta"],
    ["gaps", "Callar pausas", "Baja lo que suena entre las frases"],
    ["hiss", "Suavizar eses", "Baja las eses que molestan, sin opacar la voz"],
    ["evenness", "Emparejar", "Acerca el volumen de las frases bajas y las fuertes"],
  ];

  const change = (changes: Partial<Cleaning>) =>
    studio.editContinuously({ type: "setCleaning", track, cleaning: { ...cleaning, ...changes } });
  const improve = () => studio.edit({ type: "improveVoice", track });

  /** Turning it on has to be heard. */
  const isEmpty = $derived(REMEDIES.every(([remedy]) => cleaning[remedy] === 0));
</script>

<EffectSection
  stage="cleaning"
  title="Limpiar"
  name="la limpieza de voz"
  on={cleaning.enabled}
  ontoggle={() =>
    !cleaning.enabled && isEmpty ? improve() : change({ enabled: !cleaning.enabled })}
>
  {#snippet aside()}
    <button
      type="button"
      class="flex h-7 items-center gap-1.5 rounded-control bg-raised px-2.5 text-label font-semibold text-muted transition-colors hover:bg-hover hover:text-ink"
      title="Limpia la voz con ajustes que sirven para casi cualquier toma"
      onclick={improve}
    >
      <Sparkles size={14} /> Mejorar voz
    </button>
  {/snippet}

  <div class="grid grid-cols-4 gap-3">
    {#each REMEDIES as [remedy, name, hint] (remedy)}
      <NamedSlider
        {name}
        {hint}
        value={cleaning[remedy]}
        min={0}
        max={1}
        step={0.01}
        resetTo={0}
        format={formatPercent}
        onslide={(amount) => change({ [remedy]: amount })}
      />
    {/each}
  </div>
</EffectSection>
