<!-- The equalizer, drawn: from low sounds, at the left, to high ones. Each
     point is dragged. Rust calculates the line, so it is exactly what is
     heard. -->
<script lang="ts">
  import { equalizerCurve } from "$lib/api";
  import EffectSection from "$lib/components/mixer/EffectSection.svelte";
  import { audible, MAX_BAND_DB, MAX_LOW_CUT } from "$lib/mixer";
  import { studio } from "$lib/studio.svelte";
  import type { Equalizer } from "$lib/types";
  import { formatDb, formatFrequency } from "$lib/units";

  interface Props {
    equalizer: Equalizer;
    onslide: (equalizer: Equalizer) => Promise<void>;
  }

  let { equalizer, onslide }: Props = $props();

  type Point = "lowCut" | "low" | "mid" | "high";
  const POINTS: [Point, letter: string, name: string][] = [
    ["lowCut", "C", "Corte de graves"],
    ["low", "G", "Graves"],
    ["mid", "M", "Medios"],
    ["high", "A", "Agudos"],
  ];
  const FREQUENCIES: [number, string][] = [
    [50, "50"],
    [100, "100"],
    [200, "200"],
    [500, "500"],
    [1000, "1k"],
    [2000, "2k"],
    [5000, "5k"],
    [10000, "10k"],
  ];
  const DECIBELS = [12, 6, 0, -6, -12];
  /** Decibels from the center to the top. */
  const RANGE = 18;
  const COUNT = 160;

  let area = $state<HTMLElement>();
  let dragged = $state.raw<Equalizer | null>(null);
  let dragging: Point | null = null;
  let active = $state<Point>("mid");
  let curve = $state.raw<number[]>([]);
  const shown = $derived(dragged ?? equalizer);

  // An answer can arrive after a newer one.
  let asked = 0;
  $effect(() => {
    const current = ++asked;
    equalizerCurve(shown, COUNT).then(
      (line) => {
        if (current === asked) curve = line;
      },
      (error) => studio.fail(error),
    );
  });

  const height = (db: number) => 50 - (Math.max(-RANGE, Math.min(RANGE, db)) / RANGE) * 50;
  const line = $derived(
    curve.map((db, index) => `${(index / (COUNT - 1)) * 100},${height(db).toFixed(2)}`).join(" "),
  );

  const frequencyOf = (point: Point) =>
    point === "lowCut" ? shown.lowCut : shown[point].frequency;
  const gainOf = (point: Point) => (point === "lowCut" ? 0 : shown[point].gainDb);
  const text = (point: Point) =>
    point === "lowCut"
      ? shown.lowCut <= 20
        ? "apagado"
        : `desde ${formatFrequency(shown.lowCut)}`
      : `${formatFrequency(shown[point].frequency)}, ${formatDb(shown[point].gainDb)}`;

  async function slide(next: Equalizer) {
    dragged = next;
    await onslide(next);
    if (dragged === next && !dragging) dragged = null;
  }

  function put(point: Point, frequency: number, gainDb: number) {
    const inside = Math.max(20, Math.min(point === "lowCut" ? MAX_LOW_CUT : 20_000, frequency));
    const gain = Math.max(-MAX_BAND_DB, Math.min(MAX_BAND_DB, Math.round(gainDb * 10) / 10));
    const value = point === "lowCut" ? inside : { frequency: inside, gainDb: gain };
    return slide({ ...shown, [point]: value });
  }

  function onpointermove(event: PointerEvent) {
    if (!dragging || !area) return;
    const box = area.getBoundingClientRect();
    const across = (event.clientX - box.left) / box.width;
    const down = (event.clientY - box.top) / box.height;
    void put(dragging, audible.value(across), (0.5 - down) * 2 * RANGE);
  }

  function onkeydown(event: KeyboardEvent, point: Point) {
    const [across, up] = {
      ArrowLeft: [-0.01, 0],
      ArrowRight: [0.01, 0],
      ArrowUp: [0, 0.5],
      ArrowDown: [0, -0.5],
    }[event.key] ?? [0, 0];
    if (!across && !up) return;
    event.preventDefault();
    const place = audible.place(frequencyOf(point)) + across;
    void put(point, across ? audible.value(place) : frequencyOf(point), gainOf(point) + up);
  }
</script>

<EffectSection
  stage="equalizer"
  title="Ecualizador"
  name="el ecualizador"
  on={shown.enabled}
  ontoggle={() => slide({ ...shown, enabled: !shown.enabled })}
  class="min-h-44 flex-1"
>
  {#snippet aside()}
    {#if shown.enabled}
      <span class="digits truncate text-[0.6875rem] text-faint">
        {POINTS.find(([point]) => point === active)?.[2]}: {text(active)}
      </span>
    {/if}
  {/snippet}

  <div bind:this={area} class="relative min-h-0 flex-1 rounded-control bg-canvas">
    <svg
      class="absolute inset-0 size-full overflow-hidden rounded-control"
      viewBox="0 0 100 100"
      preserveAspectRatio="none"
      aria-hidden="true"
    >
      {#each FREQUENCIES as [frequency] (frequency)}
        {const x = $derived(audible.place(frequency) * 100)}
        <line class="grid-line" x1={x} x2={x} y1="0" y2="100" />
      {/each}
      {#each DECIBELS as db (db)}
        <line class={["grid-line", { zero: db === 0 }]} x1="0" x2="100" y1={height(db)} y2={height(db)} />
      {/each}
      {#if line}
        <polygon class="fill" points="0,50 {line} 100,50" />
        <polyline class="curve" points={line} />
      {/if}
    </svg>
    {#each FREQUENCIES as [frequency, name] (frequency)}
      <span
        class="digits pointer-events-none absolute bottom-0.5 pl-1 text-[0.625rem] text-faint"
        style:left={`${audible.place(frequency) * 100}%`}>{name}</span
      >
    {/each}
    {#each POINTS as [point, letter, name] (point)}
      <button
        type="button"
        class="point"
        style:left={`${audible.place(frequencyOf(point)) * 100}%`}
        style:top={`${height(gainOf(point))}%`}
        title={`${name}: ${text(point)}. ${point === "lowCut" ? "Arrastra a los lados" : "Arrastra en cualquier dirección"}. Doble clic para quitarlo`}
        aria-label={`${name}: ${text(point)}. Flechas para moverlo`}
        onfocus={() => (active = point)}
        onpointerenter={() => {
          if (!dragging) active = point;
        }}
        onpointerdown={(event) => {
          if (event.button !== 0) return;
          event.currentTarget.setPointerCapture(event.pointerId);
          dragging = active = point;
        }}
        {onpointermove}
        onlostpointercapture={() => {
          dragging = null;
          if (dragged) void slide(dragged);
        }}
        ondblclick={() => put(point, point === "lowCut" ? 20 : frequencyOf(point), 0)}
        onkeydown={(event) => onkeydown(event, point)}>{letter}</button
      >
    {/each}
  </div>
</EffectSection>

<style>
  .grid-line {
    stroke: var(--color-line);
    stroke-width: 1px;
    vector-effect: non-scaling-stroke;
  }

  .grid-line.zero {
    stroke: var(--color-control);
  }

  .curve {
    fill: none;
    stroke: var(--color-violet-bright);
    stroke-width: 2px;
    vector-effect: non-scaling-stroke;
  }

  .fill {
    fill: var(--color-violet);
    opacity: 0.22;
  }

  .point {
    position: absolute;
    display: grid;
    width: 1.375rem;
    height: 1.375rem;
    place-items: center;
    border-radius: 50%;
    background: var(--color-violet);
    color: var(--color-on-violet);
    font-size: 0.6875rem;
    font-weight: 700;
    transform: translate(-50%, -50%);
    cursor: grab;
    touch-action: none;
  }

  .point:active {
    cursor: grabbing;
  }
</style>
