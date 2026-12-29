<script lang="ts">
  import { t } from "$lib/i18n/index.svelte";
  import { ClipDrag, limitRows } from "$lib/clip-drag.svelte";
  import { dragPatternClip, patternEditFor, type DragMode } from "$lib/dragging";
  import { DRUM_SOUNDS } from "$lib/drums";
  import { formatBar, patternLength, TICKS_PER_STEP } from "$lib/music";
  import { chordLabel } from "$lib/strumming";
  import { studio } from "$lib/studio.svelte";
  import { theme } from "$lib/theme.svelte";
  import type { Pattern, PatternClip, PlacedChord, Project, Track } from "$lib/types";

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
      if (studio.editor) studio.openEditor(track.id, pattern.id);
    },
    canDrag: () => !studio.isRecording,
    preview: (mode, pixels, free) => {
      const grid = studio.settings?.snap && !free ? snapTicks : 0;
      return dragPatternClip(savedClip, mode, pixels / pixelsPerTick, cycle, grid);
    },
    limitRows: (rows) => {
      const kinds = project.tracks.map(({ content }) =>
        content.type === "audio" ? "audio" : content.instrument.type,
      );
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

  /** A mark where each chord begins, and its name if there is room for it. */
  function drawChords(context: CanvasRenderingContext2D, chords: PlacedChord[]) {
    const visible = chords.filter(({ start }) => start < cycle);
    const x = (tick: number) => (tick - clip.offset) * pixelsPerTick - from;
    const last = clip.offset + to / pixelsPerTick;
    const style = getComputedStyle(document.body);
    const weight = style.getPropertyValue("--clip-name-weight");
    context.font = `${weight} 12px ${style.fontFamily}`;
    context.textBaseline = "middle";
    // One more on the left, whose name may still be seen.
    const first = Math.floor((clip.offset + from / pixelsPerTick) / cycle);
    for (let repeat = first; repeat * cycle < last; repeat++) {
      for (const [index, { start, chord }] of visible.entries()) {
        const left = x(repeat * cycle + start);
        const width = x(repeat * cycle + (visible[index + 1]?.start ?? cycle)) - left;
        context.globalAlpha = 0.35;
        context.fillRect(left, 0, 1, height);
        context.globalAlpha = 1;
        const label = chordLabel(chord);
        if (context.measureText(label).width + 8 < width) {
          context.fillText(label, left + 5, height / 2);
        }
      }
    }
  }

  $effect(() => {
    const context = canvas?.getContext("2d");
    if (!canvas || !context || to <= from || height === 0) return;
    canvas.width = Math.ceil((to - from) * density);
    canvas.height = Math.ceil(height * density);
    context.scale(density, density);
    void theme.current; // The color changes with it.
    context.fillStyle = getComputedStyle(canvas).color;

    if (pattern.strumming) {
      drawChords(context, pattern.strumming.chords);
      return;
    }

    const melody = pattern.kind === "melody";
    // Drums have a row for each sound; melodies, from their highest note down.
    // A short range is centered, so two notes do not look like an abyss.
    const pitches = pattern.notes.map((note) => note.pitch);
    const range = Math.max(...pitches) - Math.min(...pitches) + 1;
    const rows = melody ? Math.max(12, range) : DRUM_SOUNDS.length;
    const top = Math.max(...pitches) + Math.floor((rows - range) / 2);
    const rowOf = (pitch: number) =>
      melody ? top - pitch : DRUM_SOUNDS.findIndex((drum) => drum.pitch === pitch);
    const rowHeight = height / rows;
    const firstTick = clip.offset + from / pixelsPerTick;
    const lastTick = clip.offset + to / pixelsPerTick;
    const x = (tick: number) => (tick - clip.offset) * pixelsPerTick - from;

    for (let repeat = Math.floor(firstTick / cycle); repeat * cycle < lastTick; repeat++) {
      // Where the pattern begins again.
      context.globalAlpha = 0.35;
      if (repeat * cycle > clip.offset) context.fillRect(x(repeat * cycle), 0, 1, height);
      for (const note of pattern.notes) {
        const tick = repeat * cycle + note.start;
        const row = rowOf(note.pitch);
        if (row < 0 || note.start >= cycle || tick < clip.offset) continue;
        context.globalAlpha = 0.3 + (0.7 * note.velocity) / 127;
        const bar = Math.min(rowHeight - (melody ? 0 : 1.5), 7);
        // A hit has no length; a note does, minus a gap to tell it from the next.
        const length = melody ? note.length * pixelsPerTick - 1 : TICKS_PER_STEP * pixelsPerTick * 0.7;
        const noteWidth = Math.max(1.5, length);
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
  data-clip={savedClip.id}
  role="button"
  tabindex="0"
  aria-pressed={selected}
  aria-label={t.timeline.patternClipLabel(
    pattern.name,
    track.name,
    formatBar(clip.start, project.tempo),
  )}
  title={t.timeline.patternClipHint}
  onfocus={() => (studio.selectedClipId = savedClip.id)}
  ondblclick={(event) => {
    event.stopPropagation();
    studio.openEditor(track.id, pattern.id);
  }}
  onkeydown={(event) => event.key === "Enter" && studio.openEditor(track.id, pattern.id)}
  onpointerdown={(event) => drag.start(event, "move")}
  onpointermove={(event) => drag.move(event)}
  onpointerup={(event) => drag.end(event)}
  onpointercancel={() => drag.cancel()}
>
  <span
    class="clip-content"
    style:left={`${from}px`}
    style:width={`${to - from}px`}
    bind:clientHeight={height}
  >
    <canvas bind:this={canvas} class="block size-full" aria-hidden="true"></canvas>
  </span>
  <span class="clip-name">{pattern.name}</span>
  {@render edge("trimStart", "left-0", t.timeline.trimStart)}
  {@render edge("trimEnd", "right-0", t.timeline.trimPatternEnd)}
</div>
