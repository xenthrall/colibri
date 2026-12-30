<script lang="ts">
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import Download from "@lucide/svelte/icons/download";
  import FileMusic from "@lucide/svelte/icons/file-music";
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import FolderPlus from "@lucide/svelte/icons/folder-plus";
  import Music from "@lucide/svelte/icons/music";
  import Save from "@lucide/svelte/icons/save";
  import SettingsIcon from "@lucide/svelte/icons/settings";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import MenuItem from "$lib/components/ui/MenuItem.svelte";
  import Popover from "$lib/components/ui/Popover.svelte";

  const blocked = $derived(studio.isRecording || studio.busy !== "");

  function choose(close: () => void, action: () => unknown) {
    return () => {
      close();
      action();
    };
  }
</script>

<Popover label={t.shell.projectMenu}>
  {#snippet trigger()}<ChevronDown size={18} />{/snippet}
  {#snippet children(close)}
    <MenuItem disabled={blocked} onclick={choose(close, studio.newProject)}>
      <FolderPlus size={16} /> {t.shell.newProject}
    </MenuItem>
    <MenuItem disabled={blocked} onclick={choose(close, () => studio.openProject())}>
      <FolderOpen size={16} /> {t.shell.openProject}
    </MenuItem>
    <MenuItem
      disabled={blocked || !studio.project}
      shortcut="Ctrl + S"
      onclick={choose(close, studio.save)}
    >
      <Save size={16} /> {t.shell.save}
    </MenuItem>
    <hr class="my-1.5 border-line" />
    <p class="px-2.5 py-1 text-label text-faint">{t.shell.demos}</p>
    {#each studio.demos as { name, description } (name)}
      <MenuItem
        disabled={blocked}
        title={t.shell.demoDescriptions[description]}
        onclick={choose(close, () => studio.openDemo(name))}
      >
        <Music size={16} />
        {name}
      </MenuItem>
    {/each}
    <hr class="my-1.5 border-line" />
    <MenuItem disabled={blocked || !studio.project} onclick={choose(close, () => studio.importAudio())}>
      <FileMusic size={16} /> {t.shell.importAudio}
    </MenuItem>
    <MenuItem
      disabled={blocked || studio.length === 0}
      onclick={choose(close, () => (studio.exporting = { type: "song" }))}
    >
      <Download size={16} /> {t.shell.exportAudio}
    </MenuItem>
    <hr class="my-1.5 border-line" />
    <MenuItem shortcut="Ctrl + ," onclick={choose(close, () => (studio.settingsOpen = true))}>
      <SettingsIcon size={16} /> {t.shell.settings}
    </MenuItem>
  {/snippet}
</Popover>
