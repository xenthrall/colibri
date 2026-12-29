<script lang="ts">
  import { theme } from "$lib/theme.svelte";
  import type { Fade } from "$lib/types";

  interface Props {
    /** Pairs of `min, max`. */
    peaks: Int16Array;
    samplesPerPeak: number;
    /** The part of the sound that is drawn. */
    clip: { sourceStart: number; length: number; fadeIn: Fade; fadeOut: Fade };
    pixelsPerSample: number;
    /** What is on screen, in pixels from the left edge of the clip. */
    from: number;
    to: number;
  }

  let { peaks, samplesPerPeak, clip, pixelsPerSample, from, to }: Props = $props();

  let canvas: HTMLCanvasElement;
  let height = $state(0);

  // Screens with scaling need more real pixels to look sharp.
  const density = window.devicePixelRatio || 1;
  const width = $derived(Math.max(0, to - from));

  $effect(() => {
    const context = canvas.getContext("2d");
    if (!context || width === 0 || height === 0) return;

    // Changing the size also clears the canvas.
    canvas.width = Math.ceil(width * density);
    canvas.height = Math.ceil(height * density);
    void theme.current; // The color changes with it.
    context.fillStyle = getComputedStyle(canvas).color;

    const middle = canvas.height / 2;
    const samplesPerColumn = 1 / (pixelsPerSample * density);
    const firstSample = from / pixelsPerSample;
    const lastPeak = peaks.length / 2 - 1;

    for (let x = 0; x < canvas.width; x++) {
      const inClip = firstSample + x * samplesPerColumn;
      if (inClip >= clip.length) break;

      const inSource = clip.sourceStart + inClip;
      const start = Math.floor(inSource / samplesPerPeak);
      const end = Math.min(
        lastPeak,
        Math.max(start, Math.ceil((inSource + samplesPerColumn) / samplesPerPeak) - 1),
      );

      let min = 0;
      let max = 0;
      for (let peak = start; peak <= end; peak++) {
        min = Math.min(min, peaks[peak * 2]);
        max = Math.max(max, peaks[peak * 2 + 1]);
      }

      const gain = fadeGain(clip.fadeIn, inClip) * fadeGain(clip.fadeOut, clip.length - inClip);
      const scale = (gain * middle) / 32767;
      // Silence is still drawn as a thin line.
      context.fillRect(x, middle - max * scale, 1, Math.max(density, (max - min) * scale));
    }
  });

  /** The same ramp as `Fade::gain` in Rust. */
  function fadeGain(fade: Fade, distance: number): number {
    const position = distance + fade.skipped;
    return position >= fade.length ? 1 : position / fade.length;
  }
</script>

<div
  class="absolute inset-y-0"
  style:left={`${from}px`}
  style:width={`${width}px`}
  bind:clientHeight={height}
>
  <canvas bind:this={canvas} class="block size-full" aria-hidden="true"></canvas>
</div>
