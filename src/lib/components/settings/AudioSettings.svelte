<!-- How the microphone records. It is also shown next to the transport. -->
<script lang="ts">
  import { onMount } from "svelte";
  import SettingRow from "$lib/components/settings/SettingRow.svelte";
  import Switch from "$lib/components/ui/Switch.svelte";
  import { inputDevices } from "$lib/api";
  import { studio } from "$lib/studio.svelte";
  import type { InputDevice, Settings } from "$lib/types";

  let { settings }: { settings: Settings } = $props();

  let devices = $state.raw<InputDevice[]>([]);
  const connected = $derived(devices.some((device) => device.id === settings.inputDevice));

  onMount(() => {
    inputDevices().then(
      (found) => (devices = found),
      (error) => studio.fail(error),
    );
  });
</script>

<SettingRow name="Micrófono">
  <select
    class="h-9 w-72 max-w-full rounded-control border border-line bg-panel px-2"
    aria-label="Micrófono"
    value={settings.inputDevice ?? ""}
    disabled={studio.isRecording}
    onchange={(event) => studio.changeSettings({ inputDevice: event.currentTarget.value || null })}
  >
    <option value="">El predeterminado del sistema</option>
    {#each devices as device (device.id)}
      <option value={device.id}>{device.name}</option>
    {/each}
    {#if settings.inputDevice && !connected}
      <option value={settings.inputDevice}>El elegido antes (no está conectado)</option>
    {/if}
  </select>
</SettingRow>

<SettingRow
  small
  name="Contar antes de grabar"
  hint="Un compás de clics, al tempo del proyecto."
>
  <Switch
    label="Contar antes de grabar"
    on={settings.countIn}
    onclick={() => studio.changeSettings({ countIn: !settings.countIn })}
  />
</SettingRow>

<SettingRow
  small
  name="Escucharme mientras grabo"
  hint="Úsalo solo con audífonos: con parlantes se produce un pitido."
>
  <Switch
    label="Escucharme mientras grabo"
    on={settings.monitoring}
    disabled={studio.isRecording}
    onclick={() => studio.changeSettings({ monitoring: !settings.monitoring })}
  />
</SettingRow>

<SettingRow
  name="Corrección de latencia"
  hint="Si lo que grabas suena tarde, sube el número. Se aplica a las próximas grabaciones."
>
  <span class="flex items-center gap-2">
    <input
      type="number"
      min="-500"
      max="500"
      step="1"
      aria-label="Corrección de latencia, en milisegundos"
      class="digits h-9 w-24 rounded-control border border-line bg-panel px-2"
      value={settings.latencyMs}
      onchange={(event) =>
        studio.changeSettings({ latencyMs: Math.round(event.currentTarget.valueAsNumber) || 0 })}
    />
    ms
  </span>
</SettingRow>
