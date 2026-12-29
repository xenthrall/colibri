<script lang="ts">
  import Monitor from "@lucide/svelte/icons/monitor";
  import Moon from "@lucide/svelte/icons/moon";
  import Sun from "@lucide/svelte/icons/sun";
  import MenuItem from "$lib/components/ui/MenuItem.svelte";
  import Popover from "$lib/components/ui/Popover.svelte";
  import { entriesOf, t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import { theme } from "$lib/theme.svelte";
  import type { Theme } from "$lib/types";

  const ICONS: Record<Theme, typeof Sun> = { light: Sun, dark: Moon, system: Monitor };
</script>

<Popover label={t.shell.theme}>
  {#snippet trigger()}
    {#if theme.current === "dark"}<Moon size={16} />{:else}<Sun size={16} />{/if}
  {/snippet}
  {#snippet children(close)}
    {#each entriesOf(t.settings.themes) as [value, name] (value)}
      {const Icon = ICONS[value]}
      <MenuItem
        chosen={studio.settings?.theme === value}
        onclick={() => {
          close();
          void studio.changeSettings({ theme: value });
        }}
      >
        <Icon size={16} />
        {name}
      </MenuItem>
    {/each}
  {/snippet}
</Popover>
