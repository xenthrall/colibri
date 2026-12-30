<!-- The preferences of this computer. Every change is applied and saved at
     once. A new section is a component and a line in `sections`. -->
<script lang="ts">
  import AudioLines from "@lucide/svelte/icons/audio-lines";
  import Info from "@lucide/svelte/icons/info";
  import Magnet from "@lucide/svelte/icons/magnet";
  import Sparkles from "@lucide/svelte/icons/sparkles";
  import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
  import X from "@lucide/svelte/icons/x";
  import AboutColibri from "$lib/components/settings/AboutColibri.svelte";
  import AssistantSettings from "$lib/components/settings/AssistantSettings.svelte";
  import AudioSettings from "$lib/components/settings/AudioSettings.svelte";
  import EditingSettings from "$lib/components/settings/EditingSettings.svelte";
  import GeneralSettings from "$lib/components/settings/GeneralSettings.svelte";
  import Dialog from "$lib/components/shell/Dialog.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { type SettingsSection, studio } from "$lib/studio.svelte";
  import type { Settings } from "$lib/types";

  let { settings, section }: { settings: Settings; section: SettingsSection } = $props();

  const sections = $derived<[SettingsSection, string, typeof Info][]>([
    ["general", t.settings.general, SlidersHorizontal],
    ["audio", t.settings.audio, AudioLines],
    ["editing", t.settings.editing, Magnet],
    ["assistant", t.assistant.title, Sparkles],
    ["about", t.settings.about, Info],
  ]);

  const title = $derived(sections.find(([id]) => id === section)?.[1]);

  let close = $state<() => void>();
</script>

<Dialog
  label={t.settings.title}
  class="h-120 w-180"
  bind:close
  onclose={() => (studio.settingsSection = null)}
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
          onclick={() => (studio.settingsSection = id)}
        >
          <Icon size={16} />
          {name}
        </button>
      {/each}
    </nav>

    <div class="flex min-h-0 flex-col">
      <header class="flex items-center justify-between py-3 pr-3 pl-6">
        <h3 class="font-display text-base font-semibold">{title}</h3>
        <IconButton label={t.settings.close} onclick={() => close?.()}>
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
        {:else if section === "assistant"}
          <AssistantSettings {settings} />
        {:else}
          <AboutColibri />
        {/if}
      </div>
    </div>
  </div>
</Dialog>
