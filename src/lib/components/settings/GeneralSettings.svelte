<script lang="ts">
  import SettingRow from "$lib/components/settings/SettingRow.svelte";
  import Choices from "$lib/components/ui/Choices.svelte";
  import { THEMES } from "$lib/settings";
  import { studio } from "$lib/studio.svelte";
  import type { Settings } from "$lib/types";

  let { settings }: { settings: Settings } = $props();
</script>

<SettingRow name="Tema" hint="Los colores de toda la aplicación.">
  <Choices
    label="Tema"
    options={THEMES}
    chosen={settings.theme}
    hint={(name) => name}
    onchoose={(theme) => studio.changeSettings({ theme })}
  />
</SettingRow>
