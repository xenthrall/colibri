<script lang="ts">
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import illustration from "$lib/assets/colibri-illustration.svg";
  import { studio } from "$lib/studio.svelte";
  import TextButton from "./TextButton.svelte";
  import Wordmark from "./Wordmark.svelte";
</script>

<section class="m-auto flex flex-col items-center p-4 text-center">
  <img src={illustration} alt="" class="h-[min(38vh,24rem)]" />
  <h2 class="mt-2 text-[3.5rem]"><Wordmark /></h2>
  <p class="mt-1 text-muted">Estudio de producción musical</p>
  <div class="mt-6 flex gap-3">
    <TextButton primary onclick={() => studio.announce("Crear proyecto", 5)}>
      Crear proyecto
    </TextButton>
    <TextButton onclick={() => studio.announce("Abrir proyecto", 5)}>
      <FolderOpen size={17} /> Abrir proyecto
    </TextButton>
  </div>
</section>
