<!-- What a panel shows, the same next to the tracks and in its own window. -->
<script lang="ts">
  import DrumMachine from "$lib/components/drums/DrumMachine.svelte";
  import MelodicPanel from "$lib/components/melodic/MelodicPanel.svelte";
  import Mixer from "$lib/components/mixer/Mixer.svelte";
  import PanelControls from "$lib/components/shell/PanelControls.svelte";
  import type { PanelName } from "$lib/panels";
  import { studio } from "$lib/studio.svelte";

  let { panel }: { panel: PanelName } = $props();
</script>

<div class="@container flex min-h-0 flex-1 flex-col gap-2.5 overflow-y-auto px-4 pt-2 pb-3">
  <!-- A wide panel has room for the controls in its first row. -->
  <div class="flex shrink-0 items-center justify-between gap-2 @wide:hidden">
    <p class="truncate text-label text-faint">{studio.panelTitle(panel)}</p>
    <PanelControls {panel} />
  </div>
  {#if studio.project && panel === "mixer"}
    <Mixer project={studio.project} />
  {:else if studio.project && studio.editor}
    {const { track, pattern, instrument } = $derived(studio.editor)}
    <div class="contents" style:--track={`var(--color-track-${track.color})`}>
      {#if instrument.type === "drums"}
        <DrumMachine {track} {pattern} kit={instrument} project={studio.project} />
      {:else}
        <MelodicPanel {track} {pattern} {instrument} project={studio.project} />
      {/if}
    </div>
  {/if}
</div>
