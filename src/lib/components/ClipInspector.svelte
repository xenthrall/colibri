<script lang="ts">
  import Copy from "@lucide/svelte/icons/copy";
  import Scissors from "@lucide/svelte/icons/scissors";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import X from "@lucide/svelte/icons/x";
  import { studio } from "$lib/studio.svelte";
  import { formatClock, formatLength } from "$lib/time";
  import type { Clip, Track } from "$lib/types";
  import IconButton from "./IconButton.svelte";

  interface Props {
    clip: Clip;
    track: Track;
    sampleRate: number;
  }

  let { clip, track, sampleRate }: Props = $props();

  const values = $derived([
    ["Inicio", formatClock(clip.timelineStart, sampleRate)],
    ["Duración", formatLength(clip.length, sampleRate)],
    ["Fundido de entrada", formatLength(clip.fadeIn, sampleRate)],
    ["Fundido de salida", formatLength(clip.fadeOut, sampleRate)],
  ]);
</script>

<aside
  class="flex shrink-0 items-center gap-8 border-t-2 border-magenta bg-panel px-5 py-3"
  aria-label="Propiedades del clip"
>
  <div class="min-w-0">
    <h2 class="truncate font-semibold">{track.name}</h2>
    <p class="truncate text-label text-faint">{clip.source}</p>
  </div>

  <dl class="flex flex-1 gap-8">
    {#each values as [name, value] (name)}
      <div>
        <dt class="text-label whitespace-nowrap text-faint">{name}</dt>
        <dd class="digits text-body whitespace-nowrap">{value}</dd>
      </div>
    {/each}
  </dl>

  <div class="flex gap-1">
    <IconButton label="Dividir en el cursor (S)" onclick={() => studio.announce("Dividir", 4)}>
      <Scissors size={18} />
    </IconButton>
    <IconButton label="Duplicar (Ctrl+D)" onclick={() => studio.announce("Duplicar", 4)}>
      <Copy size={18} />
    </IconButton>
    <IconButton label="Eliminar (Supr)" onclick={() => studio.announce("Eliminar", 4)}>
      <Trash2 size={18} />
    </IconButton>
    <IconButton
      label="Quitar la selección (Esc)"
      onclick={() => (studio.selectedClipId = null)}
    >
      <X size={18} />
    </IconButton>
  </div>
</aside>
