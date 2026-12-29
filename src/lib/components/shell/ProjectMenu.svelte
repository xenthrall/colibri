<script lang="ts">
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import Download from "@lucide/svelte/icons/download";
  import FileMusic from "@lucide/svelte/icons/file-music";
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import FolderPlus from "@lucide/svelte/icons/folder-plus";
  import Music from "@lucide/svelte/icons/music";
  import Save from "@lucide/svelte/icons/save";
  import SettingsIcon from "@lucide/svelte/icons/settings";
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

<Popover label="Menú del proyecto">
  {#snippet trigger()}<ChevronDown size={18} />{/snippet}
  {#snippet children(close)}
    <MenuItem disabled={blocked} onclick={choose(close, studio.newProject)}>
      <FolderPlus size={16} /> Proyecto nuevo…
    </MenuItem>
    <MenuItem disabled={blocked} onclick={choose(close, () => studio.openProject())}>
      <FolderOpen size={16} /> Abrir proyecto…
    </MenuItem>
    <MenuItem
      disabled={blocked || !studio.project}
      shortcut="Ctrl + S"
      onclick={choose(close, studio.save)}
    >
      <Save size={16} /> Guardar
    </MenuItem>
    <hr class="my-1.5 border-line" />
    <p class="px-2.5 py-1 text-label text-faint">Demos para experimentar</p>
    {#each studio.demos as { name, description } (name)}
      <MenuItem
        disabled={blocked}
        title={description}
        onclick={choose(close, () => studio.openDemo(name))}
      >
        <Music size={16} />
        {name}
      </MenuItem>
    {/each}
    <hr class="my-1.5 border-line" />
    <MenuItem disabled={blocked || !studio.project} onclick={choose(close, () => studio.importAudio())}>
      <FileMusic size={16} /> Importar audio…
    </MenuItem>
    <MenuItem disabled={blocked || !studio.project} onclick={choose(close, studio.exportMix)}>
      <Download size={16} /> Exportar mezcla a WAV…
    </MenuItem>
    <hr class="my-1.5 border-line" />
    <MenuItem shortcut="Ctrl + ," onclick={choose(close, () => (studio.settingsOpen = true))}>
      <SettingsIcon size={16} /> Configuración…
    </MenuItem>
  {/snippet}
</Popover>
