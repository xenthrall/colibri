<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    /** Says what the button does. Shown on hover and read by screen readers. */
    label: string;
    onclick: () => unknown;
    pressed?: boolean;
    disabled?: boolean;
    children: Snippet;
  }

  let { label, onclick, pressed, disabled = false, children }: Props = $props();
</script>

<button
  type="button"
  class="icon-button"
  title={label}
  aria-label={label}
  aria-pressed={pressed}
  {disabled}
  {onclick}
>
  {@render children()}
</button>
