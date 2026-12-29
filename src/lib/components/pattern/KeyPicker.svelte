<!-- The key of the song, which guides every editor of notes and chords. -->
<script lang="ts">
  import { NOTE_NAMES, SCALES } from "$lib/notes";
  import { studio } from "$lib/studio.svelte";
  import type { Key, Scale } from "$lib/types";

  let { songKey }: { songKey: Key | null } = $props();

  const scales = Object.entries(SCALES) as [Scale, { name: string }][];
</script>

<select
  class="h-7 rounded-control bg-raised px-1.5 text-label"
  title="Tonalidad de la canción: qué notas y acordes combinan entre sí"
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
{/if}
