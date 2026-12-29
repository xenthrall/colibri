<script lang="ts">
  import SynthControl from "$lib/components/synth/SynthControl.svelte";
  import { formatPercent, formatTime } from "$lib/synth";
  import type { Envelope } from "$lib/types";

  interface Props {
    /** What it moves, to complete the help: "el volumen". */
    subject: string;
    envelope: Envelope;
    onchange: (envelope: Envelope) => Promise<void>;
  }

  let { subject, envelope, onchange }: Props = $props();
</script>

<SynthControl
  name="Ataque"
  hint="Lo que tarda {subject} en llegar a su punto más alto"
  value={envelope.attack}
  min={0.002}
  max={4}
  resetTo={0.005}
  proportions
  format={formatTime}
  onslide={(attack) => onchange({ ...envelope, attack })}
/>
<SynthControl
  name="Caída"
  hint="Lo que tarda {subject} en bajar hasta el nivel sostenido"
  value={envelope.decay}
  min={0.01}
  max={8}
  resetTo={0.5}
  proportions
  format={formatTime}
  onslide={(decay) => onchange({ ...envelope, decay })}
/>
<SynthControl
  name="Sostenido"
  hint="Nivel en que se queda {subject} mientras dura la nota"
  value={envelope.sustain}
  min={0}
  max={1}
  resetTo={0.7}
  format={formatPercent}
  onslide={(sustain) => onchange({ ...envelope, sustain })}
/>
<SynthControl
  name="Salida"
  hint="Lo que tarda {subject} en apagarse al soltar la nota"
  value={envelope.release}
  min={0.01}
  max={6}
  resetTo={0.15}
  proportions
  format={formatTime}
  onslide={(release) => onchange({ ...envelope, release })}
/>
