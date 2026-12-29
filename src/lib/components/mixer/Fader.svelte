<!-- A volume with its meter beside it, on the same scale. -->
<script lang="ts">
  import { t } from "$lib/i18n/index.svelte";
  import type { Level } from "$lib/types";
  import {
    formatVolume,
    MAX_VOLUME_DB,
    MIN_VOLUME_DB,
    volumeAt,
    volumeHeight,
  } from "$lib/units";

  interface Props {
    /** Whose volume it is. */
    label: string;
    value: number;
    level: Level | undefined;
    onslide: (db: number) => Promise<void>;
  }

  let { label, value, level, onslide }: Props = $props();

  const MARKS = [6, 0, -6, -12, -24, -40];
  const STEPS: Record<string, number> = {
    ArrowUp: 0.5,
    ArrowRight: 0.5,
    ArrowDown: -0.5,
    ArrowLeft: -0.5,
    PageUp: 3,
    PageDown: -3,
  };

  let rail: HTMLElement;
  // While dragging, the value under the finger wins over older answers.
  let dragged = $state<number | null>(null);
  let drag: { y: number; height: number } | null = null;
  const shown = $derived(dragged ?? value);

  const height = (sample = 0) => (sample > 0 ? volumeHeight(20 * Math.log10(sample)) : 0);

  async function slide(db: number) {
    const next = Math.min(MAX_VOLUME_DB, Math.max(MIN_VOLUME_DB, Math.round(db * 10) / 10));
    dragged = next;
    await onslide(next);
    if (dragged === next && !drag) dragged = null;
  }

  function onpointerdown(event: PointerEvent & { currentTarget: HTMLElement }) {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    drag = { y: event.clientY, height: volumeHeight(shown) };
  }

  function onpointermove(event: PointerEvent) {
    if (!drag) return;
    void slide(volumeAt(drag.height + (drag.y - event.clientY) / rail.clientHeight));
  }

  function onkeydown(event: KeyboardEvent) {
    const step = STEPS[event.key];
    const next = { Home: MIN_VOLUME_DB, End: MAX_VOLUME_DB }[event.key] ?? (step && shown + step);
    if (next === undefined) return;
    event.preventDefault();
    event.stopPropagation();
    void slide(next);
  }
</script>

<div class="flex min-h-0 flex-1 flex-col items-center gap-1">
  <div
    class="fader relative flex min-h-24 w-full flex-1 justify-center"
    role="slider"
    tabindex="0"
    aria-label={label}
    aria-orientation="vertical"
    aria-valuemin={MIN_VOLUME_DB}
    aria-valuemax={MAX_VOLUME_DB}
    aria-valuenow={shown}
    aria-valuetext={formatVolume(shown)}
    title={t.mixer.faderHint(label)}
    {onpointerdown}
    {onpointermove}
    onlostpointercapture={() => {
      drag = null;
      void slide(shown);
    }}
    ondblclick={() => slide(0)}
    {onkeydown}
  >
    <!-- The knob is centered on its value, so the rail leaves it half a knob. -->
    <div bind:this={rail} class="absolute inset-x-0 inset-y-2">
      {#each MARKS as mark (mark)}
        <span class={["mark", { zero: mark === 0 }]} style:bottom={`${volumeHeight(mark) * 100}%`}
        ></span>
      {/each}
      <span class="absolute inset-y-0 left-[calc(50%-12px)] w-0.5 bg-control"></span>
      <div class="meters">
        <span style:clip-path={`inset(${(1 - height(level?.left)) * 100}% 0 0 0)`}></span>
        <span style:clip-path={`inset(${(1 - height(level?.right)) * 100}% 0 0 0)`}></span>
      </div>
      <span class="knob" style:bottom={`${volumeHeight(shown) * 100}%`}></span>
    </div>
  </div>
  <span class="digits text-[0.6875rem] text-muted">{formatVolume(shown)}</span>
</div>

<style>
  .fader {
    cursor: ns-resize;
    touch-action: none;
  }

  .mark {
    position: absolute;
    left: calc(50% - 18px);
    width: 14px;
    height: 1px;
    background: var(--color-line);
  }

  .mark.zero {
    background: var(--color-control);
  }

  .meters {
    position: absolute;
    inset-block: 0;
    left: calc(50% + 6px);
    display: flex;
    gap: 2px;
  }

  .meters span {
    width: 5px;
    /* 83 % is 0 dB, the maximum. */
    background: linear-gradient(
      0deg,
      var(--color-track-leaf) 0 58%,
      var(--color-track-gold) 80%,
      var(--color-rec) 83%
    );
  }

  .meters::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    background: var(--color-line);
  }

  .knob {
    position: absolute;
    left: calc(50% - 22px);
    width: 22px;
    height: 12px;
    border-radius: 3px;
    background: linear-gradient(var(--color-canvas), var(--color-canvas)) center / 100% 1px
      no-repeat var(--color-ink);
    transform: translateY(50%);
  }

  .fader:hover .knob {
    background-color: var(--color-violet-bright);
  }
</style>
