<script lang="ts">
  import EnvelopeControls from "$lib/components/synth/EnvelopeControls.svelte";
  import Knobs from "$lib/components/ui/Knobs.svelte";
  import NamedSlider from "$lib/components/ui/NamedSlider.svelte";
  import { entriesOf, t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import { formatDecimal, formatFrequency, formatPercent, formatTime } from "$lib/units";
  import type { Synth, Track, Vowel, Wave } from "$lib/types";

  let { track, synth }: { track: Track; synth: Synth } = $props();

  const vowels: Vowel[] = ["a", "e", "i", "o", "u"];
  const waves = $derived(entriesOf(t.synth.waves));

  const change = (changes: Partial<Synth>) =>
    studio.editContinuously({
      type: "setSynth",
      track: track.id,
      synth: { ...synth, ...changes },
    });
</script>

{#snippet waveField(name: string, value: Wave, onchange: (wave: Wave) => unknown)}
  <label class="min-w-0">
    <span class="mb-0.5 block text-label text-muted">{name}</span>
    <select
      class="h-7 w-full rounded-control bg-raised px-1.5 text-label"
      title={t.synth.waveHint}
      {value}
      onchange={(event) => onchange(event.currentTarget.value as Wave)}
    >
      {#each waves as [wave, label] (wave)}<option value={wave}>{label}</option>{/each}
    </select>
  </label>
{/snippet}

<div class="grid grid-cols-[repeat(auto-fit,minmax(9.5rem,1fr))] gap-x-6 gap-y-4">
  <Knobs title={t.synth.oscillators} hint={t.synth.oscillatorsHint}>
    {@render waveField(t.synth.wave1, synth.first, (first) => change({ first }))}
    {@render waveField(t.synth.wave2, synth.second, (second) => change({ second }))}
    <NamedSlider
      name={t.synth.mix}
      hint={t.synth.mixHint}
      value={synth.blend}
      min={0}
      max={1}
      resetTo={0.5}
      format={formatPercent}
      onslide={(blend) => change({ blend })}
    />
    <NamedSlider
      name={t.synth.interval}
      hint={t.synth.intervalHint}
      value={synth.interval}
      min={-24}
      max={36}
      step={1}
      resetTo={0}
      format={(semitones) => `${semitones > 0 ? "+" : ""}${semitones} st`}
      onslide={(interval) => change({ interval })}
    />
    <NamedSlider
      name={t.synth.detune}
      hint={t.synth.detuneHint}
      value={synth.detune}
      min={0}
      max={50}
      step={0.5}
      resetTo={0}
      format={(cents) => `${formatDecimal(cents, 1)} cts`}
      onslide={(detune) => change({ detune })}
    />
    <NamedSlider
      name={t.synth.modulation}
      hint={t.synth.modulationHint}
      value={synth.modulation}
      min={0}
      max={1}
      resetTo={0}
      format={formatPercent}
      onslide={(modulation) => change({ modulation })}
    />
  </Knobs>

  <Knobs title={t.synth.filter} hint={t.synth.filterHint}>
    <NamedSlider
      name={t.synth.brightness}
      hint={t.synth.brightnessHint}
      value={synth.cutoff}
      min={40}
      max={16000}
      resetTo={2000}
      proportions
      format={formatFrequency}
      onslide={(cutoff) => change({ cutoff })}
    />
    <NamedSlider
      name={t.synth.resonance}
      hint={t.synth.resonanceHint}
      value={synth.resonance}
      min={0}
      max={1}
      resetTo={0.1}
      format={formatPercent}
      onslide={(resonance) => change({ resonance })}
    />
    <NamedSlider
      name={t.synth.sweep}
      hint={t.synth.sweepHint}
      value={synth.sweep}
      min={0}
      max={6}
      step={0.1}
      resetTo={0}
      format={(octaves) => `${formatDecimal(octaves, 1)} oct`}
      onslide={(sweep) => change({ sweep })}
    />
    <label class="min-w-0">
      <span class="mb-0.5 block text-label text-muted">{t.synth.vowel}</span>
      <select
        class="h-7 w-full rounded-control bg-raised px-1.5 text-label"
        title={t.synth.vowelHint}
        value={synth.vowel ?? ""}
        onchange={(event) => change({ vowel: (event.currentTarget.value || null) as Vowel | null })}
      >
        <option value="">{t.synth.noVowel}</option>
        {#each vowels as vowel (vowel)}<option value={vowel}>{vowel.toUpperCase()}</option>{/each}
      </select>
    </label>
    <NamedSlider
      name={t.synth.drive}
      hint={t.synth.driveHint}
      value={synth.drive}
      min={0}
      max={1}
      resetTo={0}
      format={formatPercent}
      onslide={(drive) => change({ drive })}
    />
  </Knobs>

  <Knobs title={t.synth.pitch} hint={t.synth.pitchHint}>
    <NamedSlider
      name={t.synth.punch}
      hint={t.synth.punchHint}
      value={synth.punch}
      min={0}
      max={36}
      step={1}
      resetTo={0}
      format={(semitones) => `${semitones} st`}
      onslide={(punch) => change({ punch })}
    />
    <NamedSlider
      name={t.synth.glide}
      hint={t.synth.glideHint}
      value={synth.glide}
      min={0}
      max={1}
      step={0.01}
      resetTo={0}
      format={formatTime}
      onslide={(glide) => change({ glide })}
    />
    <NamedSlider
      name={t.synth.vibrato}
      hint={t.synth.vibratoHint}
      value={synth.vibrato}
      min={0}
      max={1}
      resetTo={0}
      format={formatPercent}
      onslide={(vibrato) => change({ vibrato })}
    />
  </Knobs>

  <Knobs title={t.synth.volume} hint={t.synth.volumeHint}>
    <EnvelopeControls
      subject={t.synth.theVolume}
      envelope={synth.volume}
      onchange={(volume) => change({ volume })}
    />
  </Knobs>

  <Knobs title={t.synth.tone} hint={t.synth.toneHint}>
    <EnvelopeControls
      subject={t.synth.theTone}
      envelope={synth.tone}
      onchange={(tone) => change({ tone })}
    />
  </Knobs>
</div>
