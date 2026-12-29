<!-- Everything inside the window of a panel. `PanelWindow` puts it there. -->
<script lang="ts">
  import PanelContent from "$lib/components/shell/PanelContent.svelte";
  import Toasts from "$lib/components/shell/Toasts.svelte";
  import type { PanelName } from "$lib/panels";

  let { panel }: { panel: PanelName } = $props();
</script>

<main class="flex h-screen flex-col bg-panel"><PanelContent {panel} /></main>
<Toasts />
