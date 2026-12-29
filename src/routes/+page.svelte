<script lang="ts">
  import "../app.css";
  import { onMount } from "svelte";
  import { onFilesDropped } from "$lib/api";
  import ClipInspector from "$lib/components/ClipInspector.svelte";
  import StatusBar from "$lib/components/StatusBar.svelte";
  import Timeline from "$lib/components/Timeline.svelte";
  import Toasts from "$lib/components/Toasts.svelte";
  import TopBar from "$lib/components/TopBar.svelte";
  import Welcome from "$lib/components/Welcome.svelte";
  import { handleShortcut } from "$lib/shortcuts";
  import { studio } from "$lib/studio.svelte";

  let hoveringFiles = $state(false);

  onMount(() => {
    void studio.start();
    const listening = onFilesDropped((hovering) => (hoveringFiles = hovering), dropFiles);
    return () => void listening.then((stop) => stop());
  });

  /** Files land on the track and the instant where they were dropped. */
  function dropFiles(paths: string[], x: number, y: number) {
    if (!studio.project) {
      studio.notify("Primero crea o abre un proyecto. Luego suelta aquí tus audios.");
      return;
    }
    const lane = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-track]");
    if (!lane) return void studio.importAudio(paths);
    const seconds = (x - lane.getBoundingClientRect().left) / studio.pixelsPerSecond;
    const at = Math.max(0, Math.round(seconds * studio.project.sampleRate));
    void studio.importAudio(paths, Number(lane.dataset.track), at);
  }
</script>

<svelte:window onkeydown={handleShortcut} />

<div class="flex h-screen flex-col">
  <TopBar />
  <div class={["ring-line", { recording: studio.isRecording }]}></div>

  <main class="relative flex min-h-0 flex-1 flex-col">
    {#if studio.loading}
      <p class="m-auto text-muted" role="status">Abriendo el estudio…</p>
    {:else if studio.project}
      <Timeline project={studio.project} />
      {#if studio.selection}
        <ClipInspector {...studio.selection} sampleRate={studio.project.sampleRate} />
      {/if}
    {:else}
      <Welcome />
    {/if}
    {#if hoveringFiles}
      <p
        class="pointer-events-none absolute inset-3 z-30 grid place-items-center rounded-panel border-2 border-dashed border-violet-bright bg-night/75 font-display text-title font-semibold"
      >
        Suelta para importar
      </p>
    {/if}
  </main>

  <StatusBar />
  <Toasts />
</div>

<style>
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
