<!-- The notes that Colibrí hears in a recording, to compare them with it before
     they become a piano track. -->
<script lang="ts">
  import { onMount } from "svelte";
  import Piano from "@lucide/svelte/icons/piano";
  import Play from "@lucide/svelte/icons/play";
  import Square from "@lucide/svelte/icons/square";
  import X from "@lucide/svelte/icons/x";
  import Dialog from "$lib/components/shell/Dialog.svelte";
  import SourceWave from "$lib/components/timeline/SourceWave.svelte";
  import Choices from "$lib/components/ui/Choices.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import Slider from "$lib/components/ui/Slider.svelte";
  import Switch from "$lib/components/ui/Switch.svelte";
  import TextButton from "$lib/components/ui/TextButton.svelte";
  import * as api from "$lib/api";
  import { t } from "$lib/i18n/index.svelte";
  import { samplesPerTick, TICKS_PER_STEP } from "$lib/music";
  import { studio } from "$lib/studio.svelte";
  import type { Clip, Note, Project } from "$lib/types";

  let { project, clip }: { project: Project; clip: Clip } = $props();

  const PIXELS_PER_SECOND = 90;
  const NOTES_HEIGHT = 208;
  /** Fewer than these would make each note look huge. */
  const FEWEST_ROWS = 24;
  const MARGIN = 24;

  type Heard = "recording" | "notes";

  let amount = $state(50);
  let snap = $state(false);
  /** `null` until the recording has been heard. */
  let notes = $state.raw<Note[] | null>(null);
  let failed = $state(false);
  let heard = $state<Heard>("notes");
  /** Only the newest answer counts. */
  let asked = 0;

  let close = $state<() => void>();
  let view: HTMLDivElement;
  let width = $state(0);
  let scrolled = $state(0);

  const texts = $derived(t.transcribing);
  const pixelsPerSample = $derived(PIXELS_PER_SECOND / project.sampleRate);
  const perTick = $derived(samplesPerTick(project.tempo, project.sampleRate));
  const total = $derived(clip.length * pixelsPerSample);
  /** Where it is being heard, from the left edge of the clip. */
  const playing = $derived(
    studio.sourcePosition === null
      ? null
      : (studio.sourcePosition - clip.sourceStart) * pixelsPerSample,
  );

  const rows = $derived.by(() => {
    const pitches = (notes ?? []).map(({ pitch }) => pitch);
    const [low, high] = pitches.length ? [Math.min(...pitches), Math.max(...pitches)] : [48, 72];
    const count = Math.max(FEWEST_ROWS, high - low + 3);
    return { count, top: Math.ceil((low + high + count) / 2) };
  });
  const rowHeight = $derived(NOTES_HEIGHT / rows.count);

  const shown = $derived.by(() => {
    const placed = (notes ?? []).map((note) => ({
      note,
      x: (note.start * perTick - clip.timelineStart) * pixelsPerSample,
      width: Math.max(3, note.length * perTick * pixelsPerSample - 1),
    }));
    return placed.filter(({ x, width: long }) => x + long > scrolled && x < scrolled + width);
  });

  const message = $derived.by(() => {
    if (failed) return texts.failed;
    if (!notes) return texts.listening;
    return notes.length ? texts.found(notes.length) : texts.nothing;
  });

  onMount(() => {
    void find();
    return () => void studio.stopSource();
  });

  async function find() {
    const question = ++asked;
    try {
      const found = await api.heardNotes(clip.id, amount / 100, snap ? TICKS_PER_STEP : null);
      if (question !== asked) return;
      notes = found;
      failed = false;
    } catch (error) {
      if (question !== asked) return;
      failed = true;
      studio.fail(error);
      return;
    }
    if (studio.sourcePosition === null || heard !== "notes") return;
    if (notes.length) await play(studio.sourcePosition);
    else await studio.stopSource();
  }

  /** From a sample of the source. */
  function play(place: number) {
    const from = Math.max(0, Math.round(place - clip.sourceStart + clip.timelineStart));
    return studio.playHeard(clip.id, heard === "notes" ? notes : null, from);
  }

  function compare(what: Heard) {
    heard = what;
    if (studio.sourcePosition !== null) void play(studio.sourcePosition);
  }

  function playFrom(event: PointerEvent) {
    if (event.button !== 0 || !canListen) return;
    const x = event.clientX - view.getBoundingClientRect().left + view.scrollLeft;
    void play(clip.sourceStart + x / pixelsPerSample);
  }

  const canListen = $derived(notes !== null && (heard === "recording" || notes.length > 0));

  // The view follows what is heard.
  $effect(() => {
    if (playing === null) return;
    if (playing < view.scrollLeft || playing > view.scrollLeft + width) {
      view.scrollLeft = playing - MARGIN;
    }
  });

  async function accept() {
    if (notes?.length && (await studio.addPianoNotes(notes))) close?.();
  }
</script>

<Dialog label={texts.title} class="w-240" bind:close onclose={() => (studio.transcribing = null)}>
  <header class="flex items-center justify-between py-3 pr-3 pl-6">
    <h2 class="font-display text-base font-semibold">{texts.title}</h2>
    <IconButton label={texts.close} onclick={() => close?.()}><X size={18} /></IconButton>
  </header>

  <div class="flex flex-col gap-4 px-6 pb-6">
    <p class="text-muted" role="status">{message}</p>

    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      bind:this={view}
      bind:clientWidth={width}
      class="cursor-pointer overflow-x-auto overflow-y-hidden rounded-control bg-canvas"
      title={texts.viewHint}
      onscroll={() => (scrolled = view.scrollLeft)}
      onpointerdown={playFrom}
    >
      <div class="relative" style:width={`${total}px`}>
        <div class="relative" style:height={`${NOTES_HEIGHT}px`}>
          {#each shown as { note, x, width: long } (`${note.start} ${note.pitch}`)}
            <span
              class="absolute rounded-xs bg-violet-bright"
              style:left={`${x}px`}
              style:width={`${long}px`}
              style:top={`${(rows.top - note.pitch) * rowHeight}px`}
              style:height={`${Math.max(2, rowHeight - 1)}px`}
              style:opacity={0.45 + (0.55 * note.velocity) / 127}
            ></span>
          {/each}
        </div>
        <div class="relative h-14 border-t border-line text-muted">
          <SourceWave
            source={clip.source}
            {clip}
            {pixelsPerSample}
            from={Math.max(0, scrolled)}
            to={Math.min(total, scrolled + width)}
          />
        </div>
        {#if playing !== null}
          <span
            class="pointer-events-none absolute inset-y-0 w-px bg-ink"
            style:left={`${playing}px`}
          ></span>
        {/if}
      </div>
    </div>

    <div class="flex flex-wrap items-center gap-x-8 gap-y-3">
      <div class="w-72">
        <Slider
          name={texts.amount}
          label={texts.amount}
          min={0}
          max={100}
          step={5}
          value={amount}
          resetTo={50}
          format={(value) => `${value} %`}
          onslide={async (value) => {
            amount = value;
            await find();
          }}
        />
      </div>
      <div class="flex items-center gap-2">
        <Switch
          label={texts.snapHint}
          on={snap}
          onclick={() => {
            snap = !snap;
            void find();
          }}
        />
        <span>{texts.snap}</span>
      </div>
    </div>
    <p class="text-label text-faint">{texts.limits}</p>

    <div class="flex flex-wrap items-center gap-2">
      <TextButton
        disabled={studio.sourcePosition === null && !canListen}
        onclick={() =>
          studio.sourcePosition === null
            ? play(clip.sourceStart + scrolled / pixelsPerSample)
            : studio.stopSource()}
      >
        {#if studio.sourcePosition === null}<Play size={16} /> {texts.listen}
        {:else}<Square size={16} /> {texts.stop}{/if}
      </TextButton>
      <Choices
        label={texts.compare}
        options={texts.sounds}
        chosen={heard}
        hint={(name) => name}
        onchoose={compare}
      />
      <span class="ml-auto"></span>
      <TextButton onclick={() => close?.()}>{texts.cancel}</TextButton>
      <TextButton primary disabled={!notes?.length} onclick={accept}>
        <Piano size={16} /> {texts.accept}
      </TextButton>
    </div>
  </div>
</Dialog>
