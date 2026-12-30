<!-- What to export and in which format. Where, the system asks later. -->
<script lang="ts">
  import Download from "@lucide/svelte/icons/download";
  import X from "@lucide/svelte/icons/x";
  import Dialog from "$lib/components/shell/Dialog.svelte";
  import Choices from "$lib/components/ui/Choices.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import TextButton from "$lib/components/ui/TextButton.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { ExportPart, Project } from "$lib/types";

  let { project, asked }: { project: Project; asked: ExportPart } = $props();

  const tracks = $derived(project.tracks.filter(({ content }) => content.clips.length > 0));
  // The window opens again for each request, so only the first one matters.
  // svelte-ignore state_referenced_locally
  let type = $state(asked.type);
  // svelte-ignore state_referenced_locally
  let track = $state(asked.type === "track" ? asked.track : tracks[0]?.id);
  let close = $state<() => void>();

  const texts = $derived(t.exporting);
  const nothing = $derived(tracks.length === 0);

  function start() {
    const chosen = tracks.find(({ id }) => id === track);
    close?.();
    if (type === "song") void studio.exportAudio({ type }, project.name);
    else if (type === "tracks") {
      void studio.exportAudio({ type }, texts.folder(project.name));
    } else if (chosen) {
      void studio.exportAudio({ type, track: chosen.id }, `${project.name} - ${chosen.name}`);
    }
  }
</script>

<Dialog
  label={texts.title}
  class="w-128"
  bind:close
  onclose={() => (studio.exporting = null)}
>
  <header class="flex items-center justify-between py-3 pr-3 pl-6">
    <h2 class="font-display text-base font-semibold">{texts.title}</h2>
    <IconButton label={texts.close} onclick={() => close?.()}><X size={18} /></IconButton>
  </header>

  <div class="flex flex-col gap-6 px-6 pt-1 pb-6">
    <section>
      <h3 class="mb-2 font-semibold">{texts.what}</h3>
      <Choices
        label={texts.what}
        options={texts.parts}
        chosen={type}
        hint={(name) => name}
        onchoose={(part) => (type = part)}
      />
      {#if type === "track"}
        <select
          class="mt-3 h-8 w-full rounded-control bg-raised px-2.5"
          aria-label={texts.track}
          bind:value={track}
        >
          {#each tracks as { id, name } (id)}<option value={id}>{name}</option>{/each}
        </select>
      {/if}
      <p class="mt-2 text-label text-faint">{texts.partHints[type]}</p>
    </section>

    <section>
      <h3 class="mb-2 font-semibold">{texts.format}</h3>
      <Choices
        label={texts.format}
        options={texts.formats}
        chosen={studio.exportFormat}
        hint={(_, format) => texts.formatHints[format]}
        onchoose={(format) => (studio.exportFormat = format)}
      />
      <p class="mt-2 text-label text-faint">{texts.formatHints[studio.exportFormat]}</p>
    </section>

    <div class="flex justify-end gap-2">
      <TextButton onclick={() => close?.()}>{texts.cancel}</TextButton>
      <TextButton primary disabled={nothing} onclick={start}>
        <Download size={16} /> {texts.start}
      </TextButton>
    </div>
  </div>
</Dialog>
