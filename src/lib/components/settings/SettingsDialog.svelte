<!-- The preferences of this computer. Every change is applied and saved at
     once. A new section is a component and a line in `sections`. -->
<script lang="ts">
  import AudioLines from "@lucide/svelte/icons/audio-lines";
  import Info from "@lucide/svelte/icons/info";
  import Magnet from "@lucide/svelte/icons/magnet";
  import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
  import X from "@lucide/svelte/icons/x";
  import { onMount } from "svelte";
  import AboutColibri from "$lib/components/settings/AboutColibri.svelte";
  import AudioSettings from "$lib/components/settings/AudioSettings.svelte";
  import EditingSettings from "$lib/components/settings/EditingSettings.svelte";
  import GeneralSettings from "$lib/components/settings/GeneralSettings.svelte";
  import Toasts from "$lib/components/shell/Toasts.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { Settings } from "$lib/types";

  let { settings }: { settings: Settings } = $props();

  type SettingsSection = "general" | "audio" | "editing" | "about";

  const sections = $derived<[SettingsSection, string, typeof Info][]>([
    ["general", t.settings.general, SlidersHorizontal],
    ["audio", t.settings.audio, AudioLines],
    ["editing", t.settings.editing, Magnet],
    ["about", t.settings.about, Info],
  ]);

  let section = $state<SettingsSection>("general");
  const title = $derived(sections.find(([id]) => id === section)?.[1]);

  let dialog: HTMLDialogElement;
  onMount(() => dialog.showModal());
</script>

<dialog
  bind:this={dialog}
  class="m-auto h-120 w-180 overflow-hidden rounded-panel border border-line bg-panel text-ink shadow-2xl backdrop:bg-canvas/70"
  aria-label={t.settings.title}
  onclose={() => (studio.settingsOpen = false)}
  onpointerdown={(event) => {
    // What is around it belongs to the dialog itself.
    if (event.target === dialog) dialog.close();
  }}
>
  <div class="grid h-full grid-cols-[11rem_1fr]">
    <nav class="flex flex-col gap-0.5 border-r border-line bg-canvas p-2.5" aria-label={t.settings.sections}>
      <h2 class="px-2.5 pt-1 pb-3 font-display text-base font-semibold">{t.settings.title}</h2>
      {#each sections as [id, name, Icon] (id)}
        <button
          type="button"
          class={[
            "flex h-9 items-center gap-2.5 rounded-control px-2.5 text-left transition-colors",
            id === section
              ? "bg-raised font-semibold text-violet-bright"
              : "text-muted hover:bg-hover hover:text-ink",
          ]}
          aria-current={id === section ? "page" : undefined}
          onclick={() => (section = id)}
        >
          <Icon size={16} />
          {name}
        </button>
      {/each}
    </nav>

    <div class="flex min-h-0 flex-col">
      <header class="flex items-center justify-between py-3 pr-3 pl-6">
        <h3 class="font-display text-base font-semibold">{title}</h3>
        <IconButton label={t.settings.close} onclick={() => dialog.close()}>
          <X size={18} />
        </IconButton>
      </header>
      <div class="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto px-6 pt-1 pb-6">
        {#if section === "general"}
          <GeneralSettings {settings} />
        {:else if section === "audio"}
          <AudioSettings {settings} />
        {:else if section === "editing"}
          <EditingSettings {settings} />
        {:else}
          <AboutColibri />
        {/if}
      </div>
    </div>
  </div>
  <!-- Nothing outside of an open dialog can be reached. -->
  <Toasts />
</dialog>
