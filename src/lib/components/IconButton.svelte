<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    /** Says what the button does. Shown on hover and read by screen readers. */
    label: string;
    onclick: () => void;
    pressed?: boolean;
    children: Snippet;
  }

  let { label, onclick, pressed, children }: Props = $props();
</script>

<button
  type="button"
  class="grid size-9 shrink-0 place-items-center rounded-control text-muted transition-colors duration-(--duration-quick) hover:bg-hover hover:text-cream active:bg-raised aria-pressed:text-violet-bright"
  title={label}
  aria-label={label}
  aria-pressed={pressed}
  {onclick}
>
  {@render children()}
</button>
