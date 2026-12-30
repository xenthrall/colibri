<!-- What Colibrí heard in a recording, to correct it over its wave: the tempo,
     where a bar begins and the key. The song takes them when it is accepted. -->
<script lang="ts">
  import { onMount } from "svelte";
  import AudioWaveform from "@lucide/svelte/icons/audio-waveform";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import Play from "@lucide/svelte/icons/play";
  import Square from "@lucide/svelte/icons/square";
  import X from "@lucide/svelte/icons/x";
  import ZoomIn from "@lucide/svelte/icons/zoom-in";
  import ZoomOut from "@lucide/svelte/icons/zoom-out";
  import KeyPicker from "$lib/components/pattern/KeyPicker.svelte";
  import Dialog from "$lib/components/shell/Dialog.svelte";
  import SourceWave from "$lib/components/timeline/SourceWave.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import TextButton from "$lib/components/ui/TextButton.svelte";
  import * as api from "$lib/api";
  import { t } from "$lib/i18n/index.svelte";
  import { formatBpm, samplesPerTick, ticksPerBar } from "$lib/music";
  import { studio } from "$lib/studio.svelte";
  import { formatClock } from "$lib/time";
  import type { Clip, Key, Project } from "$lib/types";

  let { project, clip }: { project: Project; clip: Clip } = $props();

  /** The same as in Rust. */
  const [SLOWEST, FASTEST] = [3_000, 30_000];
  /** Bars on screen when it opens. */
  const BARS_SHOWN = 6;
  const NO_FADE = { length: 0, skipped: 0 };
  /** What the arrow keys move the first bar, in seconds. */
  const NUDGE = 0.005;

  // It opens again for each clip, so only the first values matter.
  // svelte-ignore state_referenced_locally
  let centiBpm = $state(project.tempo.centiBpm);
  // svelte-ignore state_referenced_locally
  let firstBar = $state(clip.sourceStart);
  // svelte-ignore state_referenced_locally
  let key = $state.raw<Key | null>(project.key);
  let heard = $state<"listening" | "found" | "nothing">("listening");

  let close = $state<() => void>();
  let view: HTMLDivElement;
  let width = $state(0);
  let scrolled = $state(0);
  let pixelsPerSample = $state(0);
  let dragging = $state(false);

  const texts = $derived(t.fitting);
  const { sampleRate } = $derived(project);
  const length = $derived(studio.sourceLength(clip.source));
  const barLength = $derived(
    ticksPerBar(project.tempo) * samplesPerTick({ ...project.tempo, centiBpm }, sampleRate),
  );
  const beatLength = $derived(barLength / project.tempo.beats);
  const smallest = $derived(length ? width / length : 0);
  const playing = $derived(studio.sourcePosition);
  const sourceClip = $derived({ sourceStart: 0, length, fadeIn: NO_FADE, fadeOut: NO_FADE });

  /** The beats on screen. Bar 1 is where the first one begins. */
  const lines = $derived.by(() => {
    if (!pixelsPerSample) return [];
    const beats = project.tempo.beats;
    const from = Math.max(0, scrolled / pixelsPerSample);
    const to = Math.min(length, (scrolled + width) / pixelsPerSample);
    const step = beatLength * pixelsPerSample < 9 ? beats : 1;
    // Far away, the numbers would be written one over another.
    const every = Math.max(1, Math.ceil(34 / (barLength * pixelsPerSample)));
    const found = [];
    const first = Math.ceil((from - firstBar) / beatLength / step) * step;
    for (let beat = first; firstBar + beat * beatLength <= to; beat += step) {
      const bar = beat / beats;
      const starts = Number.isInteger(bar);
      const label = starts && bar >= 0 && bar % every === 0 ? String(bar + 1) : "";
      found.push({ beat, x: (firstBar + beat * beatLength) * pixelsPerSample, starts, label });
    }
    return found;
  });

  onMount(() => {
    void listen();
    return () => void studio.stopSource();
  });

  async function listen() {
    try {
      const found = await api.hear(clip.source);
      if (found) ({ centiBpm, key } = found);
      if (found) firstBar = found.start;
      heard = found ? "found" : "nothing";
    } catch (error) {
      studio.fail(error);
      heard = "nothing";
    }
    pixelsPerSample = Math.max(smallest, width / (barLength * BARS_SHOWN));
    requestAnimationFrame(() => (view.scrollLeft = firstBar * pixelsPerSample - 24));
  }

  // The view follows what is heard.
  $effect(() => {
    if (playing === null || dragging) return;
    const x = playing * pixelsPerSample;
    if (x < view.scrollLeft || x > view.scrollLeft + width) view.scrollLeft = x - 24;
  });

  const play = (from: number) =>
    studio.playWithClicks(clip.id, centiBpm, Math.round(firstBar), Math.round(from));

  /** What is heard follows the changes. */
  function refresh() {
    if (playing !== null) void play(playing);
  }

  function setTempo(value: number) {
    centiBpm = Math.min(FASTEST, Math.max(SLOWEST, Math.round(value)));
    refresh();
  }

  function changeTempo(event: Event & { currentTarget: HTMLInputElement }) {
    const input = event.currentTarget;
    if (Number.isFinite(input.valueAsNumber)) setTempo(input.valueAsNumber * 100);
    input.value = formatBpm(centiBpm);
  }

  function moveFirstBar(samples: number) {
    let moved = firstBar + samples;
    if (moved < 0) moved += barLength;
    firstBar = Math.min(length, moved);
    refresh();
  }

  function zoom(factor: number) {
    const center = (view.scrollLeft + width / 2) / pixelsPerSample;
    pixelsPerSample = Math.min(0.02, Math.max(smallest, pixelsPerSample * factor));
    requestAnimationFrame(() => (view.scrollLeft = center * pixelsPerSample - width / 2));
  }

  const sampleAt = (event: PointerEvent) =>
    (event.clientX - view.getBoundingClientRect().left + view.scrollLeft) / pixelsPerSample;

  function onhandledown(event: PointerEvent & { currentTarget: HTMLElement }) {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    dragging = true;
  }

  function onhandlekey(event: KeyboardEvent) {
    const steps = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (!steps) return;
    event.preventDefault();
    moveFirstBar(steps * NUDGE * sampleRate);
  }

  async function accept() {
    const first = Math.round(firstBar);
    if (await studio.edit({ type: "fitTempo", clip: clip.id, centiBpm, firstBar: first, key })) {
      close?.();
    }
  }
</script>

<Dialog label={texts.title} class="w-240" bind:close onclose={() => (studio.fitting = null)}>
  <header class="flex items-center justify-between py-3 pr-3 pl-6">
    <h2 class="font-display text-base font-semibold">{texts.title}</h2>
    <IconButton label={texts.close} onclick={() => close?.()}><X size={18} /></IconButton>
  </header>

  <div class="flex flex-col gap-4 px-6 pb-6">
    <p class="text-muted" role="status">{texts.states[heard]}</p>

    <div
      bind:this={view}
      bind:clientWidth={width}
      class="overflow-x-auto overflow-y-hidden rounded-control bg-canvas"
      onscroll={() => (scrolled = view.scrollLeft)}
    >
      <div class="relative h-44" style:width={`${length * pixelsPerSample}px`}>
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div
          class="absolute inset-x-0 top-6 bottom-0 cursor-pointer text-muted"
          title={texts.waveHint}
          onpointerdown={(event) => event.button === 0 && play(sampleAt(event))}
        >
          {#if pixelsPerSample}
            <SourceWave
              source={clip.source}
              clip={sourceClip}
              {pixelsPerSample}
              from={Math.max(0, scrolled)}
              to={Math.min(length * pixelsPerSample, scrolled + width)}
            />
          {/if}
        </div>
        {#each lines as { beat, x, starts, label } (beat)}
          <span
            class={[
              "digits pointer-events-none absolute bottom-0 border-l pt-1 pl-1.5 text-[0.6875rem] text-muted",
              starts ? "top-0 border-control" : "top-6 border-line",
            ]}
            style:left={`${x}px`}>{label}</span
          >
        {/each}
        {#if heard !== "listening"}
          <button
            type="button"
            role="slider"
            class="absolute inset-y-0 w-4 -translate-x-1/2 cursor-ew-resize touch-none"
            style:left={`${firstBar * pixelsPerSample}px`}
            title={texts.firstBarHint}
            aria-label={texts.firstBar}
            aria-valuemin={0}
            aria-valuemax={length}
            aria-valuenow={Math.round(firstBar)}
            aria-valuetext={formatClock(firstBar, sampleRate)}
            onpointerdown={onhandledown}
            onpointermove={(event) =>
              dragging && (firstBar = Math.min(length, Math.max(0, sampleAt(event))))}
            onlostpointercapture={() => {
              dragging = false;
              refresh();
            }}
            onkeydown={onhandlekey}
          >
            <span class="absolute inset-y-0 left-1/2 w-0.5 -translate-x-1/2 bg-violet-bright"></span>
            <span
              class="digits absolute top-0 left-1/2 rounded-r-control bg-violet px-1.5 py-1 text-[0.6875rem] leading-none text-on-violet"
              >1</span
            >
          </button>
        {/if}
        {#if playing !== null}
          <span
            class="pointer-events-none absolute inset-y-0 w-px bg-ink"
            style:left={`${playing * pixelsPerSample}px`}
          ></span>
        {/if}
      </div>
    </div>

    <div class="flex flex-wrap items-end gap-x-8 gap-y-3">
      <div>
        <h3 class="mb-1.5 text-label text-faint">{texts.tempo}</h3>
        <div class="flex items-center gap-1.5">
          <TextButton
            title={texts.halfHint}
            disabled={centiBpm / 2 < SLOWEST}
            onclick={() => setTempo(centiBpm / 2)}>½</TextButton
          >
          <input
            type="number"
            min={SLOWEST / 100}
            max={FASTEST / 100}
            step="0.01"
            class="digits h-8 w-24 rounded-control bg-raised px-2 text-center"
            aria-label={texts.tempo}
            value={formatBpm(centiBpm)}
            onchange={changeTempo}
          />
          <TextButton
            title={texts.doubleHint}
            disabled={centiBpm * 2 > FASTEST}
            onclick={() => setTempo(centiBpm * 2)}>×2</TextButton
          >
        </div>
      </div>
      <div>
        <h3 class="mb-1.5 text-label text-faint">{texts.firstBar}</h3>
        <div class="flex h-8 items-center gap-1">
          <IconButton label={texts.beatBefore} onclick={() => moveFirstBar(-beatLength)}>
            <ChevronLeft size={17} />
          </IconButton>
          <span class="digits text-label">{formatClock(firstBar, sampleRate)}</span>
          <IconButton label={texts.beatAfter} onclick={() => moveFirstBar(beatLength)}>
            <ChevronRight size={17} />
          </IconButton>
        </div>
      </div>
      <div>
        <h3 class="mb-1.5 text-label text-faint">{texts.key}</h3>
        <div class="flex h-8 items-center gap-1.5">
          <KeyPicker songKey={key} onchoose={(chosen) => (key = chosen)} />
        </div>
      </div>
      <div class="ml-auto flex h-8 items-center">
        <IconButton label={texts.zoomOut} onclick={() => zoom(1 / 1.5)}>
          <ZoomOut size={17} />
        </IconButton>
        <IconButton label={texts.zoomIn} onclick={() => zoom(1.5)}><ZoomIn size={17} /></IconButton>
      </div>
    </div>

    <p class="text-label text-faint">{texts.whatChanges}</p>

    <div class="flex gap-2">
      <TextButton
        title={texts.listenHint}
        disabled={heard === "listening"}
        onclick={() => (playing === null ? play(firstBar) : studio.stopSource())}
      >
        {#if playing === null}<Play size={16} /> {texts.listen}
        {:else}<Square size={16} /> {texts.stop}{/if}
      </TextButton>
      <span class="ml-auto"></span>
      <TextButton onclick={() => close?.()}>{texts.cancel}</TextButton>
      <TextButton primary disabled={heard === "listening"} onclick={accept}>
        <AudioWaveform size={16} /> {texts.accept}
      </TextButton>
    </div>
  </div>
</Dialog>
