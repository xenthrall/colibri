<script lang="ts">
  import SettingRow from "$lib/components/settings/SettingRow.svelte";
  import Choices from "$lib/components/ui/Choices.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { Settings } from "$lib/types";

  let { settings }: { settings: Settings } = $props();
</script>

<SettingRow name={t.settings.language} hint={t.settings.languageHint}>
  <Choices
    label={t.settings.language}
    options={{ system: t.settings.asSystem, es: "Español", en: "English" }}
    chosen={settings.language}
    hint={(name) => name}
    onchoose={(language) => studio.changeSettings({ language })}
  />
</SettingRow>

<SettingRow name={t.settings.noteNames} hint={t.settings.noteNamesHint}>
  <Choices
    label={t.settings.noteNames}
    options={t.settings.noteNameOptions}
    chosen={settings.noteNames}
    hint={(name) => name}
    onchoose={(noteNames) => studio.changeSettings({ noteNames })}
  />
</SettingRow>

<SettingRow name={t.settings.theme} hint={t.settings.themeHint}>
  <Choices
    label={t.settings.theme}
    options={t.settings.themes}
    chosen={settings.theme}
    hint={(name) => name}
    onchoose={(theme) => studio.changeSettings({ theme })}
  />
</SettingRow>
