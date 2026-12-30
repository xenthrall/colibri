<!-- Also the title bar of the window: an empty place of it moves the window, and
     a double click there maximizes it. -->
<script lang="ts">
  import Download from "@lucide/svelte/icons/download";
  import Redo2 from "@lucide/svelte/icons/redo-2";
  import Undo2 from "@lucide/svelte/icons/undo-2";
  import { isMac } from "$lib/api";
  import mark from "$lib/assets/colibri-mark.svg";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import EditableName from "$lib/components/ui/EditableName.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import InputMeter from "$lib/components/transport/InputMeter.svelte";
  import MicrophonePanel from "$lib/components/transport/MicrophonePanel.svelte";
  import ProjectMenu from "$lib/components/shell/ProjectMenu.svelte";
  import Transport from "$lib/components/transport/Transport.svelte";
  import WindowControls from "$lib/components/shell/WindowControls.svelte";
</script>

<!-- The transport is in the center of the window while the sides leave room. -->
<header
  class={[
    "grid h-(--topbar-height) shrink-0 grid-cols-[minmax(0,1fr)_auto_minmax(max-content,1fr)] items-center gap-3 bg-panel pr-2",
    isMac ? "pl-20" : "pl-3",
  ]}
  data-tauri-drag-region="deep"
>
  <div class="flex min-w-0 items-center gap-1">
    <img src={mark} alt="" class={["mr-1 size-8 shrink-0", { "max-[1240px]:hidden": studio.project }]} />
    {#if studio.project}
      <div class="max-w-56 min-w-0">
        <h1 class="relative font-display text-[0.9375rem] leading-5 font-semibold">
          <!-- Makes the field as wide as its text. -->
          <span class="invisible block truncate px-1.5" aria-hidden="true">{studio.project.name}</span>
          <EditableName
            class="absolute inset-0"
            value={studio.project.name}
            label={t.shell.projectName}
            onrename={(name) => studio.edit({ type: "renameProject", name })}
          />
        </h1>
        <p class="truncate px-1 text-[0.6875rem] leading-4 text-faint">
          {studio.dirty ? t.shell.unsaved : t.shell.saved}
        </p>
      </div>
    {/if}
    <ProjectMenu />
    {#if studio.project}
      <div class="flex shrink-0">
        <IconButton
          label={t.shell.undo}
          disabled={!studio.canUndo || studio.isRecording}
          onclick={studio.undo}><Undo2 size={17} /></IconButton
        >
        <IconButton
          label={t.shell.redo}
          disabled={!studio.canRedo || studio.isRecording}
          onclick={studio.redo}><Redo2 size={17} /></IconButton
        >
      </div>
    {/if}
  </div>

  {#if studio.project && studio.settings}
    <Transport project={studio.project} settings={studio.settings} />
  {:else}
    <span></span>
  {/if}

  <div class="flex items-center justify-end gap-1.5">
    {#if studio.project && studio.settings}
      {#if studio.armedTrack !== null}
        <InputMeter level={studio.level} clipped={studio.clipped} />
      {/if}
      <MicrophonePanel settings={studio.settings} />
      <button
        type="button"
        class="flex h-8 shrink-0 items-center gap-2 rounded-control bg-raised px-3 font-semibold transition-colors hover:bg-hover disabled:pointer-events-none disabled:opacity-40"
        title={t.shell.exportHint}
        disabled={studio.length === 0 || studio.isRecording || studio.busy !== ""}
        onclick={() => (studio.exporting = { type: "song" })}
      >
        <Download size={16} /> <span class="max-[1240px]:sr-only">{t.shell.export}</span>
      </button>
    {/if}
    {#if !isMac}
      {#if studio.project}<span class="ml-1 h-5 w-px bg-line"></span>{/if}
      <WindowControls />
    {/if}
  </div>
</header>
