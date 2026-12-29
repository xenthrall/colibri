<!-- Every track side by side, the effects that they share, and the settings of
     the chosen one. -->
<script lang="ts">
  import EchoSettings from "$lib/components/mixer/EchoSettings.svelte";
  import MasterInfo from "$lib/components/mixer/MasterInfo.svelte";
  import ReverbSettings from "$lib/components/mixer/ReverbSettings.svelte";
  import Strip from "$lib/components/mixer/Strip.svelte";
  import TrackEffects from "$lib/components/mixer/TrackEffects.svelte";
  import TrackStrip from "$lib/components/mixer/TrackStrip.svelte";
  import PanelControls from "$lib/components/shell/PanelControls.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { Project } from "$lib/types";

  let { project }: { project: Project } = $props();

  const mixer = $derived(project.mixer);
  const track = $derived(project.tracks.find(({ id }) => id === studio.channel));
</script>

<!-- Without room, the settings go below and the columns slide together. -->
<div class="flex flex-col gap-3 @wide:min-h-72 @wide:flex-1 @wide:flex-row">
  <div
    class="flex h-80 shrink-0 gap-3 overflow-x-auto @wide:h-auto @wide:min-w-0 @wide:flex-1 @wide:shrink @wide:overflow-x-visible"
  >
    <div
      class="flex shrink-0 gap-1.5 @wide:min-w-0 @wide:flex-1 @wide:shrink @wide:overflow-x-auto"
      role="group"
      aria-label={t.mixer.tracks}
    >
      {#each project.tracks as track (track.id)}<TrackStrip {track} />{/each}
    </div>

    <div class="flex shrink-0 gap-1.5" role="group" aria-label={t.mixer.shared}>
      <Strip
        channel="echo"
        name={t.mixer.stages.echo}
        volumeDb={mixer.echo.volumeDb}
        level={studio.levels.echo}
        onvolume={(volumeDb) =>
          studio.editContinuously({ type: "setEcho", echo: { ...mixer.echo, volumeDb } })}
      />
      <Strip
        channel="reverb"
        name={t.mixer.reverb}
        volumeDb={mixer.reverb.volumeDb}
        level={studio.levels.reverb}
        onvolume={(volumeDb) =>
          studio.editContinuously({ type: "setReverb", reverb: { ...mixer.reverb, volumeDb } })}
      />
      <Strip
        channel="master"
        name={t.mixer.master}
        volumeDb={mixer.volumeDb}
        level={studio.levels.master}
        onvolume={(db) => studio.editContinuously({ type: "setMasterVolume", db })}
      />
    </div>

  </div>

  <div class="relative flex shrink-0 flex-col gap-2.5 @wide:w-96">
    <div class="absolute -top-1 right-0 hidden @wide:block"><PanelControls panel="mixer" /></div>
    {#if track}
      {#key track.id}<TrackEffects {track} songKey={project.key} />{/key}
    {:else if studio.channel === "echo"}
      <EchoSettings echo={mixer.echo} />
    {:else if studio.channel === "reverb"}
      <ReverbSettings reverb={mixer.reverb} />
    {:else}
      <MasterInfo />
    {/if}
  </div>
</div>
