<script lang="ts">
  import Knobs from "$lib/components/ui/Knobs.svelte";
  import NamedSlider from "$lib/components/ui/NamedSlider.svelte";
  import { studio } from "$lib/studio.svelte";
  import { formatPercent, formatTime } from "$lib/units";
  import type { Piano, Track } from "$lib/types";

  let { track, piano }: { track: Track; piano: Piano } = $props();

  const change = (changes: Partial<Piano>) =>
    studio.editContinuously({
      type: "setPiano",
      track: track.id,
      piano: { ...piano, ...changes },
    });
</script>

<div class="max-w-xl">
  <Knobs title="Piano" hint="Cómo responde el piano">
    <NamedSlider
      name="Brillo"
      hint="De un sonido apagado a uno claro"
      value={piano.brightness}
      min={0}
      max={1}
      resetTo={0.5}
      format={formatPercent}
      onslide={(brightness) => change({ brightness })}
    />
    <NamedSlider
      name="Dinámica"
      hint="Cuánta diferencia de volumen hay entre tocar suave y tocar fuerte"
      value={piano.dynamics}
      min={0}
      max={1}
      resetTo={0.5}
      format={formatPercent}
      onslide={(dynamics) => change({ dynamics })}
    />
    <NamedSlider
      name="Apagado"
      hint="Lo que tarda en callar la nota al soltar la tecla"
      value={piano.release}
      min={0.05}
      max={3}
      resetTo={0.25}
      proportions
      format={formatTime}
      onslide={(release) => change({ release })}
    />
  </Knobs>
</div>
<p class="text-label text-faint">
  Grabaciones de un piano de cola: Salamander Grand Piano, de Alexander Holm (CC BY 3.0),
  adaptadas para Colibrí.
</p>
