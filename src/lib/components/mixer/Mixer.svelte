<!-- Every track side by side, the effects that they share, and the settings of
     the chosen one. -->
<script lang="ts">
  import X from "@lucide/svelte/icons/x";
  import EchoSettings from "$lib/components/mixer/EchoSettings.svelte";
  import MasterInfo from "$lib/components/mixer/MasterInfo.svelte";
  import ReverbSettings from "$lib/components/mixer/ReverbSettings.svelte";
  import Strip from "$lib/components/mixer/Strip.svelte";
  import TrackEffects from "$lib/components/mixer/TrackEffects.svelte";
  import TrackStrip from "$lib/components/mixer/TrackStrip.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { Project } from "$lib/types";

  let { project }: { project: Project } = $props();

  const mixer = $derived(project.mixer);
  const track = $derived(project.tracks.find(({ id }) => id === studio.channel));
</script>

<div class="flex min-h-72 flex-1 gap-3">
  <div class="flex min-w-0 flex-1 gap-1.5 overflow-x-auto" role="group" aria-label={t.mixer.tracks}>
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

  <div class="relative flex w-96 shrink-0 flex-col gap-2.5">
    <div class="absolute -top-1 right-0">
      <IconButton label={t.mixer.close} onclick={studio.toggleMixer}
        ><X size={18} /></IconButton
      >
    </div>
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
