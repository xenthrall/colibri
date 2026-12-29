<script lang="ts">
  import Reduction from "$lib/components/mixer/Reduction.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
</script>

<h3 class="font-semibold">{t.mixer.master}</h3>
<p class="@wide:pr-6 text-label text-muted">
  {t.mixer.masterText}
</p>
<Reduction
  label={t.mixer.limiter}
  hint={t.mixer.limiterHint}
  value={studio.levels.master.reduction}
/>
