<!-- The keyboard at the left of the notes, one key per row. It can be played:
     softly near the left border and louder towards the notes. -->
<script lang="ts">
  import { keyboard } from "$lib/keyboard.svelte";
  import { inKey, isBlackKey, noteName, PITCHES } from "$lib/notes";
  import type { Key } from "$lib/types";

  interface Props {
    width: number;
    /** Height of each row. */
    row: number;
    songKey: Key | null;
    /** Row under the pointer. */
    hovered: number | null;
    /** What is sounding. */
    lit: ReadonlySet<number>;
  }

  let { width, row, songKey, hovered, lit }: Props = $props();

  const MOUSE = "mouse";
  const SOFTEST = 30;
  const LOUDEST = 120;

  const blackWidth = $derived(Math.round(width * 0.6));

  /** A white key also takes half of the row of each black one beside it. */
  const keys = $derived(
    Array.from({ length: PITCHES }, (_, pitch) => {
      const black = isBlackKey(pitch);
      const above = !black && pitch < PITCHES - 1 && isBlackKey(pitch + 1) ? row / 2 : 0;
      const below = !black && pitch > 0 && isBlackKey(pitch - 1) ? row / 2 : 0;
      return {
        pitch,
        black,
        top: (PITCHES - 1 - pitch) * row - above,
        height: row + above + below,
      };
    }),
  );

  function keyAt(x: number, y: number): { pitch: number; velocity: number } {
    const place = Math.max(0, Math.min(PITCHES - 0.01, y / row));
    let pitch = PITCHES - 1 - Math.floor(place);
    let length = width;
    if (isBlackKey(pitch)) {
      // Beyond the tip of a black key there are the two white ones around it.
      if (x > blackWidth) pitch += place % 1 < 0.5 ? 1 : -1;
      else length = blackWidth;
    }
    const strength = Math.max(0, Math.min(1, x / length));
    return { pitch, velocity: Math.round(SOFTEST + strength * (LOUDEST - SOFTEST)) };
  }

  function press(event: PointerEvent & { currentTarget: HTMLElement }) {
    const { left, top } = event.currentTarget.getBoundingClientRect();
    const { pitch, velocity } = keyAt(event.clientX - left, event.clientY - top);
    keyboard.press(MOUSE, pitch, velocity);
  }

  const lift = () => keyboard.release(MOUSE);
</script>

<div
  class="keys"
  style:width={`${width}px`}
  style:height={`${PITCHES * row}px`}
  role="presentation"
  title="Mantén presionada una tecla para tocarla: más fuerte cuanto más cerca de las notas"
  onpointerdown={(event) => {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    press(event);
  }}
  onpointermove={(event) => {
    if (event.currentTarget.hasPointerCapture(event.pointerId)) press(event);
  }}
  onpointerup={lift}
  onpointercancel={lift}
  onlostpointercapture={lift}
>
  {#each keys as { pitch, black, top, height } (pitch)}
    <span
      class={[
        "key",
        {
          black,
          octave: pitch % 12 === 0,
          hovered: pitch === hovered,
          lit: lit.has(pitch),
          apart: songKey && !inKey(pitch, songKey),
        },
      ]}
      style:top={`${top}px`}
      style:height={`${height}px`}
      style:width={black ? `${blackWidth}px` : undefined}
    >
      {#if keyboard.letters.has(pitch)}
        <kbd>{keyboard.letters.get(pitch)}</kbd>
      {/if}
      {#if pitch % 12 === 0}<span class="name">{noteName(pitch)}</span>{/if}
    </span>
  {/each}
</div>

<style>
  .keys {
    position: sticky;
    left: 0;
    z-index: 2;
    flex-shrink: 0;
    overflow: clip;
    background: var(--color-key-line);
    border-right: 1px solid var(--color-control);
    cursor: pointer;
    touch-action: none;
    user-select: none;
  }

  .key {
    position: absolute;
    inset-inline: 0;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 4px;
    padding-right: 4px;
    border-radius: 0 3px 3px 0;
    box-shadow: inset 0 -1px 0 var(--color-key-line);
    background: var(--color-key-white);
    font-size: 0.625rem;
    line-height: 1;
    color: var(--color-key-black);
  }

  .key.black {
    z-index: 1;
    box-shadow: none;
    background: var(--color-key-black);
    color: var(--color-key-white);
  }

  /* Its name goes at the height of its row, below the black key. */
  .key.octave {
    align-items: flex-end;
    padding-bottom: 3px;
  }

  /* Outside the key of the song. */
  .key.apart {
    background: color-mix(in oklab, var(--color-key-white) 80%, var(--color-key-black));
  }

  .key.black.apart {
    background: color-mix(in oklab, var(--color-key-black) 72%, var(--color-key-white));
  }

  .key.hovered {
    background: color-mix(in oklab, var(--track) 35%, var(--color-key-white));
  }

  .key.black.hovered {
    background: color-mix(in oklab, var(--track) 45%, var(--color-key-black));
  }

  .key.lit,
  .key.black.lit {
    background: var(--track);
    color: var(--color-on-track);
  }

  .key.black.lit {
    box-shadow: inset 0 0 0 1px var(--color-key-black);
  }

  .name {
    font-weight: 700;
  }

  kbd {
    font-family: var(--font-mono);
    font-weight: 600;
  }
</style>
