<script lang="ts">
  import Copy from "@lucide/svelte/icons/copy";
  import Scissors from "@lucide/svelte/icons/scissors";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import X from "@lucide/svelte/icons/x";
  import { visibleLength } from "$lib/dragging";
  import { studio } from "$lib/studio.svelte";
  import { formatLength } from "$lib/time";
  import type { Clip, Track } from "$lib/types";
  import IconButton from "./IconButton.svelte";
  import SecondsField from "./SecondsField.svelte";

  interface Props {
    clip: Clip;
    track: Track;
    sampleRate: number;
  }

  let { clip, track, sampleRate }: Props = $props();
</script>

<aside
  class="flex shrink-0 items-center gap-6 border-t-2 border-magenta bg-panel px-5 py-2.5"
  aria-label="Propiedades del clip"
>
  <div class="min-w-0 flex-1">
    <h2 class="truncate font-semibold">{clip.source.replace(/\.wav$/, "")}</h2>
    <p class="truncate text-label text-faint">
      {track.name}, {formatLength(clip.length, sampleRate)}
    </p>
  </div>

  <SecondsField
    label="Inicio"
    samples={clip.timelineStart}
    {sampleRate}
    onchange={(timelineStart) =>
      studio.edit({ type: "moveClip", clip: clip.id, track: track.id, timelineStart })}
  />
  <SecondsField
    label="Fundido de entrada"
    samples={visibleLength(clip.fadeIn)}
    {sampleRate}
    onchange={(length) => studio.edit({ type: "setFadeIn", clip: clip.id, length })}
  />
  <SecondsField
    label="Fundido de salida"
    samples={visibleLength(clip.fadeOut)}
    {sampleRate}
    onchange={(length) => studio.edit({ type: "setFadeOut", clip: clip.id, length })}
  />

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
