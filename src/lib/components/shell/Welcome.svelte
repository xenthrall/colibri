<script lang="ts">
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import Music from "@lucide/svelte/icons/music";
  import illustration from "$lib/assets/colibri-illustration.svg";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import TextButton from "$lib/components/ui/TextButton.svelte";
  import Wordmark from "$lib/components/shell/Wordmark.svelte";

  const recent = $derived(studio.settings?.recent.slice(0, 4) ?? []);
  const folderName = (path: string) => path.split(/[/\\]/).pop() ?? path;
</script>

<section class="m-auto flex flex-col items-center p-4 text-center">
  <img src={illustration} alt="" class="h-[clamp(7rem,100vh-31rem,22rem)]" />
  <h2 class="mt-2 text-[3.5rem]"><Wordmark /></h2>
  <p class="mt-1 text-muted">{t.shell.tagline}</p>
  <div class="mt-4 flex gap-3">
    <TextButton primary onclick={studio.newProject}>{t.shell.create}</TextButton>
    <TextButton onclick={() => studio.openProject()}>
      <FolderOpen size={17} /> {t.shell.open}
    </TextButton>
  </div>
  {#if studio.demos.length > 0}
    <h3 class="mt-5 text-label text-faint">{t.shell.demos}</h3>
    <ul class="mt-2 flex flex-wrap justify-center gap-2">
      {#each studio.demos as { name, description } (name)}
        <li>
          <button
            type="button"
            class="flex items-center gap-3 rounded-control border border-line bg-panel px-3 py-2 text-left hover:bg-hover disabled:pointer-events-none disabled:opacity-40"
            disabled={studio.busy !== ""}
            onclick={() => studio.openDemo(name)}
          >
            <Music size={17} class="shrink-0 text-violet-bright" />
            <span>
              <span class="block font-semibold">{name}</span>
              <span class="block text-label text-faint">{t.shell.demoDescriptions[description]}</span>
            </span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  {#if recent.length > 0}
    <nav class="mt-4 flex max-w-2xl flex-wrap justify-center gap-1" aria-label={t.shell.recent}>
      {#each recent as folder (folder)}
        <button
          type="button"
          class="max-w-48 truncate rounded-control px-2.5 py-1 text-muted hover:bg-hover hover:text-ink"
          title={folder}
          onclick={() => studio.openProject(folder)}>{folderName(folder)}</button
        >
      {/each}
    </nav>
  {/if}
</section>
