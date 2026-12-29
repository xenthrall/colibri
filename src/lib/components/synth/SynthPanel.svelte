<script lang="ts">
  import PianoRoll from "$lib/components/piano/PianoRoll.svelte";
  import PatternBar from "$lib/components/pattern/PatternBar.svelte";
  import EnvelopeControls from "$lib/components/synth/EnvelopeControls.svelte";
  import Knobs from "$lib/components/synth/Knobs.svelte";
  import SynthControl from "$lib/components/synth/SynthControl.svelte";
  import { studio } from "$lib/studio.svelte";
  import { formatFrequency, formatPercent, MELODIES, PRESETS, WAVES } from "$lib/synth";
  import type { Pattern, Project, Synth, SynthPreset, Track, Wave } from "$lib/types";

  interface Props {
    track: Track;
    pattern: Pattern;
    synth: Synth;
    project: Project;
  }

  let { track, pattern, synth, project }: Props = $props();

  let view = $state<"notes" | "sound">("notes");

  const views = [
    ["notes", "Notas", "Escribir la melodía"],
    ["sound", "Sonido", "Elegir y ajustar cómo suena"],
  ] as const;
  const presets = Object.entries(PRESETS) as [SynthPreset, string][];
  const waves = Object.entries(WAVES) as [Wave, string][];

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
      title="Forma de la onda: de la más suave (seno) a la más brillante (sierra)"
      {value}
      onchange={(event) => onchange(event.currentTarget.value as Wave)}
    >
      {#each waves as [wave, label] (wave)}<option value={wave}>{label}</option>{/each}
    </select>
  </label>
{/snippet}

<section
  class={[
    "flex shrink-0 flex-col gap-3 overflow-y-auto border-t-2 border-violet bg-panel px-4 pt-2.5 pb-3",
    view === "notes" ? "h-[60%]" : "max-h-[55%]",
  ]}
  style:--track={`var(--color-track-${track.color})`}
  aria-label="Sintetizador de {track.name}"
>
  <PatternBar {pattern} {project} examples={MELODIES} closeLabel="Cerrar el sintetizador">
    <div
      class="ml-3 flex shrink-0 rounded-control bg-raised p-0.5"
      role="group"
      aria-label="Qué editar"
    >
      {#each views as [value, name, hint] (value)}
        <button
          type="button"
          class="h-7 rounded-[6px] px-3 {value === view
            ? 'bg-violet text-on-violet'
            : 'text-muted hover:text-ink'}"
          title={hint}
          aria-pressed={value === view}
          onclick={() => (view = value)}>{name}</button
        >
      {/each}
    </div>
  </PatternBar>

  {#if view === "notes"}
    {#key pattern.id}<PianoRoll {track} {pattern} {project} />{/key}
  {:else}
    <div class="flex flex-wrap gap-1.5" role="group" aria-label="Sonido">
      {#each presets as [preset, name] (preset)}
        <button
          type="button"
          class={[
            "h-8 rounded-control px-3 font-semibold transition-colors",
            preset === synth.preset
              ? "bg-violet text-on-violet"
              : "bg-raised text-muted hover:bg-hover hover:text-ink",
          ]}
          title="Usar el sonido {name}. Los ajustes de abajo vuelven a los suyos"
          aria-pressed={preset === synth.preset}
          onclick={() => studio.edit({ type: "setSynthPreset", track: track.id, preset })}
          >{name}</button
        >
      {/each}
    </div>

    <div class="grid grid-cols-4 gap-x-8">
      <Knobs title="Osciladores" hint="De dónde sale el sonido">
        {@render waveField("Onda 1", synth.first, (first) => change({ first }))}
        {@render waveField("Onda 2", synth.second, (second) => change({ second }))}
        <SynthControl
          name="Mezcla"
          hint="Cuánto se oye la onda 2 en lugar de la 1"
          value={synth.blend}
          min={0}
          max={1}
          resetTo={0.5}
          format={formatPercent}
          onslide={(blend) => change({ blend })}
        />
        <SynthControl
          name="Intervalo"
          hint="Distancia de la onda 2 a la 1. Doce semitonos son una octava"
          value={synth.interval}
          min={-24}
          max={36}
          step={1}
          resetTo={0}
          format={(semitones) => `${semitones > 0 ? "+" : ""}${semitones} st`}
          onslide={(interval) => change({ interval })}
        />
        <SynthControl
          name="Desafinación"
          hint="Desafina un poco la onda 2 para engordar el sonido"
          value={synth.detune}
          min={0}
          max={50}
          step={0.5}
          resetTo={0}
          format={(cents) => `${cents.toFixed(1).replace(".", ",")} cts`}
          onslide={(detune) => change({ detune })}
        />
        <SynthControl
          name="Modulación"
          hint="La onda 2 sacude a la 1: da sonidos de campana y de metal"
          value={synth.modulation}
          min={0}
          max={1}
          resetTo={0}
          format={formatPercent}
          onslide={(modulation) => change({ modulation })}
        />
      </Knobs>

      <Knobs title="Filtro" hint="Quita brillo al sonido">
        <SynthControl
          name="Brillo"
          hint="Frecuencia desde la que el filtro apaga el sonido"
          value={synth.cutoff}
          min={40}
          max={16000}
          resetTo={2000}
          proportions
          format={formatFrequency}
          onslide={(cutoff) => change({ cutoff })}
        />
        <SynthControl
          name="Resonancia"
          hint="Resalta el punto donde corta el filtro"
          value={synth.resonance}
          min={0}
          max={1}
          resetTo={0.1}
          format={formatPercent}
          onslide={(resonance) => change({ resonance })}
        />
        <SynthControl
          name="Recorrido"
          hint="Cuánto abre el filtro la evolución del tono, en octavas"
          value={synth.sweep}
          min={0}
          max={6}
          step={0.1}
          resetTo={0}
          format={(octaves) => `${octaves.toFixed(1).replace(".", ",")} oct`}
          onslide={(sweep) => change({ sweep })}
        />
      </Knobs>

      <Knobs title="Volumen" hint="Cómo cambia el volumen durante la nota">
        <EnvelopeControls
          subject="el volumen"
          envelope={synth.volume}
          onchange={(volume) => change({ volume })}
        />
      </Knobs>

      <Knobs title="Tono" hint="Cómo cambian el filtro y la modulación durante la nota">
        <EnvelopeControls
          subject="el tono"
          envelope={synth.tone}
          onchange={(tone) => change({ tone })}
        />
      </Knobs>
    </div>
  {/if}
</section>
