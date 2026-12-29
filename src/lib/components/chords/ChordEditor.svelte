<!-- A pattern of chords: which ones, and how the right hand plays them. -->
<script lang="ts">
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import ChordLane from "$lib/components/chords/ChordLane.svelte";
  import StrumRow from "$lib/components/chords/StrumRow.svelte";
  import Choices from "$lib/components/ui/Choices.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import KeyPicker from "$lib/components/pattern/KeyPicker.svelte";
  import { keyboard } from "$lib/keyboard.svelte";
  import { patternLength, TICKS_PER_STEP, ticksPerBar, ticksPerBeat } from "$lib/music";
  import { NOTE_NAMES } from "$lib/notes";
  import {
    CHORD_KINDS,
    chordLabel,
    chordsOf,
    chordTitle,
    inBars,
    progressionsOf,
    rhythm,
    RHYTHM_NAMES,
    STROKES,
    strokesOf,
  } from "$lib/strumming";
  import { studio } from "$lib/studio.svelte";
  import type { Chord, ChordKind, Pattern, Project, Stroke, Strumming } from "$lib/types";

  interface Props {
    pattern: Pattern;
    strumming: Strumming;
    project: Project;
  }

  let { pattern, strumming, project }: Props = $props();

  const CAPOS = [1, 2, 3, 4, 5, 6, 7];
  const brushes = Object.entries(STROKES) as [Exclude<Stroke, "rest">, { name: string }][];
  const kinds = Object.entries(CHORD_KINDS) as [ChordKind, { suffix: string; name: string }][];

  const bar = $derived(ticksPerBar(project.tempo));
  const beat = $derived(ticksPerBeat(project.tempo));
  const steps = $derived(bar / TICKS_PER_STEP);
  const length = $derived(patternLength(pattern, project.tempo));
  const suggested = $derived(chordsOf(project.key));
  const progressions = $derived(progressionsOf(project.key));
  const strokes = $derived(strokesOf(strumming.strokes, steps));

  let wanted = $state(0);
  // The pattern can get shorter.
  const cursor = $derived(wanted < length ? wanted : 0);
  const current = $derived(strumming.chords.findLast(({ start }) => start < cursor + beat));
  /** Whether it begins in the chosen beat, even if the beats changed later. */
  const here = $derived(current !== undefined && current.start >= cursor);
  const elsewhere = $derived(
    strumming.chords.filter(({ start }) => start < cursor || start >= cursor + beat),
  );
  let other = $state<Chord>({ root: 0, kind: "seventh" });
  let brush = $state<Exclude<Stroke, "rest">>("down");

  const change = (changes: Partial<Strumming>) =>
    studio.edit({
      type: "setStrumming",
      pattern: pattern.id,
      strumming: { ...strumming, ...changes },
    });

  /** Writes a chord and goes to the next bar, ready for another one. */
  async function place(chord: Chord) {
    keyboard.strum(chord, strumming.capo);
    const start = cursor;
    if (await change({ chords: [...elsewhere, { start, chord }] })) {
      wanted = ((Math.floor(start / bar) + 1) * bar) % length;
    }
  }

  const remove = () => {
    if (here) return change({ chords: elsewhere });
  };

  const useProgression = (name: string) =>
    change({
      chords: [
        ...inBars(progressions[name], pattern.bars, bar),
        ...strumming.chords.filter(({ start }) => start >= length),
      ],
    });

  function write(step: number, stroke: Stroke) {
    // Keeps what waits beyond a bar that became shorter.
    const written = [...strokes, ...strumming.strokes.slice(steps)];
    written[step] = stroke;
    void change({ strokes: written });
  }

  const same = (a: Chord, b?: Chord) => a.root === b?.root && a.kind === b.kind;
</script>

<ChordLane
  chords={strumming.chords}
  {length}
  tempo={project.tempo}
  {cursor}
  onmove={(tick) => (wanted = tick)}
  onremove={remove}
/>

<fieldset class="contents" disabled={studio.isRecording}>
  <div class="flex shrink-0 flex-wrap items-center gap-x-1.5 gap-y-2">
    <KeyPicker songKey={project.key} />
    <div class="ml-2 flex flex-wrap gap-1.5" role="group" aria-label="Acordes de la tonalidad">
      {#each suggested as chord (chord.root)}
        <button
          type="button"
          class={[
            "h-8 min-w-12 rounded-control px-2.5 font-semibold transition-colors",
            here && same(chord, current?.chord)
              ? "bg-violet text-on-violet"
              : "bg-raised hover:bg-hover",
          ]}
          title="Poner {chordTitle(chord)} en el lugar elegido"
          onclick={() => place(chord)}>{chordLabel(chord)}</button
        >
      {/each}
    </div>
    <div class="ml-2 flex items-center gap-1" role="group" aria-label="Otro acorde">
      <select
        class="h-7 rounded-control bg-raised px-1.5 text-label"
        aria-label="Nota del acorde"
        title="Nota del acorde"
        bind:value={other.root}
      >
        {#each NOTE_NAMES as name, root (root)}<option value={root}>{name}</option>{/each}
      </select>
      <select
        class="h-7 w-24 rounded-control bg-raised px-1.5 text-label"
        aria-label="Tipo de acorde"
        title="Tipo de acorde"
        bind:value={other.kind}
      >
        {#each kinds as [kind, { suffix, name }] (kind)}
          <option value={kind}>{suffix ? `${suffix} (${name})` : name}</option>
        {/each}
      </select>
      <button
        type="button"
        class="h-7 rounded-control bg-raised px-2.5 text-label font-semibold hover:bg-hover"
        title="Poner {chordTitle(other)} en el lugar elegido"
        onclick={() => place({ ...other })}>Poner</button
      >
    </div>
    <IconButton label="Quitar el acorde de este lugar (Supr)" disabled={!here} onclick={remove}>
      <Trash2 size={16} />
    </IconButton>
  </div>

  <div class="flex shrink-0 flex-wrap items-center gap-x-5 gap-y-2">
    <div class="flex items-center gap-2">
      <span class="text-label text-muted">Progresión</span>
      <Choices
        label="Progresión"
        options={Object.fromEntries(Object.keys(progressions).map((name) => [name, name]))}
        hint={(name) => `Cambiar los acordes por ${progressions[name].map(chordLabel).join(", ")}`}
        onchoose={useProgression}
      />
    </div>
    <div class="flex items-center gap-2">
      <span class="text-label text-muted">Ritmo</span>
      <Choices
        label="Ritmo"
        options={RHYTHM_NAMES}
        hint={(name) => `Cambiar el rasgueo por el de ${name.toLowerCase()}`}
        onchoose={(name) => change({ strokes: rhythm(name, steps) })}
      />
    </div>
    <select
      class="h-7 rounded-control bg-raised px-1.5 text-label"
      aria-label="Cejilla"
      title="Cejilla: los mismos acordes con otras posiciones, más agudas"
      value={strumming.capo}
      onchange={(event) => change({ capo: Number(event.currentTarget.value) })}
    >
      <option value={0}>Sin cejilla</option>
      {#each CAPOS as fret (fret)}<option value={fret}>Cejilla en el traste {fret}</option>{/each}
    </select>
  </div>

  <div class="flex shrink-0 flex-col gap-2">
    <StrumRow {strokes} {brush} onwrite={write} />
    <Choices
      label="Qué escribe un clic en el rasgueo"
      options={Object.fromEntries(brushes.map(([stroke, { name }]) => [stroke, name])) as Record<
        Exclude<Stroke, "rest">,
        string
      >}
      chosen={brush}
      hint={(name) => brushes.map(([key]) => STROKES[key]).find((one) => one.name === name)?.hint ?? name}
      onchoose={(stroke) => (brush = stroke)}
    />
  </div>
</fieldset>
