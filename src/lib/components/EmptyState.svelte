<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    title: string;
    text: string;
    icon: Snippet;
    children?: Snippet;
  }

  let { title, text, icon, children }: Props = $props();
</script>

<section class="m-auto flex max-w-md flex-col items-center gap-3 p-8 text-center">
  <div class="mb-1 text-violet-bright">{@render icon()}</div>
  <h2 class="font-display text-title font-semibold text-balance">{title}</h2>
  <p class="text-pretty text-muted">{text}</p>
  {#if children}
    <div class="mt-3 flex gap-3">{@render children()}</div>
  {/if}
</section>
