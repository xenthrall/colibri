<!-- A preference: what it is, and its control. Without room for both, the
     control goes below. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    name: string;
    hint?: string;
    /** For a switch, which always fits at the side. */
    small?: boolean;
    children: Snippet;
  }

  let { name, hint, small = false, children }: Props = $props();
</script>

<div class="@container">
  <div
    class={[
      "flex gap-x-6 gap-y-2",
      small
        ? "items-start justify-between"
        : "flex-col @md:flex-row @md:items-start @md:justify-between",
    ]}
  >
    <div class="min-w-0 @md:max-w-72">
      <p class="font-semibold">{name}</p>
      {#if hint}<p class="text-label text-faint">{hint}</p>{/if}
    </div>
    <div class={["shrink-0", small ? "pt-0.5" : "max-w-full"]}>{@render children()}</div>
  </div>
</div>
