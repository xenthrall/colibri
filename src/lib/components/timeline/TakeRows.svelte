<!-- The takes of a track, one under another, below what is heard. -->
<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import TakeLane from "$lib/components/timeline/TakeLane.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { Clip, KeptTake, Track } from "$lib/types";

  interface Props {
    track: Track;
    takes: KeptTake[];
    clips: Clip[];
    pixelsPerSample: number;
    visibleFrom: number;
    visibleTo: number;
  }

  let { track, takes, clips, ...view }: Props = $props();

  const useWhole = ({ id, timelineStart, length }: KeptTake) =>
    studio.edit({
      type: "useTake",
      track: track.id,
      take: id,
      from: timelineStart,
      to: timelineStart + length,
    });
</script>

<div style:--track={`var(--color-track-${track.color})`} role="group" aria-label={t.takes.of(track.name)}>
  {#each takes as take (take.id)}
    <div class="flex h-9 border-b border-line">
      <div
        class="sticky left-0 z-10 flex w-(--track-header-width) shrink-0 items-center border-r border-line bg-panel pr-2 pl-8"
      >
        <span class="min-w-0 flex-1 truncate text-label text-muted">{t.takes.name(take.id)}</span>
        <IconButton
          label={t.takes.useWhole(take.id)}
          disabled={studio.isRecording}
          onclick={() => useWhole(take)}><Check size={15} /></IconButton
        >
        <IconButton
          label={t.takes.delete(take.id)}
          disabled={studio.isRecording}
          onclick={() => studio.edit({ type: "deleteTake", track: track.id, take: take.id })}
          ><Trash2 size={14} /></IconButton
        >
      </div>
      <div class="relative flex-1">
        <TakeLane {take} track={track.id} {clips} {...view} />
      </div>
    </div>
  {/each}
</div>
