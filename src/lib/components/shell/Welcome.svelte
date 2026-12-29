<script lang="ts">
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import illustration from "$lib/assets/colibri-illustration.svg";
  import { studio } from "$lib/studio.svelte";
  import TextButton from "$lib/components/ui/TextButton.svelte";
  import Wordmark from "$lib/components/shell/Wordmark.svelte";

  const recent = $derived(studio.settings?.recent.slice(0, 4) ?? []);
  const folderName = (path: string) => path.split(/[/\\]/).pop() ?? path;
</script>

<section class="m-auto flex flex-col items-center p-4 text-center">
  <img src={illustration} alt="" class="h-[min(34vh,22rem)]" />
  <h2 class="mt-2 text-[3.5rem]"><Wordmark /></h2>
  <p class="mt-1 text-muted">Estudio de producción musical</p>
  <div class="mt-5 flex gap-3">
    <TextButton primary onclick={studio.newProject}>Crear proyecto</TextButton>
    <TextButton onclick={() => studio.openProject()}>
      <FolderOpen size={17} /> Abrir proyecto
    </TextButton>
  </div>
  {#if recent.length > 0}
    <nav class="mt-4 flex max-w-2xl flex-wrap justify-center gap-1" aria-label="Recientes">
      {#each recent as folder (folder)}
        <button
          type="button"
          class="max-w-48 truncate rounded-control px-2.5 py-1 text-muted hover:bg-hover hover:text-cream"
          title={folder}
          onclick={() => studio.openProject(folder)}>{folderName(folder)}</button
        >
      {/each}
    </nav>
  {/if}
</section>
