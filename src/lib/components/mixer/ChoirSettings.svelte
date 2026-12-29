<!-- Singers that accompany the voice of an audio track. -->
<script lang="ts">
  import EffectSection from "$lib/components/mixer/EffectSection.svelte";
  import KeyPicker from "$lib/components/pattern/KeyPicker.svelte";
  import Choices from "$lib/components/ui/Choices.svelte";
  import NamedSlider from "$lib/components/ui/NamedSlider.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import { chosenIn } from "$lib/track-sound";
  import type { Choir, Key } from "$lib/types";
  import { formatPercent } from "$lib/units";

  let { track, choir, songKey }: { track: number; choir: Choir; songKey: Key | null } = $props();

  const SINGERS = ["doubles", "above", "below", "octave"] as const;

  const change = (changes: Partial<Choir>) =>
    studio.editContinuously({ type: "setChoir", track, choir: { ...choir, ...changes } });

  const hasThirds = $derived(choir.above > 0 || choir.below > 0);
</script>

<EffectSection
  stage="choir"
  title={t.choir.title}
  name={t.choir.name}
  on={choir.enabled}
  ontoggle={() => change({ enabled: !choir.enabled })}
>
  {#snippet starts()}
    <Choices
      label={t.choir.starts}
      options={t.choir.presets}
      chosen={chosenIn(studio.presets?.choir, choir)}
      hint={t.choir.startFrom}
      onchoose={(preset) => studio.edit({ type: "setChoirPreset", track, preset })}
    />
  {/snippet}

  <div class="grid grid-cols-2 gap-3">
    {#each SINGERS as singer (singer)}
      <NamedSlider
        name={t.choir.singers[singer]}
        hint={t.choir.singerHints[singer]}
        value={choir[singer]}
        min={0}
        max={1}
        step={0.01}
        resetTo={0}
        format={formatPercent}
        onslide={(volume) => change({ [singer]: volume })}
      />
    {/each}
    <NamedSlider
      name={t.choir.width}
      hint={t.choir.widthHint}
      value={choir.width}
      min={0}
      max={1}
      step={0.01}
      resetTo={0.8}
      format={formatPercent}
      onslide={(width) => change({ width })}
    />
  </div>
  {#if hasThirds}
    <div class="flex items-center gap-1.5"><KeyPicker {songKey} /></div>
    {#if !songKey}
      <p class="text-label text-muted">{t.choir.noKey}</p>
    {/if}
  {/if}
</EffectSection>
