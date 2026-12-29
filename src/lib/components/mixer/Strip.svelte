<!-- A column of the mixer. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import Fader from "$lib/components/mixer/Fader.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio, type Channel } from "$lib/studio.svelte";
  import type { Level } from "$lib/types";

  interface Props {
    channel: Channel;
    name: string;
    /** Only the tracks have one. */
    color?: string;
    volumeDb: number;
    level: Level | undefined;
    onvolume: (db: number) => Promise<void>;
    /** What goes between the name and the volume. */
    children?: Snippet;
  }

  let { channel, name, color, volumeDb, level, onvolume, children }: Props = $props();

  const selected = $derived(studio.channel === channel);
</script>

<section
  class={[
    "flex w-20 shrink-0 flex-col gap-1.5 rounded-control border px-1.5 pt-1.5 pb-1",
    selected ? "border-magenta bg-raised" : "border-line bg-canvas",
  ]}
  aria-label={name}
>
  <button
    type="button"
    class="flex flex-col gap-1 rounded-[4px] text-label font-semibold"
    title={t.mixer.seeSettings(name)}
    aria-pressed={selected}
    onclick={() => studio.openMixer(channel)}
  >
    <span class="h-1 w-full rounded-full" style:background={color ?? "var(--color-control)"}></span>
    <span class="w-full truncate">{name}</span>
  </button>
  {@render children?.()}
  <Fader label={t.common.volumeOf(name)} value={volumeDb} {level} onslide={onvolume} />
</section>
