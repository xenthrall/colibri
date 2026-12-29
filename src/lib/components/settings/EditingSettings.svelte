<script lang="ts">
  import SettingRow from "$lib/components/settings/SettingRow.svelte";
  import Choices from "$lib/components/ui/Choices.svelte";
  import Switch from "$lib/components/ui/Switch.svelte";
  import { SNAP_STEPS, TIMELINE_UNITS, TRACK_SIZES } from "$lib/settings";
  import { studio } from "$lib/studio.svelte";
  import type { Settings } from "$lib/types";

  let { settings }: { settings: Settings } = $props();
</script>

<SettingRow
  small
  name="Ajustar a la cuadrícula"
  hint="Lo que mueves se pega a la línea más cercana. Con Alt se ignora por un momento."
>
  <Switch
    label="Ajustar a la cuadrícula"
    on={settings.snap}
    onclick={() => studio.changeSettings({ snap: !settings.snap })}
  />
</SettingRow>

<SettingRow name="Líneas de la cuadrícula">
  <Choices
    label="Líneas de la cuadrícula"
    options={SNAP_STEPS}
    chosen={settings.snapTo}
    hint={(name) => name}
    onchoose={(snapTo) => studio.changeSettings({ snapTo })}
  />
</SettingRow>

<SettingRow
  name="Unidad de la línea de tiempo"
  hint="En segundos, los audios se ajustan a los segundos."
>
  <Choices
    label="Unidad de la línea de tiempo"
    options={TIMELINE_UNITS}
    chosen={settings.timelineUnit}
    hint={(name) => name}
    onchoose={(timelineUnit) => studio.changeSettings({ timelineUnit })}
  />
</SettingRow>

<SettingRow name="Altura de las pistas">
  <Choices
    label="Altura de las pistas"
    options={TRACK_SIZES}
    chosen={settings.trackSize}
    hint={(name) => name}
    onchoose={(trackSize) => studio.changeSettings({ trackSize })}
  />
</SettingRow>
