<script lang="ts">
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import Music from "@lucide/svelte/icons/music";
  import illustration from "$lib/assets/colibri-illustration.svg";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import TextButton from "$lib/components/ui/TextButton.svelte";
  import Wordmark from "$lib/components/shell/Wordmark.svelte";

  /** Of each list. More would not fit in the smallest window. */
  const SHOWN = 4;
  const partsOf = (folder: string) => folder.split(/[/\\]/);
  const nameOf = (folder: string) => partsOf(folder).at(-1) ?? folder;
  /** The folder where it is, without the whole path. */
  const placeOf = (folder: string) => partsOf(folder).slice(-3, -1).join(" / ");

  // The demos already have their own list.
  const isDemo = (folder: string) =>
    partsOf(folder).at(-2) === "demos" && studio.demos.some(({ name }) => name === nameOf(folder));
  const recent = $derived(
    (studio.settings?.recent ?? []).filter((folder) => !isDemo(folder)).slice(0, SHOWN),
  );
</script>

{#snippet project(Icon: typeof Music, name: string, about: string, open: () => unknown)}
  <button
    type="button"
    class="flex w-full items-center gap-3 rounded-control px-3 py-1.5 text-left transition-colors hover:bg-raised disabled:pointer-events-none disabled:opacity-40"
    disabled={studio.busy !== ""}
    onclick={open}
  >
    <Icon size={17} class="shrink-0 text-violet-bright" />
    <span class="min-w-0">
      <span class="block truncate font-semibold">{name}</span>
      <span class="block truncate text-label text-faint">{about}</span>
    </span>
  </button>
{/snippet}

<section class="m-auto flex flex-col items-center p-4 text-center">
  <img src={illustration} alt="" class="h-[clamp(7rem,100vh-32rem,22rem)]" />
  <h2 class="mt-2 text-[3.5rem]"><Wordmark /></h2>
  <p class="mt-1 text-muted">{t.shell.tagline}</p>
  <div class="mt-4 flex gap-3">
    <TextButton primary onclick={studio.newProject}>{t.shell.create}</TextButton>
    <TextButton onclick={() => studio.openProject()}>
      <FolderOpen size={17} /> {t.shell.open}
    </TextButton>
  </div>
  <div class="mt-7 grid auto-cols-[22rem] grid-flow-col gap-8 text-left">
    {#if recent.length > 0}
      <nav aria-labelledby="recent">
        <h3 id="recent" class="mb-1.5 px-3 text-label text-faint">{t.shell.recent}</h3>
        {#each recent as folder (folder)}
          {@render project(FolderOpen, nameOf(folder), placeOf(folder), () => studio.openProject(folder))}
        {/each}
      </nav>
    {/if}
    {#if studio.demos.length > 0}
      <nav aria-labelledby="demos">
        <h3 id="demos" class="mb-1.5 px-3 text-label text-faint">{t.shell.demos}</h3>
        {#each studio.demos.slice(0, SHOWN) as { name, description } (name)}
          {@render project(Music, name, t.shell.demoDescriptions[description], () => studio.openDemo(name))}
        {/each}
      </nav>
    {/if}
  </div>
</section>
