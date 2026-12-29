<script lang="ts">
  import { appVersion } from "$lib/api";
  import mark from "$lib/assets/colibri-mark.svg";
  import Wordmark from "$lib/components/shell/Wordmark.svelte";
</script>

<div class="flex items-center gap-4">
  <img src={mark} alt="" class="size-16" />
  <div>
    <p class="text-[1.75rem]"><Wordmark /></p>
    {#await appVersion() then version}
      <p class="digits mt-1 text-label text-faint select-text">Versión {version}</p>
    {/await}
  </div>
</div>
<p>Estudio de producción musical de escritorio, libre y de código abierto.</p>
<p class="text-label text-muted">Licencia MIT. © 2026 Jhon Tequia.</p>
