<!-- What was sung in a clip, as a line, over the notes it is brought to. -->
<script lang="ts">
  import { theme } from "$lib/theme.svelte";
  import type { Singing } from "$lib/types";

  interface Props {
    singing: Singing;
    /** The part of the sound that is drawn. */
    clip: { sourceStart: number; length: number };
    pixelsPerSample: number;
    /** What is on screen, in pixels from the left edge of the clip. */
    from: number;
    to: number;
  }

  let { singing, clip, pixelsPerSample, from, to }: Props = $props();

  let canvas: HTMLCanvasElement;
  let height = $state(0);
  const density = window.devicePixelRatio || 1;
  const width = $derived(Math.max(0, to - from));

  /** The heights that are drawn. A short range is centered, so two notes do not
   *  look like an abyss. */
  const rows = $derived.by(() => {
    const byPitch = singing.notes.toSorted((a, b) => a.pitch - b.pitch);
    const total = byPitch.reduce((sum, { length }) => sum + length, 0);
    // A cough or a shout would leave no room for the rest.
    const pitchAt = (part: number) => {
      let sum = 0;
      return byPitch.find(({ length }) => (sum += length) >= total * part)?.pitch ?? 0;
    };
    const [low, high] = [pitchAt(0.03), pitchAt(0.97)];
    const count = Math.max(12, high - low + 3);
    return { count, top: (low + high + count) / 2 };
  });

  $effect(() => {
    const context = canvas.getContext("2d");
    if (!context || width === 0 || height === 0) return;
    // Changing the size also clears the canvas.
    canvas.width = Math.ceil(width * density);
    canvas.height = Math.ceil(height * density);
    context.scale(density, density);
    void theme.current; // The colors change with it.
    const style = getComputedStyle(canvas);

    const x = (sample: number) => (sample - clip.sourceStart) * pixelsPerSample - from;
    const y = (pitch: number) => ((rows.top - pitch) / rows.count) * height;
    const bar = Math.max(3, height / rows.count);
    const last = Math.min(clip.sourceStart + clip.length, clip.sourceStart + to / pixelsPerSample);
    const first = clip.sourceStart + from / pixelsPerSample;

    context.fillStyle = style.color;
    context.globalAlpha = 0.6;
    for (const { start, length, pitch } of singing.notes) {
      if (start + length < first || start > last) continue;
      context.fillRect(x(start), y(pitch) - bar / 2, Math.max(1.5, length * pixelsPerSample - 1), bar);
    }

    context.globalAlpha = 1;
    context.strokeStyle = style.getPropertyValue("--color-ink");
    context.beginPath();
    // Far away there are many values in each pixel: one is enough.
    const skip = Math.max(1, Math.floor(1 / (singing.step * pixelsPerSample)));
    let drawing = false;
    for (let at = Math.floor(first / singing.step / skip) * skip; at * singing.step < last; at += skip) {
      const cents = singing.line[at];
      if (cents) {
        const place = [x(at * singing.step), y(cents / 100)] as const;
        if (drawing) context.lineTo(...place);
        else context.moveTo(...place);
      }
      drawing = Boolean(cents);
    }
    context.stroke();
  });
</script>

<div
  class="absolute inset-y-0"
  style:left={`${from}px`}
  style:width={`${width}px`}
  bind:clientHeight={height}
>
  <canvas bind:this={canvas} class="block size-full" aria-hidden="true"></canvas>
</div>
