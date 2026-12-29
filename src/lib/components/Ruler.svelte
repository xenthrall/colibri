<script lang="ts">
  import { studio } from "$lib/studio.svelte";
  import { formatClock, formatRuler, gridSamples, type GridStep } from "$lib/time";

  interface Props {
    sampleRate: number;
    pixelsPerSample: number;
    step: GridStep;
    /** Positions of the labeled lines, in seconds. */
    marks: number[];
  }

  let { sampleRate, pixelsPerSample, step, marks }: Props = $props();

  let dragging = $state(false);

  function seekToPointer(event: PointerEvent & { currentTarget: HTMLElement }) {
    const x = event.clientX - event.currentTarget.getBoundingClientRect().left;
    studio.previewSeek(x / pixelsPerSample);
  }

  function onpointerdown(event: PointerEvent & { currentTarget: HTMLElement }) {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    dragging = true;
    seekToPointer(event);
  }

  function onkeydown(event: KeyboardEvent) {
    const jump = Math.round(gridSamples(step, sampleRate));
    if (event.key === "ArrowRight") studio.seek(studio.cursor + jump);
    else if (event.key === "ArrowLeft") studio.seek(studio.cursor - jump);
    else if (event.key === "Home") studio.seek(0);
    else return;
    event.preventDefault();
  }
</script>

<div
  class="relative h-full cursor-pointer overflow-hidden outline-offset-[-2px]"
  role="slider"
  tabindex="0"
  aria-label="Posición en la línea de tiempo"
  aria-valuemin={0}
  aria-valuemax={Math.max(studio.length, studio.cursor)}
  aria-valuenow={studio.cursor}
  aria-valuetext={formatClock(studio.cursor, sampleRate)}
  title="Haz clic para mover el cursor"
  {onpointerdown}
  onpointermove={(event) => dragging && seekToPointer(event)}
  onlostpointercapture={() => {
    dragging = false;
    void studio.commitSeek();
  }}
  {onkeydown}
>
  {#each marks as seconds (seconds)}
    <span
      class="digits pointer-events-none absolute inset-y-0 border-l border-control pt-1.5 pl-1.5 text-[0.6875rem] text-muted"
      style:left={`${seconds * sampleRate * pixelsPerSample}px`}
    >
      {formatRuler(seconds, step)}
    </span>
  {/each}
</div>
