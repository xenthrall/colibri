<script lang="ts">
  import "../app.css";
  import TriangleAlert from "@lucide/svelte/icons/triangle-alert";
  import { onMount } from "svelte";
  import ClipInspector from "$lib/components/ClipInspector.svelte";
  import DemoBar from "$lib/components/DemoBar.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import StatusBar from "$lib/components/StatusBar.svelte";
  import TextButton from "$lib/components/TextButton.svelte";
  import Timeline from "$lib/components/Timeline.svelte";
  import TopBar from "$lib/components/TopBar.svelte";
  import Welcome from "$lib/components/Welcome.svelte";
  import { studio } from "$lib/studio.svelte";

  onMount(() => studio.load());

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape") studio.selectedClipId = null;
  }
</script>

<svelte:window {onkeydown} />

<div class="flex h-screen flex-col">
  <DemoBar />
  <TopBar />
  <div class={["ring-line", { recording: studio.isRecording }]}></div>

  <main class="flex min-h-0 flex-1 flex-col">
    {#if studio.status === "loading"}
      <p class="m-auto text-muted" role="status">Abriendo el estudio…</p>
    {:else if studio.status === "error"}
      <EmptyState title="No se pudo abrir el proyecto" text={studio.error}>
        {#snippet icon()}
          <TriangleAlert size={36} strokeWidth={1.5} class="text-track-gold" />
        {/snippet}
        <TextButton primary onclick={() => studio.showPreview("tracks")}>
          Intentar de nuevo
        </TextButton>
      </EmptyState>
    {:else if studio.project}
      <Timeline project={studio.project} />
      {#if studio.selection}
        <ClipInspector {...studio.selection} sampleRate={studio.project.sampleRate} />
      {/if}
    {:else}
      <Welcome />
    {/if}
  </main>

  <StatusBar />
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
