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
  import { t } from "$lib/i18n/index.svelte";
  import { keyboard } from "$lib/keyboard.svelte";
  import { MELODIES } from "$lib/melodic";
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
      ? (["notes", t.melodic.chords, t.melodic.chordsHint] as const)
      : (["notes", t.melodic.notes, t.melodic.notesHint] as const),
    ["sound", t.melodic.sound, t.melodic.soundHint] as const,
  ]);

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

<PatternBar {pattern} {project} examples={MELODIES} closeLabel={t.melodic.close}>
  <div
    class="ml-3 flex shrink-0 rounded-control bg-raised p-0.5"
    role="group"
    aria-label={t.melodic.whatToEdit}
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
      ? t.melodic.playingHint
      : t.melodic.playHint}
    aria-pressed={keyboard.on}
    onclick={keyboard.toggle}
  >
    <Piano size={16} /> {t.melodic.play}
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
      label={t.melodic.piano}
      options={t.melodic.pianos}
      chosen={instrument.type === "piano" ? instrument.preset : null}
      hint={t.melodic.chooseSound}
      onchoose={(preset) => studio.choosePiano(track.id, preset)}
    />
    <Choices
      label={t.melodic.guitar}
      options={t.melodic.guitars}
      chosen={instrument.type === "guitar" ? instrument.preset : null}
      hint={t.melodic.chooseSound}
      onchoose={(preset) => studio.chooseGuitar(track.id, preset)}
    />
    <Choices
      label={t.melodic.synth}
      options={t.melodic.synths}
      chosen={instrument.type === "synth" ? instrument.preset : null}
      hint={t.melodic.chooseSound}
      onchoose={(preset) => studio.edit({ type: "setSynthPreset", track: track.id, preset })}
    />
  </div>
  {#if instrument.type === "synth"}
    <SynthSound {track} synth={instrument} />
  {:else}
    <RecordedSound {track} {instrument} />
  {/if}
{/if}
