<script lang="ts">
  import Download from "@lucide/svelte/icons/download";
  import Redo2 from "@lucide/svelte/icons/redo-2";
  import Undo2 from "@lucide/svelte/icons/undo-2";
  import mark from "$lib/assets/colibri-mark.svg";
  import { studio } from "$lib/studio.svelte";
  import EditableName from "$lib/components/ui/EditableName.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import InputMeter from "$lib/components/transport/InputMeter.svelte";
  import MicrophonePanel from "$lib/components/transport/MicrophonePanel.svelte";
  import ProjectMenu from "$lib/components/shell/ProjectMenu.svelte";
  import Transport from "$lib/components/transport/Transport.svelte";
</script>

<header
  class="grid h-(--topbar-height) shrink-0 grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-4 bg-panel px-4 max-[1240px]:grid-cols-[minmax(0,1fr)_auto_auto]"
>
  <div class="flex min-w-0 items-center gap-2">
    <img src={mark} alt="" class="size-11 shrink-0 max-[1240px]:hidden" />
    <div class="min-w-0 flex-1">
      <h1 class="font-display text-lg font-semibold">
        {#if studio.project}
          <EditableName
            value={studio.project.name}
            label="Nombre del proyecto"
            onrename={(name) => studio.edit({ type: "renameProject", name })}
          />
        {:else}
          <span class="px-1">Colibrí</span>
        {/if}
      </h1>
      <p class="truncate px-1 text-label text-faint">
        {#if !studio.project}
          Ningún proyecto abierto
        {:else if studio.dirty}
          Cambios sin guardar
        {:else}
          Guardado
        {/if}
      </p>
    </div>
    <div class="flex shrink-0">
      <ProjectMenu />
      <IconButton
        label="Deshacer (Ctrl+Z)"
        disabled={!studio.canUndo || studio.isRecording}
        onclick={studio.undo}><Undo2 size={18} /></IconButton
      >
      <IconButton
        label="Rehacer (Ctrl+Mayús+Z)"
        disabled={!studio.canRedo || studio.isRecording}
        onclick={studio.redo}><Redo2 size={18} /></IconButton
      >
    </div>
  </div>

  <Transport />

  <div class="flex min-w-0 items-center justify-end gap-3">
    {#if studio.settings}
      <div class="flex min-w-0 max-[1240px]:max-w-44 flex-col items-end gap-2">
        <MicrophonePanel settings={studio.settings} />
        <InputMeter
          open={studio.armedTrack !== null}
          level={studio.level}
          clipped={studio.clipped}
        />
      </div>
    {/if}
    <button
      type="button"
      class="flex h-9 shrink-0 items-center gap-2 rounded-control bg-raised px-3 font-semibold transition-colors hover:bg-hover disabled:pointer-events-none disabled:opacity-40"
      title="Exportar la mezcla a un archivo WAV"
      disabled={studio.length === 0 || studio.isRecording || studio.busy !== ""}
      onclick={studio.exportMix}
    >
      <Download size={16} /> <span class="max-[1150px]:sr-only">Exportar</span>
    </button>
  </div>
</header>
