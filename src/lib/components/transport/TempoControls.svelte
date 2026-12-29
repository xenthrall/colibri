<script lang="ts">
  import MetronomeIcon from "@lucide/svelte/icons/metronome";
  import Repeat from "@lucide/svelte/icons/repeat";
  import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import Popover from "$lib/components/ui/Popover.svelte";
  import Slider from "$lib/components/ui/Slider.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import { formatDb } from "$lib/units";
  import type { Project, Settings } from "$lib/types";

  let { project, settings }: { project: Project; settings: Settings } = $props();
</script>

<div class="flex items-center">
  <Popover label={t.transport.tempoMenu}>
    {#snippet trigger()}<SlidersHorizontal size={16} />{/snippet}
    <div class="w-56 p-2">
      <p class="mb-1.5 font-semibold">{t.transport.tempo}</p>
      <button
        type="button"
        class="h-9 w-full rounded-control bg-hover font-semibold active:bg-violet active:text-on-violet disabled:pointer-events-none disabled:opacity-45"
        title={t.transport.tapHint}
        disabled={studio.isRecording}
        onclick={(event) => studio.tapTempo(event.timeStamp)}>{t.transport.tap}</button
      >
      <p class="mt-4 mb-1 font-semibold">{t.transport.metronome}</p>
      <Slider
        label={t.transport.metronomeVolume}
        min={-40}
        max={6}
        step={1}
        value={settings.metronomeDb}
        format={formatDb}
        onslide={async (metronomeDb) => {
          await studio.changeSettings({ metronomeDb });
        }}
      />
      <p class="mt-1 text-label text-faint">{t.transport.metronomeNote}</p>
    </div>
  </Popover>
  <IconButton
    label={settings.metronome ? t.transport.metronomeOff : t.transport.metronomeOn}
    pressed={settings.metronome}
    onclick={() => studio.changeSettings({ metronome: !settings.metronome })}
  >
    <MetronomeIcon size={17} />
  </IconButton>
  <IconButton
    label={project.loop.enabled ? t.transport.loopOff : t.transport.loopOn}
    pressed={project.loop.enabled}
    disabled={studio.isRecording}
    onclick={studio.toggleLoop}
  >
    <Repeat size={17} />
  </IconButton>
</div>
