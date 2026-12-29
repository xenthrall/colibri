<script lang="ts">
  import Copy from "@lucide/svelte/icons/copy";
  import Scissors from "@lucide/svelte/icons/scissors";
  import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import X from "@lucide/svelte/icons/x";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import SecondsField from "$lib/components/ui/SecondsField.svelte";
  import TextButton from "$lib/components/ui/TextButton.svelte";
  import { visibleLength } from "$lib/dragging";
  import { formatBar, ticksPerBar } from "$lib/music";
  import { studio } from "$lib/studio.svelte";
  import { formatLength } from "$lib/time";
  import type { Clip, Project, Track } from "$lib/types";

  type Selection = NonNullable<typeof studio.selection>;
  let { selection, project }: { selection: Selection; project: Project } = $props();

  const bars = (ticks: number) =>
    (ticks / ticksPerBar(project.tempo)).toFixed(2).replace(/\.?0+$/, "").replace(".", ",");
</script>

{#snippet audioFields(clip: Clip, track: Track)}
  <SecondsField
    label="Inicio"
    samples={clip.timelineStart}
    sampleRate={project.sampleRate}
    onchange={(timelineStart) =>
      studio.edit({ type: "moveClip", clip: clip.id, track: track.id, timelineStart })}
  />
  <SecondsField
    label="Fundido de entrada"
    samples={visibleLength(clip.fadeIn)}
    sampleRate={project.sampleRate}
    onchange={(length) => studio.edit({ type: "setFadeIn", clip: clip.id, length })}
  />
  <SecondsField
    label="Fundido de salida"
    samples={visibleLength(clip.fadeOut)}
    sampleRate={project.sampleRate}
    onchange={(length) => studio.edit({ type: "setFadeOut", clip: clip.id, length })}
  />
{/snippet}

<aside
  class="flex shrink-0 items-center gap-6 border-t-2 border-magenta bg-panel px-5 py-2.5"
  aria-label="Propiedades del clip"
>
  <div class="min-w-0 flex-1">
    {#if selection.type === "audio"}
      <h2 class="truncate font-semibold">{selection.clip.source.replace(/\.wav$/, "")}</h2>
      <p class="truncate text-label text-faint">
        {selection.track.name}, {formatLength(selection.clip.length, project.sampleRate)}
      </p>
    {:else}
      <h2 class="truncate font-semibold">{selection.pattern.name}</h2>
      <p class="truncate text-label text-faint">
        {selection.track.name}, desde el compás {formatBar(selection.clip.start, project.tempo)},
        dura {bars(selection.clip.length)}
        {selection.clip.length === ticksPerBar(project.tempo) ? "compás" : "compases"}
      </p>
    {/if}
  </div>

  {#if selection.type === "audio"}
    {@render audioFields(selection.clip, selection.track)}
  {:else if !studio.editor}
    {const { track, pattern } = $derived(selection)}
    <TextButton onclick={() => studio.openEditor(track.id, pattern.id)}>
      <SlidersHorizontal size={16} /> {pattern.kind === "drums" ? "Editar patrón" : "Abrir sintetizador"}
    </TextButton>
  {/if}

  <div class="flex gap-1">
    <IconButton label="Dividir en el cursor (S)" onclick={studio.splitSelected}>
      <Scissors size={18} />
    </IconButton>
    <IconButton label="Duplicar (Ctrl+D)" onclick={studio.duplicateSelected}>
      <Copy size={18} />
    </IconButton>
    <IconButton label="Eliminar (Supr)" onclick={studio.deleteSelected}>
      <Trash2 size={18} />
    </IconButton>
    <IconButton label="Quitar la selección (Esc)" onclick={() => (studio.selectedClipId = null)}>
      <X size={18} />
    </IconButton>
  </div>
</aside>
