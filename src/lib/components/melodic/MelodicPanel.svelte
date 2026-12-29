<!-- The editor of any instrument that plays notes: its melody and its sound. -->
<script lang="ts">
  import Piano from "@lucide/svelte/icons/piano";
  import ChordEditor from "$lib/components/chords/ChordEditor.svelte";
  import PlayBar from "$lib/components/melodic/PlayBar.svelte";
  import RecordedSound from "$lib/components/melodic/RecordedSound.svelte";
  import PatternBar from "$lib/components/pattern/PatternBar.svelte";
  import PianoRoll from "$lib/components/piano/PianoRoll.svelte";
  import SynthSound from "$lib/components/synth/SynthSound.svelte";
  import Choices from "$lib/components/ui/Choices.svelte";
  import { keyboard } from "$lib/keyboard.svelte";
  import { GUITAR_PRESETS, MELODIES, PIANO_PRESETS, PRESETS } from "$lib/melodic";
  import { studio } from "$lib/studio.svelte";
  import type { Melodic, Pattern, Project, Track } from "$lib/types";

  interface Props {
    track: Track;
    pattern: Pattern;
    instrument: Melodic;
    project: Project;
  }

  let { track, pattern, instrument, project }: Props = $props();

  let view = $state<"notes" | "sound">("notes");

  const views = $derived([
    pattern.strumming
      ? (["notes", "Acordes", "Escribir los acordes y el rasgueo"] as const)
      : (["notes", "Notas", "Escribir la melodía"] as const),
    ["sound", "Sonido", "Elegir y ajustar cómo suena"] as const,
  ]);
  const hint = (name: string) => `Usar el sonido ${name}. Los ajustes de abajo vuelven a los suyos`;

  // The same track is another object after each edit; its number is not.
  const id = $derived(track.id);

  // No note is left sounding in an instrument that is no longer open.
  $effect(() => {
    void id;
    return keyboard.releaseAll;
  });
  $effect(() => {
    void id;
    if (keyboard.on) keyboard.wake();
  });
</script>

<PatternBar {pattern} {project} examples={MELODIES} closeLabel="Cerrar el instrumento">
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
  <button
    type="button"
    class={[
      "flex h-8 shrink-0 items-center gap-1.5 rounded-control px-2.5 font-semibold",
      keyboard.on ? "bg-violet text-on-violet" : "bg-raised text-muted hover:text-ink",
    ]}
    title={keyboard.on
      ? "Las letras son notas. Clic para que vuelvan a ser atajos (P o Esc)"
      : "Tocar con las letras del teclado (P)"}
    aria-pressed={keyboard.on}
    onclick={keyboard.toggle}
  >
    <Piano size={16} /> Tocar
  </button>
</PatternBar>

{#if keyboard.on}<PlayBar />{/if}

{#if view === "notes" && pattern.strumming}
  {#key pattern.id}
    <ChordEditor {pattern} strumming={pattern.strumming} {project} />
  {/key}
{:else if view === "notes"}
  {#key pattern.id}<PianoRoll {track} {pattern} {project} />{/key}
{:else}
  <div class="flex flex-wrap items-center gap-x-6 gap-y-2">
    <Choices
      label="Piano"
      options={PIANO_PRESETS}
      chosen={instrument.type === "piano" ? instrument.preset : null}
      {hint}
      onchoose={(preset) => studio.choosePiano(track.id, preset)}
    />
    <Choices
      label="Guitarra"
      options={GUITAR_PRESETS}
      chosen={instrument.type === "guitar" ? instrument.preset : null}
      {hint}
      onchoose={(preset) => studio.chooseGuitar(track.id, preset)}
    />
    <Choices
      label="Sintetizador"
      options={PRESETS}
      chosen={instrument.type === "synth" ? instrument.preset : null}
      {hint}
      onchoose={(preset) => studio.edit({ type: "setSynthPreset", track: track.id, preset })}
    />
  </div>
  {#if instrument.type === "synth"}
    <SynthSound {track} synth={instrument} />
  {:else}
    <RecordedSound {track} {instrument} />
  {/if}
{/if}
