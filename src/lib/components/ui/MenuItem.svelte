<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import type { Snippet } from "svelte";

  interface Props {
    onclick: () => unknown;
    disabled?: boolean;
    shortcut?: string;
    /** For lists where one option is chosen. */
    chosen?: boolean;
    title?: string;
    children: Snippet;
  }

  let { onclick, disabled = false, shortcut, chosen, title, children }: Props = $props();
</script>

<button
  type="button"
  class="flex w-full items-center gap-2.5 rounded-control px-2.5 py-1.5 text-left whitespace-nowrap hover:bg-hover disabled:pointer-events-none disabled:opacity-45"
  {title}
  aria-pressed={chosen}
  {disabled}
  {onclick}
>
  {@render children()}
  {#if chosen}<Check size={15} class="ml-auto text-violet-bright" />{/if}
  {#if shortcut}<span class="ml-auto pl-6 text-label text-faint">{shortcut}</span>{/if}
</button>
