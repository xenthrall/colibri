<!-- The same as the audio section of the settings, at hand to record. -->
<script lang="ts">
  import Mic from "@lucide/svelte/icons/mic";
  import MicOff from "@lucide/svelte/icons/mic-off";
  import AudioSettings from "$lib/components/settings/AudioSettings.svelte";
  import Popover from "$lib/components/ui/Popover.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { Settings } from "$lib/types";

  let { settings }: { settings: Settings } = $props();

  /** Each time it is opened, the microphones are looked for again. */
  let opened = $state(0);
  const armed = $derived(studio.armedTrack !== null);
</script>

<Popover
  label={armed
    ? "Micrófono encendido. Opciones de grabación"
    : "Micrófono apagado: arma una pista para usarlo. Opciones de grabación"}
  onopen={() => opened++}
>
  {#snippet trigger()}
    {#if armed}<Mic size={17} class="text-violet-bright" />{:else}<MicOff size={17} />{/if}
  {/snippet}

  <div class="flex w-80 flex-col gap-4 p-3">
    {#if opened}
      {#key opened}<AudioSettings {settings} />{/key}
    {/if}
    <p class="border-t border-line pt-3 text-label text-muted">
      Graba con audífonos para que el micrófono no recoja las otras pistas.
    </p>
  </div>
</Popover>
