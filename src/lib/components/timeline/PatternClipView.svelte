<script lang="ts">
  import { ClipDrag, limitRows } from "$lib/clip-drag.svelte";
  import { dragPatternClip, patternEditFor, type DragMode } from "$lib/dragging";
  import { DRUM_SOUNDS, rowOf } from "$lib/drums";
  import { formatBar, patternLength, TICKS_PER_STEP } from "$lib/music";
  import { studio } from "$lib/studio.svelte";
  import { theme } from "$lib/theme.svelte";
  import type { Pattern, PatternClip, Project, Track } from "$lib/types";

  interface Props {
    clip: PatternClip;
    pattern: Pattern;
    track: Track;
    trackIndex: number;
    project: Project;
    pixelsPerTick: number;
    snapTicks: number;
    /** Part of the timeline worth drawing, in pixels. */
    visibleFrom: number;
    visibleTo: number;
  }

  let {
    clip: savedClip,
    pattern,
    track,
    trackIndex,
    project,
    pixelsPerTick,
    snapTicks,
    visibleFrom,
    visibleTo,
  }: Props = $props();

  const cycle = $derived(patternLength(pattern, project.tempo));

  const drag = new ClipDrag<PatternClip>({
    select: () => {
      studio.selectedClipId = savedClip.id;
      if (studio.drums) studio.openDrums(track.id, pattern.id);
    },
    canDrag: () => !studio.isRecording,
    preview: (mode, pixels, free) => {
      const grid = studio.settings?.snap && !free ? snapTicks : 0;
      return dragPatternClip(savedClip, mode, pixels / pixelsPerTick, cycle, grid);
    },
    limitRows: (rows) => {
      const kinds = project.tracks.map((track) => track.content.type);
      return limitRows(kinds, trackIndex, rows);
    },
    commit: (mode, clip, rows) =>
      studio.edit(patternEditFor(mode, clip, project.tracks[trackIndex + rows].id)),
  });

  const clip = $derived(drag.clip ?? savedClip);
  const targetTrack = $derived(project.tracks[trackIndex + drag.rows] ?? track);
  const left = $derived(clip.start * pixelsPerTick);
  const width = $derived(clip.length * pixelsPerTick);
  const from = $derived(Math.min(width, Math.max(0, visibleFrom - left)));
  const to = $derived(Math.max(0, Math.min(width, visibleTo - left)));
  const selected = $derived(studio.selectedClipId === savedClip.id);

  let canvas = $state<HTMLCanvasElement>();
  let height = $state(0);
  const density = window.devicePixelRatio || 1;

  $effect(() => {
    const context = canvas?.getContext("2d");
    if (!canvas || !context || to <= from || height === 0) return;
    canvas.width = Math.ceil((to - from) * density);
    canvas.height = Math.ceil(height * density);
    context.scale(density, density);
    void theme.current; // The color changes with it.
    context.fillStyle = getComputedStyle(canvas).color;

    const rowHeight = height / DRUM_SOUNDS.length;
    const noteWidth = Math.max(1.5, TICKS_PER_STEP * pixelsPerTick * 0.7);
    const firstTick = clip.offset + from / pixelsPerTick;
    const lastTick = clip.offset + to / pixelsPerTick;
    const x = (tick: number) => (tick - clip.offset) * pixelsPerTick - from;

    for (let repeat = Math.floor(firstTick / cycle); repeat * cycle < lastTick; repeat++) {
      // Where the pattern begins again.
      context.globalAlpha = 0.35;
      if (repeat * cycle > clip.offset) context.fillRect(x(repeat * cycle), 0, 1, height);
      for (const note of pattern.notes) {
        const tick = repeat * cycle + note.start;
        const row = rowOf(note);
        if (row < 0 || note.start >= cycle || tick < clip.offset) continue;
        context.globalAlpha = 0.3 + (0.7 * note.velocity) / 127;
        const bar = Math.min(rowHeight - 1.5, 7);
        context.fillRect(x(tick), row * rowHeight + (rowHeight - bar) / 2, noteWidth, bar);
      }
    }
  });
</script>

{#snippet edge(mode: DragMode, className: string, title: string)}
  <span
    class="clip-edge {className}"
    {title}
    role="presentation"
    onpointerdown={(event) => drag.start(event, mode)}
    onpointermove={(event) => drag.move(event)}
    onpointerup={(event) => drag.end(event)}
    onpointercancel={() => drag.cancel()}
  ></span>
{/snippet}

<div
  class={["clip", { selected, muted: targetTrack.muted, dragging: drag.clip }]}
  style:left={`${left}px`}
  style:width={`${width}px`}
  style:transform={drag.offsetY ? `translateY(${drag.offsetY}px)` : undefined}
  style:--track={`var(--color-track-${targetTrack.color})`}
  role="button"
  tabindex="0"
  aria-pressed={selected}
  aria-label="{pattern.name}, en {track.name}, compás {formatBar(clip.start, project.tempo)}"
  title="Doble clic para editar el patrón"
  onfocus={() => (studio.selectedClipId = savedClip.id)}
  ondblclick={(event) => {
    event.stopPropagation();
    studio.openDrums(track.id, pattern.id);
  }}
  onkeydown={(event) => event.key === "Enter" && studio.openDrums(track.id, pattern.id)}
  onpointerdown={(event) => drag.start(event, "move")}
  onpointermove={(event) => drag.move(event)}
  onpointerup={(event) => drag.end(event)}
  onpointercancel={() => drag.cancel()}
>
  <span
    class="absolute top-6 bottom-2"
    style:left={`${from}px`}
    style:width={`${to - from}px`}
    bind:clientHeight={height}
  >
    <canvas bind:this={canvas} class="block size-full" aria-hidden="true"></canvas>
  </span>
  <span class="clip-name">{pattern.name}</span>
  {@render edge("trimStart", "left-0", "Arrastra para recortar el inicio")}
  {@render edge("trimEnd", "right-0", "Arrastra para repetir o recortar")}
</div>
