<!-- Cleans the voice of an audio track. The recording stays. -->
<script lang="ts">
  import Sparkles from "@lucide/svelte/icons/sparkles";
  import EffectSection from "$lib/components/mixer/EffectSection.svelte";
  import NamedSlider from "$lib/components/ui/NamedSlider.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { Cleaning } from "$lib/types";
  import { formatPercent } from "$lib/units";

  let { track, cleaning }: { track: number; cleaning: Cleaning } = $props();

  type Remedy = Exclude<keyof Cleaning, "enabled">;

  const remedies = $derived<[Remedy, string, string][]>([
    ["noise", t.voice.noise, t.voice.noiseHint],
    ["gaps", t.voice.gaps, t.voice.gapsHint],
    ["hiss", t.voice.hiss, t.voice.hissHint],
    ["evenness", t.voice.evenness, t.voice.evennessHint],
  ]);

  const change = (changes: Partial<Cleaning>) =>
    studio.editContinuously({ type: "setCleaning", track, cleaning: { ...cleaning, ...changes } });
  const improve = () => studio.edit({ type: "improveVoice", track });

  /** Turning it on has to be heard. */
  const isEmpty = $derived(remedies.every(([remedy]) => cleaning[remedy] === 0));
</script>

<EffectSection
  stage="cleaning"
  title={t.voice.clean}
  name={t.voice.theCleaning}
  on={cleaning.enabled}
  ontoggle={() =>
    !cleaning.enabled && isEmpty ? improve() : change({ enabled: !cleaning.enabled })}
>
  {#snippet aside()}
    <button
      type="button"
      class="flex h-7 items-center gap-1.5 rounded-control bg-raised px-2.5 text-label font-semibold text-muted transition-colors hover:bg-hover hover:text-ink"
      title={t.voice.improveHint}
      onclick={improve}
    >
      <Sparkles size={14} /> {t.voice.improve}
    </button>
  {/snippet}

  <div class="grid grid-cols-4 gap-3">
    {#each remedies as [remedy, name, hint] (remedy)}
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
