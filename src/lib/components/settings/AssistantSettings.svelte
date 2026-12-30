<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "$lib/api";
  import { assistant } from "$lib/assistant.svelte";
  import SettingRow from "$lib/components/settings/SettingRow.svelte";
  import Choices from "$lib/components/ui/Choices.svelte";
  import Switch from "$lib/components/ui/Switch.svelte";
  import TextButton from "$lib/components/ui/TextButton.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { errorText } from "$lib/problems";
  import { studio } from "$lib/studio.svelte";
  import type { Provider, Settings } from "$lib/types";

  let { settings }: { settings: Settings } = $props();

  const texts = $derived(t.assistant);
  const provider = $derived(settings.assistantProvider);

  let key = $state("");
  let trying = $state(false);
  let result = $state<{ provider: Provider; text: string; works: boolean } | null>(null);
  /** What each provider said that it has. */
  let offered = $state.raw<Partial<Record<Provider, string[]>>>({});

  const models = $derived.by(() => {
    const known = offered[provider] ?? assistant.provider?.models ?? [];
    const { model } = assistant;
    return model && !known.includes(model) ? [model, ...known] : known;
  });

  onMount(() => void assistant.load());

  async function save() {
    if (key.trim() && (await assistant.saveKey(provider, key))) {
      key = "";
      await tryKey();
    }
  }

  async function tryKey() {
    const asked = provider;
    trying = true;
    result = null;
    try {
      const models = await api.assistantModels(asked);
      offered = { ...offered, [asked]: models };
      result = { provider: asked, text: texts.keyWorks, works: true };
    } catch (error) {
      result = { provider: asked, text: errorText(error), works: false };
    }
    trying = false;
  }
</script>

<SettingRow small name={texts.use} hint={texts.useHint}>
  <Switch
    label={texts.use}
    on={settings.assistant}
    onclick={() => studio.changeSettings({ assistant: !settings.assistant })}
  />
</SettingRow>

<SettingRow name={texts.provider} hint={texts.providerHint}>
  <Choices
    label={texts.provider}
    options={texts.providers}
    chosen={provider}
    hint={(name) => name}
    onchoose={(assistantProvider) => {
      key = "";
      void studio.changeSettings({ assistantProvider });
    }}
  />
</SettingRow>

<SettingRow name={texts.model}>
  <select
    class="h-8 max-w-64 rounded-control bg-raised px-2.5"
    aria-label={texts.model}
    value={assistant.model}
    onchange={(event) =>
      studio.changeSettings({
        assistantModels: { ...settings.assistantModels, [provider]: event.currentTarget.value },
      })}
  >
    {#each models as model (model)}<option value={model}>{model}</option>{/each}
  </select>
</SettingRow>

<section>
  <h4 class="font-semibold">{texts.key(texts.providers[provider])}</h4>
  <p class="text-label text-faint">{texts.keyHint(texts.keyPlaces[provider])}</p>
  {#if texts.providerNotes[provider]}
    <p class="text-label text-faint">{texts.providerNotes[provider]}</p>
  {/if}
  <form
    class="mt-2 flex flex-wrap items-center gap-2"
    onsubmit={(event) => {
      event.preventDefault();
      void save();
    }}
  >
    <input
      type="password"
      autocomplete="off"
      spellcheck="false"
      class="h-8 min-w-0 flex-1 rounded-control border border-line bg-canvas px-2.5 placeholder:text-faint"
      aria-label={texts.key(texts.providers[provider])}
      placeholder={assistant.provider?.hasKey ? texts.keySaved : texts.keyMissing}
      bind:value={key}
    />
    <TextButton primary disabled={!key.trim() || trying} onclick={save}>{texts.saveKey}</TextButton>
  </form>
  {#if assistant.provider?.hasKey}
    <div class="mt-2 flex gap-2">
      <TextButton disabled={trying} onclick={tryKey}>{texts.tryKey}</TextButton>
      <TextButton
        disabled={trying}
        onclick={() => {
          result = null;
          void assistant.saveKey(provider, "");
        }}>{texts.removeKey}</TextButton
      >
    </div>
  {/if}
  <p class="mt-2 text-label select-text" role="status">
    {#if trying}
      <span class="text-muted">{texts.trying}</span>
    {:else if result?.provider === provider}
      <span class={result.works ? "text-violet-bright" : "text-track-gold"}>{result.text}</span>
    {/if}
  </p>
</section>
