<!-- Cleans the voice of an audio track. The recording stays. -->
<script lang="ts">
  import Sparkles from "@lucide/svelte/icons/sparkles";
  import PowerButton from "$lib/components/mixer/PowerButton.svelte";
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

  /** Moving a control also turns it on, as with the effects. */
  const change = (changes: Partial<Cleaning>) =>
    studio.editContinuously({
      type: "setCleaning",
      track,
      cleaning: { ...cleaning, enabled: true, ...changes },
    });
</script>

<section class="flex flex-col gap-1.5" aria-label="Limpiar la voz">
  <div class="flex items-center gap-2 pr-8">
    <PowerButton
      name="la limpieza de voz"
      on={cleaning.enabled}
      onclick={() => change({ enabled: !cleaning.enabled })}
    />
    <h3 class="font-semibold">Limpiar la voz</h3>
    <button
      type="button"
      class="ml-auto flex h-7 items-center gap-1.5 rounded-control bg-raised px-2.5 text-label font-semibold text-muted transition-colors hover:bg-hover hover:text-ink"
      title="Limpia la voz con ajustes que sirven para casi cualquier toma"
      onclick={() => studio.edit({ type: "improveVoice", track })}
    >
      <Sparkles size={14} /> Mejorar voz
    </button>
  </div>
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
</section>
