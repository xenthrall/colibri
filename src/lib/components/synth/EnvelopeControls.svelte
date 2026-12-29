<script lang="ts">
  import NamedSlider from "$lib/components/ui/NamedSlider.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { formatPercent, formatTime } from "$lib/units";
  import type { Envelope } from "$lib/types";

  interface Props {
    /** What it moves, to complete the help: "el volumen". */
    subject: string;
    envelope: Envelope;
    onchange: (envelope: Envelope) => Promise<void>;
  }

  let { subject, envelope, onchange }: Props = $props();
</script>

<NamedSlider
  name={t.synth.attack}
  hint={t.synth.attackHint(subject)}
  value={envelope.attack}
  min={0.002}
  max={4}
  resetTo={0.005}
  proportions
  format={formatTime}
  onslide={(attack) => onchange({ ...envelope, attack })}
/>
<NamedSlider
  name={t.synth.decay}
  hint={t.synth.decayHint(subject)}
  value={envelope.decay}
  min={0.01}
  max={8}
  resetTo={0.5}
  proportions
  format={formatTime}
  onslide={(decay) => onchange({ ...envelope, decay })}
/>
<NamedSlider
  name={t.synth.sustain}
  hint={t.synth.sustainHint(subject)}
  value={envelope.sustain}
  min={0}
  max={1}
  resetTo={0.7}
  format={formatPercent}
  onslide={(sustain) => onchange({ ...envelope, sustain })}
/>
<NamedSlider
  name={t.synth.release}
  hint={t.synth.releaseHint(subject)}
  value={envelope.release}
  min={0.01}
  max={6}
  resetTo={0.15}
  proportions
  format={formatTime}
  onslide={(release) => onchange({ ...envelope, release })}
/>
