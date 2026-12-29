<script lang="ts">
  import "../app.css";
  import { onMount } from "svelte";
  import { onFilesDropped } from "$lib/api";
  import Panel from "$lib/components/shell/Panel.svelte";
  import Mixer from "$lib/components/mixer/Mixer.svelte";
  import DrumMachine from "$lib/components/drums/DrumMachine.svelte";
  import MelodicPanel from "$lib/components/melodic/MelodicPanel.svelte";
  import SettingsDialog from "$lib/components/settings/SettingsDialog.svelte";
  import StatusBar from "$lib/components/shell/StatusBar.svelte";
  import Timeline from "$lib/components/timeline/Timeline.svelte";
  import Toasts from "$lib/components/shell/Toasts.svelte";
  import TopBar from "$lib/components/shell/TopBar.svelte";
  import Welcome from "$lib/components/shell/Welcome.svelte";
  import { language, t } from "$lib/i18n/index.svelte";
  import { keyboard } from "$lib/keyboard.svelte";
  import { handleShortcut } from "$lib/shortcuts";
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
    const listening = onFilesDropped((hovering) => (hoveringFiles = hovering), dropFiles);
    return () => void listening.then((stop) => stop());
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
  onkeydown={handleShortcut}
  onkeyup={(event) => keyboard.handleUp(event)}
  onblur={keyboard.releaseAll}
  onchange={({ target }) => {
    // An open list would keep the letters that are now notes.
    if (keyboard.on && target instanceof HTMLSelectElement) target.blur();
  }}
/>

<div class="flex h-screen flex-col">
  <TopBar />
  <div class={["ring-line", { recording: studio.isRecording }]}></div>

  <main class="relative flex min-h-0 flex-1 flex-col">
    {#if studio.loading}
      <p class="m-auto text-muted" role="status">{t.shell.opening}</p>
    {:else if studio.project && studio.settings}
      <div class="panels">
        <!-- `contents`, so it only decides whether the tracks can be used. -->
        <div class="contents" inert={studio.fullPanel !== null}>
          <Timeline project={studio.project} settings={studio.settings} />
        </div>
        {#if studio.editor && studio.editorShown}
          {const { track, pattern, instrument } = $derived(studio.editor)}
          <Panel
            panel="editor"
            label={t.shell.instrumentOf(track.name)}
            settings={studio.settings}
          >
            <div class="contents" style:--track={`var(--color-track-${track.color})`}>
              {#if instrument.type === "drums"}
                <DrumMachine {track} {pattern} kit={instrument} project={studio.project} />
              {:else}
                <MelodicPanel {track} {pattern} {instrument} project={studio.project} />
              {/if}
            </div>
          </Panel>
        {/if}
        {#if studio.mixerShown}
          <Panel panel="mixer" label={t.shell.mixer} settings={studio.settings}>
            <Mixer project={studio.project} />
          </Panel>
        {/if}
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

  <StatusBar />
  {#if studio.settingsOpen && studio.settings}
    <SettingsDialog settings={studio.settings} />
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
