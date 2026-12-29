<!-- The keyboard at the left of the notes. Pressing it plays the sound. -->
<script lang="ts">
  import { inKey, isBlackKey, noteName, PITCHES } from "$lib/notes";
  import type { Key } from "$lib/types";

  interface Props {
    width: number;
    /** Height of each key. */
    row: number;
    songKey: Key | null;
    /** Row under the pointer. */
    hovered: number | null;
    onpress: (pitch: number) => unknown;
  }

  let { width, row, songKey, hovered, onpress }: Props = $props();

  let pressed = $state<number | null>(null);

  function press(event: PointerEvent & { currentTarget: HTMLElement }) {
    const { top } = event.currentTarget.getBoundingClientRect();
    const pitch = PITCHES - 1 - Math.floor((event.clientY - top) / row);
    if (pitch === pressed || pitch < 0 || pitch >= PITCHES) return;
    pressed = pitch;
    onpress(pitch);
  }
</script>

<div
  class="keys"
  style:width={`${width}px`}
  role="presentation"
  title="Clic para escuchar"
  onpointerdown={(event) => {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    press(event);
  }}
  onpointermove={(event) => pressed !== null && press(event)}
  onpointerup={() => (pressed = null)}
  onpointercancel={() => (pressed = null)}
>
  {#each { length: PITCHES }, index}
    {const pitch = PITCHES - 1 - index}
    <span
      class={[
        "key",
        {
          black: isBlackKey(pitch),
          octave: pitch % 12 === 0,
          lit: pitch === pressed || pitch === hovered,
          apart: songKey && !inKey(pitch, songKey),
        },
      ]}
      style:height={`${row}px`}>{noteName(pitch)}</span
    >
  {/each}
</div>

<style>
  .keys {
    position: sticky;
    left: 0;
    z-index: 2;
    flex-shrink: 0;
    background: var(--color-raised);
    border-right: 1px solid var(--color-control);
    cursor: pointer;
    touch-action: none;
    user-select: none;
  }

  .key {
    display: block;
    padding-right: 5px;
    border-bottom: 1px solid var(--color-line);
    font-size: 0.625rem;
    line-height: 15px;
    text-align: right;
    color: var(--color-muted);
  }

  .key.black {
    width: 70%;
    border-radius: 0 3px 3px 0;
    background: var(--color-canvas);
  }

  .key.octave {
    border-bottom-color: var(--color-control);
    font-weight: 700;
    color: var(--color-ink);
  }

  /* The ones outside the key lose their name, not their place. */
  .key.apart {
    color: transparent;
  }

  .key.lit {
    background: var(--color-control);
    color: var(--color-canvas);
  }
</style>
