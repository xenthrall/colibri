<!-- How the microphone records. It is also shown next to the transport. -->
<script lang="ts">
  import { onMount } from "svelte";
  import SettingRow from "$lib/components/settings/SettingRow.svelte";
  import Switch from "$lib/components/ui/Switch.svelte";
  import { inputDevices } from "$lib/api";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { InputDevice, Settings } from "$lib/types";

  let { settings }: { settings: Settings } = $props();

  const nameOf = ({ name, input }: InputDevice) =>
    input === null ? name : t.settings.microphoneInput(name, input);

  let devices = $state.raw<InputDevice[]>([]);
  const connected = $derived(devices.some((device) => device.id === settings.inputDevice));

  onMount(() => {
    inputDevices().then(
      (found) => (devices = found),
      (error) => studio.fail(error),
    );
  });
</script>

<SettingRow name={t.settings.microphone}>
  <select
    class="h-9 w-72 max-w-full rounded-control border border-line bg-panel px-2"
    aria-label={t.settings.microphone}
    value={settings.inputDevice ?? ""}
    disabled={studio.isRecording}
    onchange={(event) => studio.changeSettings({ inputDevice: event.currentTarget.value || null })}
  >
    <option value="">{t.settings.defaultMicrophone}</option>
    {#each devices as device (device.id)}
      <option value={device.id}>{nameOf(device)}</option>
    {/each}
    {#if settings.inputDevice && !connected}
      <option value={settings.inputDevice}>{t.settings.missingMicrophone}</option>
    {/if}
  </select>
</SettingRow>

<SettingRow
  small
  name={t.settings.countIn}
  hint={t.settings.countInHint}
>
  <Switch
    label={t.settings.countIn}
    on={settings.countIn}
    onclick={() => studio.changeSettings({ countIn: !settings.countIn })}
  />
</SettingRow>

<SettingRow
  small
  name={t.settings.monitoring}
  hint={t.settings.monitoringHint}
>
  <Switch
    label={t.settings.monitoring}
    on={settings.monitoring}
    disabled={studio.isRecording}
    onclick={() => studio.changeSettings({ monitoring: !settings.monitoring })}
  />
</SettingRow>

<SettingRow
  name={t.settings.latency}
  hint={t.settings.latencyHint}
>
  <span class="flex items-center gap-2">
    <input
      type="number"
      min="-500"
      max="500"
      step="1"
      aria-label={t.settings.latencyLabel}
      class="digits h-9 w-24 rounded-control border border-line bg-panel px-2"
      value={settings.latencyMs}
      onchange={(event) =>
        studio.changeSettings({ latencyMs: Math.round(event.currentTarget.valueAsNumber) || 0 })}
    />
    ms
  </span>
</SettingRow>
