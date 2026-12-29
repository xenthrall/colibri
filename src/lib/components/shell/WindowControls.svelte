<!-- What the title bar of the system would have. The top bar takes its place. -->
<script lang="ts">
  import Copy from "@lucide/svelte/icons/copy";
  import Minus from "@lucide/svelte/icons/minus";
  import Square from "@lucide/svelte/icons/square";
  import X from "@lucide/svelte/icons/x";
  import { onMount } from "svelte";
  import * as api from "$lib/api";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import { t } from "$lib/i18n/index.svelte";

  let maximized = $state(false);

  onMount(() => {
    const listening = api.onMaximized((now) => (maximized = now));
    return () => void listening.then((stop) => stop());
  });
</script>

<div class="flex" role="group" aria-label={t.shell.window}>
  <IconButton label={t.shell.minimize} onclick={api.minimizeWindow}><Minus size={16} /></IconButton>
  <IconButton
    label={maximized ? t.shell.restore : t.shell.maximize}
    onclick={api.toggleMaximizeWindow}
  >
    {#if maximized}<Copy size={14} class="-scale-x-100" />{:else}<Square size={13} />{/if}
  </IconButton>
  <IconButton label={t.shell.closeWindow} onclick={api.closeWindow}><X size={17} /></IconButton>
</div>
