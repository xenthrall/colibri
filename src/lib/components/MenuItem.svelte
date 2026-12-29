<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    onclick: () => unknown;
    disabled?: boolean;
    shortcut?: string;
    children: Snippet;
  }

  let { onclick, disabled = false, shortcut, children }: Props = $props();
</script>

<button
  type="button"
  class="flex w-full items-center gap-2.5 rounded-control px-2.5 py-1.5 text-left whitespace-nowrap hover:bg-hover disabled:pointer-events-none disabled:opacity-45"
  {disabled}
  {onclick}
>
  {@render children()}
  {#if shortcut}<span class="ml-auto pl-6 text-label text-faint">{shortcut}</span>{/if}
</button>
