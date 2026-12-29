<script lang="ts">
  import KeyPicker from "$lib/components/pattern/KeyPicker.svelte";
  import Slider from "$lib/components/ui/Slider.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import type { NoteEditor } from "$lib/note-editor.svelte";
  import { pen } from "$lib/pen.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { Key } from "$lib/types";

  interface Props {
    editor: NoteEditor;
    songKey: Key | null;
  }

  let { editor, songKey }: Props = $props();

  const grids = $derived<[ticks: number, name: string][]>([
    [960, t.notes.grids.quarter],
    [480, t.notes.grids.eighth],
    [320, t.notes.grids.eighthTriplet],
    [240, t.notes.grids.sixteenth],
    [120, t.notes.grids.thirtySecond],
  ]);
  const selected = $derived(editor.selection.length);
  const velocity = $derived(editor.selection[0]?.velocity ?? pen.velocity);

  function setGrid(ticks: number) {
    pen.grid = ticks;
    pen.length = ticks;
  }
</script>

<select
  class="h-7 rounded-control bg-raised px-1.5 text-label"
  title={t.piano.gridHint}
  aria-label={t.piano.gridLabel}
  value={pen.grid}
  onchange={(event) => setGrid(Number(event.currentTarget.value))}
>
  {#each grids as [ticks, name] (ticks)}<option value={ticks}>{name}</option>{/each}
</select>
<button
  type="button"
  class="h-7 rounded-control bg-raised px-2.5 text-label text-muted hover:bg-hover hover:text-ink disabled:pointer-events-none disabled:opacity-40"
  title={t.piano.correctHint}
  disabled={studio.isRecording || editor.notes.length === 0}
  onclick={() => editor.correct()}>{t.piano.correct}</button
>

<div class="ml-3 flex items-center gap-1" role="group" aria-label={t.piano.key}>
  <KeyPicker {songKey} />
  {#if songKey}
    <label
      class="ml-1 flex items-center gap-1.5 text-label"
      title={t.piano.onlyKeyHint}
    >
      <input type="checkbox" class="accent-violet" bind:checked={pen.onlyKey} />
      {t.piano.onlyKey}
    </label>
  {/if}
</div>

<div class="ml-3 w-48 min-w-36">
  <Slider
    name={t.piano.velocity}
    label={selected ? t.piano.velocitySelected : t.piano.velocityNew}
    min={1}
    max={127}
    step={1}
    value={velocity}
    resetTo={100}
    format={String}
    onslide={async (value) => editor.setVelocity(() => value)}
  />
</div>
<p class="ml-auto truncate text-label text-faint" role="status">
  {#if selected}{t.piano.selected(selected)}{/if}
</p>
