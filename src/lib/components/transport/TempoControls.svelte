<script lang="ts">
  import MetronomeIcon from "@lucide/svelte/icons/metronome";
  import Repeat from "@lucide/svelte/icons/repeat";
  import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import Popover from "$lib/components/ui/Popover.svelte";
  import Slider from "$lib/components/ui/Slider.svelte";
  import { formatBpm } from "$lib/music";
  import { studio } from "$lib/studio.svelte";
  import { formatDb } from "$lib/units";
  import type { Project, Settings } from "$lib/types";

  let { project, settings }: { project: Project; settings: Settings } = $props();

  const COMMON = ["2/4", "3/4", "4/4", "5/4", "6/8", "7/8", "12/8"];
  const signature = $derived(`${project.tempo.beats}/${project.tempo.beatUnit}`);
  const signatures = $derived(COMMON.includes(signature) ? COMMON : [...COMMON, signature]);
  const bpm = $derived(formatBpm(project.tempo.centiBpm));

  async function changeBpm(event: Event & { currentTarget: HTMLInputElement }) {
    const input = event.currentTarget;
    const value = input.valueAsNumber;
    if (Number.isFinite(value)) {
      await studio.edit({ type: "setBpm", centiBpm: Math.max(0, Math.round(value * 100)) });
    }
    // Rust keeps it between 30 and 300, so the text may have to be corrected.
    input.value = bpm;
  }

  function changeSignature(value: string) {
    const [beats, beatUnit] = value.split("/").map(Number);
    void studio.edit({ type: "setSignature", beats, beatUnit });
  }
</script>

<div class="flex items-center gap-1">
  <label class="flex items-baseline gap-1.5" title="Tempo, de 30 a 300 pulsos por minuto">
    <input
      type="number"
      min="30"
      max="300"
      step="1"
      value={bpm}
      class="digits h-8 w-18 rounded-control bg-raised px-2 font-medium disabled:opacity-45"
      aria-label="Tempo en pulsos por minuto"
      disabled={studio.isRecording}
      onchange={changeBpm}
      onkeydown={(event) => event.key === "Enter" && event.currentTarget.blur()}
    />
    <span class="text-label text-faint max-[1240px]:hidden">BPM</span>
  </label>
  <select
    class="digits h-8 rounded-control bg-raised px-1.5 disabled:opacity-45"
    title="Compás"
    aria-label="Compás"
    value={signature}
    disabled={studio.isRecording}
    onchange={(event) => changeSignature(event.currentTarget.value)}
  >
    {#each signatures as option (option)}<option>{option}</option>{/each}
  </select>
  <Popover label="Marcar el tempo y volumen del metrónomo">
    {#snippet trigger()}<SlidersHorizontal size={16} />{/snippet}
    <div class="w-56 p-2">
      <p class="mb-1.5 font-semibold">Tempo</p>
      <button
        type="button"
        class="h-9 w-full rounded-control bg-hover font-semibold active:bg-violet active:text-on-violet disabled:pointer-events-none disabled:opacity-45"
        title="Marca el tempo: haz clic varias veces siguiendo el ritmo (T)"
        disabled={studio.isRecording}
        onclick={(event) => studio.tapTempo(event.timeStamp)}>Marcar siguiendo el ritmo</button
      >
      <p class="mt-4 mb-1 font-semibold">Metrónomo</p>
      <Slider
        label="Volumen del metrónomo"
        min={-40}
        max={6}
        step={1}
        value={settings.metronomeDb}
        format={formatDb}
        onslide={async (metronomeDb) => {
          await studio.changeSettings({ metronomeDb });
        }}
      />
      <p class="mt-1 text-label text-faint">Nunca se exporta con la mezcla.</p>
    </div>
  </Popover>
  <IconButton
    label={settings.metronome ? "Apagar el metrónomo (M)" : "Encender el metrónomo (M)"}
    pressed={settings.metronome}
    onclick={() => studio.changeSettings({ metronome: !settings.metronome })}
  >
    <MetronomeIcon size={17} />
  </IconButton>
  <IconButton
    label={project.loop.enabled ? "Quitar el bucle (L)" : "Repetir la región marcada (L)"}
    pressed={project.loop.enabled}
    disabled={studio.isRecording}
    onclick={studio.toggleLoop}
  >
    <Repeat size={17} />
  </IconButton>
</div>
