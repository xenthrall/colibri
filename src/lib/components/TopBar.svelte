<script lang="ts">
  import Mic from "@lucide/svelte/icons/mic";
  import MicOff from "@lucide/svelte/icons/mic-off";
  import mark from "$lib/assets/colibri-mark.svg";
  import { studio } from "$lib/studio.svelte";
  import InputMeter from "./InputMeter.svelte";
  import Transport from "./Transport.svelte";
</script>

<header
  class="grid h-(--topbar-height) shrink-0 grid-cols-[1fr_auto_1fr] items-center gap-6 bg-panel px-5"
>
  <div class="flex min-w-0 items-center gap-3">
    <img src={mark} alt="" class="size-12 shrink-0" />
    <div class="min-w-0">
      <h1 class="truncate font-display text-lg font-semibold">{studio.project?.name ?? "Colibrí"}</h1>
      <p class="truncate text-label text-faint">
        {studio.project ? "Datos de ejemplo, sin guardar" : "Ningún proyecto abierto"}
      </p>
    </div>
  </div>

  <Transport />

  <div class="flex min-w-0 flex-col items-end gap-2">
    {#if studio.microphone}
      <button
        type="button"
        class="flex max-w-full items-center gap-2 rounded-control px-2 py-1 text-muted transition-colors hover:bg-hover hover:text-cream"
        title="Elegir micrófono"
        onclick={() => studio.announce("Elegir micrófono", 2)}
      >
        <Mic size={16} class="shrink-0" />
        <span class="truncate">{studio.microphone}</span>
      </button>
      <InputMeter level={studio.isRecording ? 0.99 : 0} clipped={studio.isRecording} />
    {:else}
      <p class="flex items-center gap-2 px-2 font-medium text-track-gold">
        <MicOff size={16} class="shrink-0" /> No hay micrófono
      </p>
      <p class="px-2 text-right text-label text-faint">
        Conecta uno para grabar. Puedes seguir editando.
      </p>
    {/if}
  </div>
</header>
