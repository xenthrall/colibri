<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    onclick: () => unknown;
    primary?: boolean;
    disabled?: boolean;
    title?: string;
    children: Snippet;
  }

  let { onclick, primary = false, disabled = false, title, children }: Props = $props();
</script>

<button
  type="button"
  {title}
  {disabled}
  {onclick}
  class={[
    "flex h-9 items-center gap-2 rounded-control px-3.5 font-semibold whitespace-nowrap disabled:pointer-events-none disabled:opacity-40 transition-colors duration-(--duration-quick)",
    primary
      ? "bg-violet text-cream hover:bg-violet/80"
      : "bg-raised text-cream hover:bg-hover",
  ]}
>
  {@render children()}
</button>
