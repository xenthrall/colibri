<!-- A named group of controls. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  let { title, hint, children }: { title: string; hint: string; children: Snippet } = $props();
</script>

<fieldset class="min-w-0" title={hint}>
  <legend class="mb-1.5 font-semibold">{title}</legend>
  <div class="grid grid-cols-2 gap-x-4 gap-y-2">{@render children()}</div>
</fieldset>
