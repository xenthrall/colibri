<script lang="ts">
  import Slider from "$lib/components/ui/Slider.svelte";
  import type { NoteEditor } from "$lib/note-editor.svelte";
  import { NOTE_NAMES, SCALES } from "$lib/notes";
  import { pen } from "$lib/pen.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { Key, Scale } from "$lib/types";

  interface Props {
    editor: NoteEditor;
    songKey: Key | null;
  }

  let { editor, songKey }: Props = $props();

  const GRIDS: [ticks: number, name: string][] = [
    [960, "Negra"],
    [480, "Corchea"],
    [320, "Tresillo de corchea"],
    [240, "Semicorchea"],
    [120, "Fusa"],
  ];
  const scales = Object.entries(SCALES) as [Scale, { name: string }][];
  const selected = $derived(editor.selection.length);
  const velocity = $derived(editor.selection[0]?.velocity ?? pen.velocity);

  function setGrid(ticks: number) {
    pen.grid = ticks;
    pen.length = ticks;
  }
</script>

<select
  class="h-7 rounded-control bg-raised px-1.5 text-label"
  title="Cuadrícula de las notas y duración de las nuevas. Con Alt se ignora al arrastrar"
  aria-label="Cuadrícula de las notas"
  value={pen.grid}
  onchange={(event) => setGrid(Number(event.currentTarget.value))}
>
  {#each GRIDS as [ticks, name] (ticks)}<option value={ticks}>{name}</option>{/each}
</select>
<button
  type="button"
  class="h-7 rounded-control bg-raised px-2.5 text-label text-muted hover:bg-hover hover:text-ink disabled:pointer-events-none disabled:opacity-40"
  title="Ajustar a la cuadrícula las notas seleccionadas o, si no hay, todas"
  disabled={studio.isRecording || editor.notes.length === 0}
  onclick={() => editor.correct()}>Cuadrar</button
>

<div class="ml-3 flex items-center gap-1" role="group" aria-label="Tonalidad de la canción">
  <select
    class="h-7 rounded-control bg-raised px-1.5 text-label"
    title="Tonalidad de la canción: resalta las notas que combinan entre sí"
    aria-label="Nota principal"
    value={songKey?.root ?? "none"}
    onchange={(event) => {
      const { value } = event.currentTarget;
      const key = { scale: songKey?.scale ?? "minor", root: Number(value) };
      void studio.edit({ type: "setKey", key: value === "none" ? null : key });
    }}
  >
    <option value="none">Sin tonalidad</option>
    {#each NOTE_NAMES as name, root (root)}<option value={root}>{name}</option>{/each}
  </select>
  {#if songKey}
    <select
      class="h-7 rounded-control bg-raised px-1.5 text-label"
      title="Escala: qué notas acompañan a la principal"
      aria-label="Escala"
      value={songKey.scale}
      onchange={(event) => {
        const scale = event.currentTarget.value as Scale;
        void studio.edit({ type: "setKey", key: { ...songKey, scale } });
      }}
    >
      {#each scales as [scale, { name }] (scale)}<option value={scale}>{name}</option>{/each}
    </select>
    <label
      class="ml-1 flex items-center gap-1.5 text-label"
      title="Lo que escribas o muevas cae siempre en una nota de la tonalidad"
    >
      <input type="checkbox" class="accent-violet" bind:checked={pen.onlyKey} />
      Solo sus notas
    </label>
  {/if}
</div>

<div class="ml-3 w-28 min-w-16">
  <Slider
    label={selected ? "Intensidad de las notas seleccionadas" : "Intensidad de las notas nuevas"}
    min={1}
    max={127}
    step={1}
    value={velocity}
    resetTo={100}
    format={(value) => `Intensidad ${value}`}
    onslide={async (value) => editor.setVelocity(() => value)}
  />
</div>
<p class="ml-auto truncate text-label text-faint" role="status">
  {#if selected}{selected === 1 ? "1 nota seleccionada" : `${selected} notas seleccionadas`}{/if}
</p>
