<script lang="ts">
  import Grid from "@lucide/svelte/icons/grid-3x3";
  import Keyboard from "@lucide/svelte/icons/keyboard";
  import Magnet from "@lucide/svelte/icons/magnet";
  import ZoomIn from "@lucide/svelte/icons/zoom-in";
  import ZoomOut from "@lucide/svelte/icons/zoom-out";
  import { SHORTCUTS } from "$lib/shortcuts";
  import { studio } from "$lib/studio.svelte";
  import IconButton from "./IconButton.svelte";
  import Popover from "./Popover.svelte";
</script>

<footer
  class="flex h-(--statusbar-height) shrink-0 items-center gap-1 border-t border-line bg-panel px-3 text-label"
>
  <IconButton
    label={studio.settings?.snap
      ? "Los clips se ajustan a la cuadrícula. Clic para moverlos libres"
      : "Los clips se mueven libres. Clic para ajustarlos a la cuadrícula"}
    pressed={studio.settings?.snap ?? false}
    onclick={() => studio.changeSettings({ snap: !studio.settings?.snap })}
  >
    <Magnet size={16} />
  </IconButton>
  <IconButton
    label={studio.showGrid ? "Ocultar la cuadrícula" : "Mostrar la cuadrícula"}
    pressed={studio.showGrid}
    onclick={() => (studio.showGrid = !studio.showGrid)}
  >
    <Grid size={16} />
  </IconButton>
  <Popover label="Atajos de teclado">
    {#snippet trigger()}<Keyboard size={17} />{/snippet}
    <dl class="grid grid-cols-[auto_1fr] gap-x-5 gap-y-1.5 p-3 text-body">
      {#each SHORTCUTS as [keys, action] (keys)}
        <dt class="font-semibold">{keys}</dt>
        <dd class="text-muted">{action}</dd>
      {/each}
    </dl>
  </Popover>

  <p class="min-w-0 flex-1 truncate px-2 text-muted" role="status">{studio.busy}</p>

  {#if studio.project}
    <span class="digits px-2 text-faint" title="Frecuencia de muestreo del proyecto">
      {studio.project.sampleRate.toLocaleString("es-CO")} Hz
    </span>
  {/if}
  <IconButton
    label="Alejar (Ctrl+rueda)"
    onclick={() => studio.zoomTo(studio.pixelsPerSecond / 1.5)}
  >
    <ZoomOut size={16} />
  </IconButton>
  <IconButton
    label="Acercar (Ctrl+rueda)"
    onclick={() => studio.zoomTo(studio.pixelsPerSecond * 1.5)}
  >
    <ZoomIn size={16} />
  </IconButton>
</footer>
