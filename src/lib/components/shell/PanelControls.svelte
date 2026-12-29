<!-- Where a panel is, and closing it. -->
<script lang="ts">
  import AppWindow from "@lucide/svelte/icons/app-window";
  import Maximize2 from "@lucide/svelte/icons/maximize-2";
  import Minimize2 from "@lucide/svelte/icons/minimize-2";
  import PanelBottom from "@lucide/svelte/icons/panel-bottom";
  import PanelRight from "@lucide/svelte/icons/panel-right";
  import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
  import X from "@lucide/svelte/icons/x";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import MenuItem from "$lib/components/ui/MenuItem.svelte";
  import Popover from "$lib/components/ui/Popover.svelte";
  import { entriesOf, t } from "$lib/i18n/index.svelte";
  import type { PanelName } from "$lib/panels";
  import { studio } from "$lib/studio.svelte";

  let { panel }: { panel: PanelName } = $props();

  const ICONS = { bottom: PanelBottom, right: PanelRight };

  const place = $derived(studio.settings?.[`${panel}Place`] ?? "bottom");
  const full = $derived(studio.fullPanel === panel);
  const detached = $derived(studio.detached[panel]);
  const Icon = $derived(detached ? AppWindow : ICONS[place]);
</script>

<div class="flex shrink-0 items-center">
  <Popover label={t.panels.move}>
    {#snippet trigger()}<Icon size={16} />{/snippet}
    {#snippet children(close)}
      {#each entriesOf(t.panels.places) as [option, name] (option)}
        {const OptionIcon = $derived(ICONS[option])}
        <MenuItem
          chosen={!full && !detached && place === option}
          onclick={() => {
            close();
            void studio.movePanel(panel, option);
          }}><OptionIcon size={16} /> {name}</MenuItem
        >
      {/each}
      <MenuItem
        chosen={detached}
        onclick={() => {
          close();
          if (!detached) void studio.detachPanel(panel);
        }}><AppWindow size={16} /> {t.panels.window}</MenuItem
      >
      <hr class="my-1.5 border-line" />
      <MenuItem
        title={t.panels.resetHint}
        onclick={() => {
          close();
          void studio.resetPanels();
        }}><RotateCcw size={16} /> {t.panels.reset}</MenuItem
      >
    {/snippet}
  </Popover>
  {#if !detached}
    <IconButton
      label={full ? t.panels.restore : t.panels.enlarge}
      pressed={full}
      onclick={() => studio.toggleFull(panel)}
    >
      {#if full}<Minimize2 size={15} />{:else}<Maximize2 size={15} />{/if}
    </IconButton>
  {/if}
  <IconButton label={t.panels.close[panel]} onclick={() => studio.closePanel(panel)}>
    <X size={18} />
  </IconButton>
</div>
