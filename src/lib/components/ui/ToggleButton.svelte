<!-- A small letter or icon that stays lit: mute, solo, arm. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    label: string;
    pressed: boolean;
    /** Color of the text while it is on. */
    tone?: "gold" | "violet";
    disabled?: boolean;
    onclick: () => unknown;
    children: Snippet;
  }

  let { label, pressed, tone = "violet", disabled = false, onclick, children }: Props = $props();

  const lit = $derived(tone === "gold" ? "text-track-gold" : "text-violet-bright");
</script>

<button
  type="button"
  class={[
    "grid size-7 shrink-0 place-items-center rounded-control text-label font-bold transition-colors duration-(--duration-quick) hover:bg-hover disabled:pointer-events-none",
    pressed ? ["bg-raised", lit] : "text-faint",
  ]}
  title={label}
  aria-label={label}
  aria-pressed={pressed}
  {disabled}
  {onclick}
>
  {@render children()}
</button>
