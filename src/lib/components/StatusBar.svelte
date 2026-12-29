<script lang="ts">
  import Grid from "@lucide/svelte/icons/grid-3x3";
  import ZoomIn from "@lucide/svelte/icons/zoom-in";
  import ZoomOut from "@lucide/svelte/icons/zoom-out";
  import { studio } from "$lib/studio.svelte";
  import IconButton from "./IconButton.svelte";

  const sampleRate = $derived(
    studio.project ? `${studio.project.sampleRate.toLocaleString("es-CO")} Hz` : "",
  );
</script>

<footer
  class="flex h-(--statusbar-height) shrink-0 items-center gap-2 border-t border-line bg-panel px-3 text-label"
>
  <IconButton
    label={studio.showGrid ? "Ocultar la cuadrícula" : "Mostrar la cuadrícula"}
    pressed={studio.showGrid}
    onclick={() => (studio.showGrid = !studio.showGrid)}
  >
    <Grid size={16} />
  </IconButton>
  <p class="min-w-0 flex-1 truncate text-muted" role="status">{studio.notice}</p>
  <span class="digits text-faint" title="Frecuencia de muestreo del proyecto">{sampleRate}</span>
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
