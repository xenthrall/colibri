<script lang="ts">
  import Mic from "@lucide/svelte/icons/mic";
  import { inputDevices } from "$lib/api";
  import { studio } from "$lib/studio.svelte";
  import type { InputDevice, Settings } from "$lib/types";
  import Popover from "$lib/components/ui/Popover.svelte";

  let { settings }: { settings: Settings } = $props();

  let devices = $state.raw<InputDevice[]>([]);
  const chosen = $derived(devices.find((device) => device.id === settings.inputDevice));
  const name = $derived(settings.inputDevice ? (chosen?.name ?? "Otro micrófono") : "Micrófono");

  async function refresh() {
    try {
      devices = await inputDevices();
    } catch (error) {
      studio.fail(error);
    }
  }
</script>

<Popover
  label="Micrófono y opciones de grabación"
  triggerClass="flex max-w-full items-center gap-2 rounded-control px-2 py-1 text-muted transition-colors hover:bg-hover hover:text-cream"
  onopen={refresh}
>
  {#snippet trigger()}
    <Mic size={16} class="shrink-0" />
    <span class="truncate">{name}</span>
  {/snippet}

  <div class="flex w-80 flex-col gap-4 p-3">
    <label class="flex flex-col gap-1.5">
      <span class="font-semibold">Micrófono</span>
      <select
        class="h-9 rounded-control border border-line bg-panel px-2"
        value={settings.inputDevice ?? ""}
        disabled={studio.isRecording}
        onchange={(event) =>
          studio.changeSettings({ inputDevice: event.currentTarget.value || null })}
      >
        <option value="">El predeterminado del sistema</option>
        {#each devices as device (device.id)}
          <option value={device.id}>{device.name}</option>
        {/each}
        {#if settings.inputDevice && !chosen}
          <option value={settings.inputDevice}>El elegido antes (no está conectado)</option>
        {/if}
      </select>
    </label>

    <label class="flex items-start gap-2.5">
      <input
        type="checkbox"
        class="mt-0.5 size-4 shrink-0 accent-violet"
        checked={settings.countIn}
        onchange={(event) => studio.changeSettings({ countIn: event.currentTarget.checked })}
      />
      <span>
        Contar antes de grabar
        <span class="block text-label text-faint">Un compás de clics, al tempo del proyecto.</span>
      </span>
    </label>

    <label class="flex items-start gap-2.5">
      <input
        type="checkbox"
        class="mt-0.5 size-4 shrink-0 accent-violet"
        checked={settings.monitoring}
        disabled={studio.isRecording}
        onchange={(event) => studio.changeSettings({ monitoring: event.currentTarget.checked })}
      />
      <span>
        Escucharme mientras grabo
        <span class="block text-label text-faint">
          Úsalo solo con audífonos: con parlantes se produce un pitido.
        </span>
      </span>
    </label>

    <label class="flex flex-col gap-1.5">
      <span class="font-semibold">Corrección de latencia</span>
      <span class="flex items-center gap-2">
        <input
          type="number"
          min="-500"
          max="500"
          step="1"
          class="digits h-9 w-24 rounded-control border border-line bg-panel px-2"
          value={settings.latencyMs}
          onchange={(event) =>
            studio.changeSettings({ latencyMs: Math.round(event.currentTarget.valueAsNumber) || 0 })}
        />
        ms
      </span>
      <span class="text-label text-faint">
        Si lo que grabas suena tarde, sube el número. Se aplica a las próximas grabaciones.
      </span>
    </label>

    <p class="border-t border-line pt-3 text-label text-muted">
      Graba con audífonos para que el micrófono no recoja las otras pistas.
    </p>
  </div>
</Popover>
