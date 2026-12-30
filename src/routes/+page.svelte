<script lang="ts">
  import "../app.css";
  import { onMount } from "svelte";
  import { closePanelWindow, onFilesDropped, onPanelClosing } from "$lib/api";
  import { assistant } from "$lib/assistant.svelte";
  import AssistantPanel from "$lib/components/assistant/AssistantPanel.svelte";
  import ExportDialog from "$lib/components/shell/ExportDialog.svelte";
  import FitDialog from "$lib/components/timeline/FitDialog.svelte";
  import NotesDialog from "$lib/components/timeline/NotesDialog.svelte";
  import Panel from "$lib/components/shell/Panel.svelte";
  import PanelWindow from "$lib/components/shell/PanelWindow.svelte";
  import SettingsDialog from "$lib/components/settings/SettingsDialog.svelte";
  import StatusBar from "$lib/components/shell/StatusBar.svelte";
  import Timeline from "$lib/components/timeline/Timeline.svelte";
  import Toasts from "$lib/components/shell/Toasts.svelte";
  import TopBar from "$lib/components/shell/TopBar.svelte";
  import Welcome from "$lib/components/shell/Welcome.svelte";
  import { language, t } from "$lib/i18n/index.svelte";
  import { PANELS } from "$lib/panels";
  import { listeners } from "$lib/shortcuts";
  import { studio } from "$lib/studio.svelte";
  import { theme } from "$lib/theme.svelte";

  // Before anything is drawn, because the canvases read their color from it.
  $effect.pre(() => {
    document.documentElement.dataset.theme = theme.current;
  });

  $effect(() => {
    document.documentElement.lang = language.current;
  });

  let hoveringFiles = $state(false);

  onMount(() => {
    void studio.start();
    const listening = [
      onFilesDropped((hovering) => (hoveringFiles = hovering), dropFiles),
      // Closing the window of a panel brings it back next to the tracks.
      onPanelClosing((panel) =>
        studio.detached[panel] ? studio.attachPanel(panel) : closePanelWindow(panel),
      ),
    ];
    return () => listening.forEach((one) => void one.then((stop) => stop()));
  });

  /** Files land on the track and the instant where they were dropped. */
  function dropFiles(paths: string[], x: number, y: number) {
    if (!studio.project) {
      studio.notify(t.messages.dropWithoutProject);
      return;
    }
    const lane = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-track]");
    const track = studio.project.tracks.find(({ id }) => id === Number(lane?.dataset.track));
    if (!lane || track?.content.type !== "audio") return void studio.importAudio(paths);
    const seconds = (x - lane.getBoundingClientRect().left) / studio.pixelsPerSecond;
    const at = Math.max(0, Math.round(seconds * studio.project.sampleRate));
    void studio.importAudio(paths, track.id, at);
  }
</script>

<svelte:window
  onkeydown={listeners.onkeydown}
  onkeyup={listeners.onkeyup}
  onblur={listeners.onblur}
  onchange={listeners.onchange}
/>

<div class="flex h-screen flex-col">
  <TopBar />
  <div class={["ring-line", { recording: studio.isRecording }]}></div>

  <main class="relative flex min-h-0 flex-1 flex-col">
    {#if studio.loading}
      <p class="m-auto text-muted" role="status">{t.shell.opening}</p>
    {:else if studio.project && studio.settings}
      <div class="flex min-h-0 flex-1">
        <div class="panels">
          <!-- `contents`, so it only decides whether the tracks can be used. -->
          <div class="contents" inert={studio.fullPanel !== null}>
            <Timeline project={studio.project} settings={studio.settings} />
          </div>
          {#each PANELS as panel (panel)}
            {#if studio.isPanelShown(panel) && studio.detached[panel]}
              <PanelWindow {panel} />
            {:else if studio.isPanelShown(panel)}
              <Panel {panel} settings={studio.settings} />
            {/if}
          {/each}
        </div>
        {#if assistant.open}<AssistantPanel settings={studio.settings} />{/if}
      </div>
    {:else}
      <Welcome />
    {/if}
    {#if hoveringFiles}
      <p
        class="pointer-events-none absolute inset-3 z-30 grid place-items-center rounded-panel border-2 border-dashed border-violet-bright bg-canvas/75 font-display text-title font-semibold"
      >
        {t.shell.dropToImport}
      </p>
    {/if}
  </main>

  {#if studio.project}<StatusBar />{/if}
  {#if studio.settingsSection && studio.settings}
    <SettingsDialog settings={studio.settings} section={studio.settingsSection} />
  {:else if studio.exporting && studio.project}
    <ExportDialog project={studio.project} asked={studio.exporting} />
  {:else if studio.fitting !== null && studio.project && studio.selection?.type === "audio"}
    <FitDialog project={studio.project} clip={studio.selection.clip} />
  {:else if studio.transcribing !== null && studio.project && studio.selection?.type === "audio"}
    <NotesDialog project={studio.project} clip={studio.selection.clip} />
  {:else}
    <Toasts />
  {/if}
</div>

<style>
  /* The tracks, a place below them and another at their right. */
  .panels {
    display: grid;
    flex: 1;
    grid-template: minmax(0, 1fr) auto / minmax(0, 1fr) auto;
    min-width: 0;
    min-height: 0;
    container-type: size;
  }

  /* The ring of the logo, stretched along the whole studio. */
  .ring-line {
    height: 2px;
    flex-shrink: 0;
    background: var(--gradient-ring);
  }

  .ring-line.recording {
    background: var(--color-rec);
  }
</style>
