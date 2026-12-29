<script lang="ts">
  import { getPeaks, levelFor } from "$lib/peaks";
  import type { Clip } from "$lib/types";

  interface Props {
    clip: Clip;
    pixelsPerSample: number;
    /** Part of the clip that is on screen, in pixels from its left edge. */
    from: number;
    to: number;
  }

  let { clip, pixelsPerSample, from, to }: Props = $props();

  let canvas: HTMLCanvasElement;
  let height = $state(0);
  let failed = $state(false);

  // Screens with scaling need more real pixels to look sharp.
  const density = window.devicePixelRatio || 1;
  const width = $derived(Math.max(0, to - from));
  const level = $derived(levelFor(1 / (pixelsPerSample * density)));

  $effect(() => {
    // Everything read before the request makes the wave draw again.
    const view = { clip, pixelsPerSample, from, width, height, level };
    let current = true;

    getPeaks(clip.source, level)
      .then((peaks) => {
        failed = false;
        if (current) draw(peaks, view);
      })
      .catch(() => (failed = true));

    return () => (current = false);
  });

  interface View {
    clip: Clip;
    pixelsPerSample: number;
    from: number;
    width: number;
    height: number;
    level: number;
  }

  function draw(peaks: Int16Array, view: View) {
    const context = canvas?.getContext("2d");
    if (!context || view.width === 0 || view.height === 0) return;

    canvas.width = Math.ceil(view.width * density);
    canvas.height = Math.ceil(view.height * density);
    context.fillStyle = getComputedStyle(canvas).color;

    const middle = canvas.height / 2;
    const samplesPerColumn = 1 / (view.pixelsPerSample * density);
    const firstSample = view.from / view.pixelsPerSample;
    const lastPeak = peaks.length / 2 - 1;

    for (let x = 0; x < canvas.width; x++) {
      const inClip = firstSample + x * samplesPerColumn;
      if (inClip >= view.clip.length) break;

      const inSource = view.clip.sourceStart + inClip;
      const start = Math.floor(inSource / view.level);
      const end = Math.min(
        lastPeak,
        Math.max(start, Math.ceil((inSource + samplesPerColumn) / view.level) - 1),
      );

      let min = 0;
      let max = 0;
      for (let peak = start; peak <= end; peak++) {
        min = Math.min(min, peaks[peak * 2]);
        max = Math.max(max, peaks[peak * 2 + 1]);
      }

      const scale = (fadeGain(view.clip, inClip) * middle) / 32767;
      const top = middle - max * scale;
      // Silence is still drawn as a thin line.
      context.fillRect(x, top, 1, Math.max(density, (max - min) * scale));
    }
  }

  /** Fades are straight lines, from silence to full volume. */
  function fadeGain(clip: Clip, position: number): number {
    const fadeIn = clip.fadeIn > 0 ? position / clip.fadeIn : 1;
    const fadeOut = clip.fadeOut > 0 ? (clip.length - position) / clip.fadeOut : 1;
    return Math.max(0, Math.min(1, fadeIn, fadeOut));
  }
</script>

<div class="absolute inset-y-0" style:left={`${from}px`} style:width={`${width}px`} bind:clientHeight={height}>
  <canvas bind:this={canvas} class={["block size-full", { hidden: failed }]} aria-hidden="true"
  ></canvas>
  {#if failed}
    <p class="grid h-full place-items-center text-label">No se pudo cargar la onda</p>
  {/if}
</div>
