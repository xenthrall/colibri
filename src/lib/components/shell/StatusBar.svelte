<script lang="ts">
  import Grid from "@lucide/svelte/icons/grid-3x3";
  import Keyboard from "@lucide/svelte/icons/keyboard";
  import Magnet from "@lucide/svelte/icons/magnet";
  import ZoomIn from "@lucide/svelte/icons/zoom-in";
  import ZoomOut from "@lucide/svelte/icons/zoom-out";
  import { NOTE_SHORTCUTS, SHORTCUTS } from "$lib/shortcuts";
  import { studio } from "$lib/studio.svelte";
  import type { SnapStep } from "$lib/types";
  import ThemeMenu from "$lib/components/shell/ThemeMenu.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import Popover from "$lib/components/ui/Popover.svelte";

  const SNAP_STEPS: [SnapStep, string][] = [
    ["bar", "Compás"],
    ["quarter", "Negra"],
    ["eighth", "Corchea"],
    ["sixteenth", "Semicorchea"],
  ];
</script>

{#snippet shortcuts(title: string, list: [keys: string, action: string][])}
  <section>
    <h3 class="mb-2 text-label text-faint">{title}</h3>
    <dl class="grid grid-cols-[auto_1fr] gap-x-5 gap-y-1.5 text-body">
      {#each list as [keys, action] (keys)}
        <dt class="font-semibold">{keys}</dt>
        <dd class="text-muted">{action}</dd>
      {/each}
    </dl>
  </section>
{/snippet}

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
  {#if studio.settings}
    {const { snapTo, timelineUnit } = $derived(studio.settings)}
    <select
      class="h-7 rounded-control bg-raised px-1.5"
      title="A qué se ajusta lo que mueves. En la vista de segundos, los audios se ajustan a los segundos"
      aria-label="Ajustar a"
      value={snapTo}
      onchange={(event) =>
        studio.changeSettings({ snapTo: event.currentTarget.value as SnapStep })}
    >
      {#each SNAP_STEPS as [step, name] (step)}<option value={step}>{name}</option>{/each}
    </select>
    <select
      class="mx-1 h-7 rounded-control bg-raised px-1.5"
      title="Unidad de la línea de tiempo"
      aria-label="Unidad de la línea de tiempo"
      value={timelineUnit}
      onchange={(event) =>
        studio.changeSettings({
          timelineUnit: event.currentTarget.value === "bars" ? "bars" : "seconds",
        })}
    >
      <option value="bars">Compases</option>
      <option value="seconds">Segundos</option>
    </select>
  {/if}
  <Popover label="Atajos de teclado">
    {#snippet trigger()}<Keyboard size={17} />{/snippet}
    <div class="flex max-h-[70vh] gap-4 overflow-y-auto p-3">
      {@render shortcuts("En toda la app", SHORTCUTS)}
      {@render shortcuts("Al escribir notas", NOTE_SHORTCUTS)}
    </div>
  </Popover>

  <ThemeMenu />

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
