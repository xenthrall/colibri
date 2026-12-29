<!-- What every editor of patterns has on top: hear it, choose it, change its
     length and put it in the song. -->
<script lang="ts">
  import Copy from "@lucide/svelte/icons/copy";
  import ListMusic from "@lucide/svelte/icons/list-music";
  import Play from "@lucide/svelte/icons/play";
  import Plus from "@lucide/svelte/icons/plus";
  import Square from "@lucide/svelte/icons/square";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import X from "@lucide/svelte/icons/x";
  import type { Snippet } from "svelte";
  import EditableName from "$lib/components/ui/EditableName.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import MenuItem from "$lib/components/ui/MenuItem.svelte";
  import Popover from "$lib/components/ui/Popover.svelte";
  import Slider from "$lib/components/ui/Slider.svelte";
  import TextButton from "$lib/components/ui/TextButton.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { ExamplePattern, Pattern, Project } from "$lib/types";

  interface Props {
    pattern: Pattern;
    project: Project;
    /** Patterns to start from, with their names. */
    examples: Partial<Record<ExamplePattern, string>>;
    closeLabel: string;
    /** Controls that only one editor has. */
    children?: Snippet;
  }

  let { pattern, project, examples, closeLabel, children }: Props = $props();

  const patterns = $derived(project.patterns.filter(({ kind }) => (kind === "drums") === (pattern.kind === "drums")));
  /** This pattern, and not the one of another instrument. */
  const alone = $derived(studio.transport === "pattern" && studio.patternTick !== null);
  const blocked = $derived(studio.isRecording);
</script>

<div class="flex items-center gap-1.5">
  <button
    type="button"
    class="mr-1 flex h-8 shrink-0 items-center gap-2 rounded-control bg-violet px-3 font-semibold text-on-violet hover:bg-violet/80 disabled:pointer-events-none disabled:opacity-40"
    title="Repetir solo este patrón (Mayús + Espacio)"
    aria-pressed={alone}
    disabled={blocked}
    onclick={studio.togglePattern}
  >
    {#if alone}<Square size={15} fill="currentColor" /> Detener
    {:else}<Play size={15} fill="currentColor" /> Patrón{/if}
  </button>

  <Popover label="Elegir patrón">
    {#snippet trigger()}<ListMusic size={18} />{/snippet}
    {#snippet children(close)}
      {const choose = (action: () => unknown) => () => {
        close();
        action();
      }}
      <div class="max-h-72 min-w-48 overflow-y-auto">
        {#each patterns as other (other.id)}
          <MenuItem onclick={choose(() => studio.showPattern(other.id))}>
            <span
              class="size-2 rounded-full {other.id === pattern.id ? 'bg-violet-bright' : ''}"
            ></span>
            {other.name}
          </MenuItem>
        {/each}
        {#if pattern.kind !== "drums"}
          <hr class="my-1.5 border-line" />
          {#each [["melody", "Melodía nueva"], ["chords", "Acordes nuevos"]] as const as [kind, name] (kind)}
            <MenuItem
              disabled={blocked}
              onclick={choose(() => studio.createPattern({ type: "addPattern", kind }))}
            >
              <Plus size={14} />
              {name}
            </MenuItem>
          {/each}
        {/if}
        <hr class="my-1.5 border-line" />
        <p class="px-2.5 py-1 text-label text-faint">Empezar desde un ejemplo</p>
        {#each Object.entries(examples) as [example, name] (example)}
          <MenuItem
            disabled={blocked}
            onclick={choose(() => studio.createPattern({
                type: "addExamplePattern",
                example: example as ExamplePattern,
              }))}
          >
            <Plus size={14} />
            {name}
          </MenuItem>
        {/each}
      </div>
    {/snippet}
  </Popover>
  <h2 class="w-44 min-w-20 shrink font-semibold">
    <EditableName
      value={pattern.name}
      label="Nombre del patrón"
      onrename={(name) => studio.edit({ type: "renamePattern", pattern: pattern.id, name })}
    />
  </h2>
  <IconButton
    label="Patrón nuevo"
    disabled={blocked}
    onclick={() => studio.createPattern({ type: "addPattern", kind: pattern.kind })}
  >
    <Plus size={17} />
  </IconButton>
  <IconButton
    label="Duplicar el patrón para hacer una variación"
    disabled={blocked}
    onclick={() => studio.createPattern({ type: "duplicatePattern", pattern: pattern.id })}
  >
    <Copy size={16} />
  </IconButton>
  <IconButton
    label="Eliminar el patrón y sus clips"
    disabled={blocked || patterns.length < 2}
    onclick={() => studio.edit({ type: "deletePattern", pattern: pattern.id })}
  >
    <Trash2 size={16} />
  </IconButton>

  <div
    class="ml-2 flex shrink-0 rounded-control bg-raised p-0.5"
    role="group"
    aria-label="Compases del patrón"
  >
    {#each [1, 2, 4, 8] as bars (bars)}
      <button
        type="button"
        class="digits h-7 min-w-8 rounded-[6px] px-2 {bars === pattern.bars
          ? 'bg-violet text-on-violet'
          : 'text-muted hover:text-ink'}"
        title={bars === 1 ? "1 compás" : `${bars} compases`}
        aria-pressed={bars === pattern.bars}
        disabled={blocked}
        onclick={() => studio.edit({ type: "setPatternBars", pattern: pattern.id, bars })}
        >{bars}</button
      >
    {/each}
  </div>

  <div class="ml-3 w-26 min-w-16">
    <Slider
      label="Swing: retrasa las semicorcheas pares"
      min={0}
      max={100}
      step={1}
      value={pattern.swing}
      format={(swing) => `Swing ${swing} %`}
      onslide={(swing) =>
        studio.editContinuously({ type: "setSwing", pattern: pattern.id, swing })}
    />
  </div>
  {@render children?.()}

  <div class="ml-auto flex shrink-0 items-center gap-1">
    <TextButton
      title="Coloca el patrón en la línea de tiempo, en el compás del cursor"
      disabled={blocked}
      onclick={() => studio.placePattern()}><Plus size={16} /> Poner en la pista</TextButton
    >
    <IconButton label={closeLabel} onclick={studio.closeEditor}>
      <X size={18} />
    </IconButton>
  </div>
</div>
