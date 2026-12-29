<!-- Phase 1 only. Remove it, together with `Preview`, when recording works. -->
<script lang="ts">
  import { studio, type Preview } from "$lib/studio.svelte";

  const previews: [Preview, string][] = [
    ["tracks", "Con pistas"],
    ["recording", "Grabando"],
    ["no-microphone", "Sin micrófono"],
    ["no-tracks", "Sin pistas"],
    ["no-project", "Sin proyecto"],
    ["error", "Error"],
  ];
</script>

<div
  class="flex h-9 shrink-0 items-center gap-1 bg-raised px-5 text-label text-muted"
  role="group"
  aria-label="Estados de ejemplo"
>
  <p class="mr-auto truncate">
    <strong class="text-cream">Datos de ejemplo.</strong> Todavía no se graba ni se reproduce nada.
  </p>
  <span class="mr-1 whitespace-nowrap">Ver estado:</span>
  {#each previews as [preview, name] (preview)}
    <button
      type="button"
      class="rounded-control px-2 py-1 font-medium whitespace-nowrap hover:bg-hover hover:text-cream aria-pressed:bg-violet-dim aria-pressed:text-cream"
      aria-pressed={studio.preview === preview}
      onclick={() => studio.showPreview(preview)}>{name}</button
    >
  {/each}
</div>
