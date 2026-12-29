<script lang="ts">
  import Reduction from "$lib/components/mixer/Reduction.svelte";
  import { studio } from "$lib/studio.svelte";
</script>

<h3 class="font-semibold">General</h3>
<p class="pr-6 text-label text-muted">
  El volumen de toda la canción, al escuchar y al exportar. Al final hay un limitador que nunca la
  deja saturar: si nada llega al máximo, no toca el sonido.
</p>
<Reduction
  label="Limitador"
  hint="Cuánto baja el limitador los picos. Si pasa de unos 4 dB, baja el volumen general"
  value={studio.levels.master.reduction}
/>
