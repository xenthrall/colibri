<script lang="ts">
  import { appVersion } from "$lib/api";
  import mark from "$lib/assets/colibri-mark.svg";
  import Wordmark from "$lib/components/shell/Wordmark.svelte";
  import { t } from "$lib/i18n/index.svelte";
</script>

<div class="flex items-center gap-4">
  <img src={mark} alt="" class="size-16" />
  <div>
    <p class="text-[1.75rem]"><Wordmark /></p>
    {#await appVersion() then version}
      <p class="digits mt-1 text-label text-faint select-text">{t.settings.version(version)}</p>
    {/await}
  </div>
</div>
<p>{t.settings.description}</p>
<p class="text-label text-muted">{t.settings.license}</p>
<p class="text-label text-muted">{t.settings.credits}</p>
