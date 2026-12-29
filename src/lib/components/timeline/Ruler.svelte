<script lang="ts">
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { Mark } from "$lib/grid";
  import { formatClock } from "$lib/time";

  interface Props {
    sampleRate: number;
    pixelsPerSample: number;
    marks: Mark[];
    /** How much the arrow keys move the playhead. */
    jump: number;
  }

  let { sampleRate, pixelsPerSample, marks, jump }: Props = $props();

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
  aria-label={t.timeline.position}
  aria-valuemin={0}
  aria-valuemax={Math.max(studio.length, studio.cursor)}
  aria-valuenow={studio.cursor}
  aria-valuetext={formatClock(studio.cursor, sampleRate)}
  title={t.timeline.rulerHint}
  {onpointerdown}
  onpointermove={(event) => dragging && seekToPointer(event)}
  onlostpointercapture={() => {
    dragging = false;
    void studio.commitSeek();
  }}
  {onkeydown}
>
  {#each marks as mark (mark.x)}
    <span
      class="digits pointer-events-none absolute top-2.5 bottom-0 border-l pt-0.5 pl-1.5 text-[0.6875rem] text-muted {mark.label ? 'border-control' : 'border-line'}"
      style:left={`${mark.x}px`}
    >
      {mark.label ?? ""}
    </span>
  {/each}
</div>
