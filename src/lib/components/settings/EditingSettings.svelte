<script lang="ts">
  import SettingRow from "$lib/components/settings/SettingRow.svelte";
  import Choices from "$lib/components/ui/Choices.svelte";
  import Switch from "$lib/components/ui/Switch.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { Settings } from "$lib/types";

  let { settings }: { settings: Settings } = $props();
</script>

<SettingRow
  small
  name={t.settings.snap}
  hint={t.settings.snapHint}
>
  <Switch
    label={t.settings.snap}
    on={settings.snap}
    onclick={() => studio.changeSettings({ snap: !settings.snap })}
  />
</SettingRow>

<SettingRow name={t.settings.snapTo}>
  <Choices
    label={t.settings.snapTo}
    options={t.settings.snapSteps}
    chosen={settings.snapTo}
    hint={(name) => name}
    onchoose={(snapTo) => studio.changeSettings({ snapTo })}
  />
</SettingRow>

<SettingRow
  name={t.settings.timelineUnit}
  hint={t.settings.timelineUnitHint}
>
  <Choices
    label={t.settings.timelineUnit}
    options={t.settings.timelineUnits}
    chosen={settings.timelineUnit}
    hint={(name) => name}
    onchoose={(timelineUnit) => studio.changeSettings({ timelineUnit })}
  />
</SettingRow>

<SettingRow name={t.settings.trackSize}>
  <Choices
    label={t.settings.trackSize}
    options={t.settings.trackSizes}
    chosen={settings.trackSize}
    hint={(name) => name}
    onchoose={(trackSize) => studio.changeSettings({ trackSize })}
  />
</SettingRow>

{#each ["editor", "mixer"] as const as panel (panel)}
  {const name = $derived(t.panels[`${panel}Place`])}
  <SettingRow {name} hint={panel === "mixer" ? t.panels.placeHint : undefined}>
    <Choices
      label={name}
      options={t.panels.places}
      chosen={settings[`${panel}Place`]}
      hint={(place) => place}
      onchoose={(place) => studio.movePanel(panel, place)}
    />
  </SettingRow>
{/each}
