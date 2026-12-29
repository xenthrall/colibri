<!-- The selected clip, in one line of the status bar. What can be done with it
     is in its menu, with a right click. -->
<script lang="ts">
  import SecondsField from "$lib/components/ui/SecondsField.svelte";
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
    hint="Dónde empieza el clip, en segundos"
    samples={clip.timelineStart}
    sampleRate={project.sampleRate}
    onchange={(timelineStart) =>
      studio.edit({ type: "moveClip", clip: clip.id, track: track.id, timelineStart })}
  />
  <SecondsField
    label="Entrada"
    hint="Fundido de entrada, en segundos"
    samples={visibleLength(clip.fadeIn)}
    sampleRate={project.sampleRate}
    onchange={(length) => studio.edit({ type: "setFadeIn", clip: clip.id, length })}
  />
  <SecondsField
    label="Salida"
    hint="Fundido de salida, en segundos"
    samples={visibleLength(clip.fadeOut)}
    sampleRate={project.sampleRate}
    onchange={(length) => studio.edit({ type: "setFadeOut", clip: clip.id, length })}
  />
{/snippet}

<section class="flex min-w-0 items-center gap-4" aria-label="Clip seleccionado">
  {#if selection.type === "audio"}
    <p class="min-w-0 truncate text-faint">
      <span class="font-semibold text-ink">{selection.clip.source.replace(/\.wav$/, "")}</span>
      · {formatLength(selection.clip.length, project.sampleRate)}
    </p>
    {@render audioFields(selection.clip, selection.track)}
  {:else}
    <p class="min-w-0 truncate text-faint">
      <span class="font-semibold text-ink">{selection.pattern.name}</span>
      · desde el compás {formatBar(selection.clip.start, project.tempo)}, dura {bars(
        selection.clip.length,
      )}
      {selection.clip.length === ticksPerBar(project.tempo) ? "compás" : "compases"}
    </p>
  {/if}
</section>
