<!-- The editor or the mixer. It can be below the tracks, at their right or on
     top of everything, and it is never created again when it moves: what was
     being done in it stays. The edge that touches the tracks changes its size. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import PanelControls from "$lib/components/shell/PanelControls.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { type PanelName, PLACES, USUAL_PANELS } from "$lib/panels";
  import { studio } from "$lib/studio.svelte";
  import type { Settings } from "$lib/types";

  interface Props {
    panel: PanelName;
    label: string;
    settings: Settings;
    children: Snippet;
  }

  let { panel, label, settings, children }: Props = $props();

  const KEY_STEP = 20;

  const place = $derived(settings[`${panel}Place`]);
  const { size, min, tracks } = $derived(PLACES[place]);
  const below = $derived(place === "bottom");
  const full = $derived(studio.fullPanel === panel);

  let element: HTMLElement;
  let dragged = $state<number | null>(null);
  let drag: { from: number; size: number } | null = null;

  const current = () => (below ? element.offsetHeight : element.offsetWidth);
  const along = (event: PointerEvent) => (below ? event.clientY : event.clientX);

  const limited = (wanted: number) => {
    const area = element.parentElement;
    const all = (below ? area?.clientHeight : area?.clientWidth) ?? Infinity;
    return Math.round(Math.max(min, Math.min(all - tracks, wanted)));
  };

  async function save(wanted: number) {
    dragged = wanted;
    await studio.changeSettings({ [size]: wanted });
    if (dragged === wanted) dragged = null;
  }

  function onkeydown(event: KeyboardEvent) {
    const [grow, shrink] = below ? ["ArrowUp", "ArrowDown"] : ["ArrowLeft", "ArrowRight"];
    const step = { [grow]: KEY_STEP, [shrink]: -KEY_STEP }[event.key];
    if (!step) return;
    event.preventDefault();
    void save(limited(current() + step));
  }
</script>

<!-- Using a panel makes it the one that `F` enlarges. -->
<section
  bind:this={element}
  class={["panel", full ? "full" : place]}
  style:--size={`${dragged ?? settings[size]}px`}
  style:--min={`${min}px`}
  style:--tracks={`${tracks}px`}
  aria-label={label}
  onpointerdowncapture={() => (studio.lastPanel = panel)}
  onfocusin={() => (studio.lastPanel = panel)}
>
  {#if !full}
    <!-- A separator that can be moved is a control, although Svelte does not know. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="edge"
      role="separator"
      aria-orientation={below ? "horizontal" : "vertical"}
      aria-label={t.panels.size}
      aria-valuenow={dragged ?? settings[size]}
      tabindex="0"
      title={t.panels.sizeHint}
      onpointerdown={(event) => {
        if (event.button !== 0) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        drag = { from: along(event), size: current() };
      }}
      onpointermove={(event) => {
        if (drag) dragged = limited(drag.size + drag.from - along(event));
      }}
      onlostpointercapture={() => {
        drag = null;
        if (dragged !== null) void save(dragged);
      }}
      ondblclick={() => save(limited(USUAL_PANELS[size]))}
      {onkeydown}
    ></div>
  {/if}
  <div class="@container flex min-h-0 flex-1 flex-col gap-2.5 overflow-y-auto px-4 pt-2 pb-3">
    <!-- A wide panel has room for the controls in its first row. -->
    <div class="flex shrink-0 items-center justify-between gap-2 @wide:hidden">
      <p class="truncate text-label text-faint">{label}</p>
      <PanelControls {panel} />
    </div>
    {@render children()}
  </div>
</section>

<style>
  .panel {
    position: relative;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--color-panel);
  }

  .bottom {
    grid-area: 2 / 1;
    height: clamp(var(--min), var(--size), 100cqh - var(--tracks));
    border-top: 1px solid var(--color-line);
  }

  .right {
    grid-area: 1 / 2 / span 2;
    width: clamp(var(--min), var(--size), 100cqw - var(--tracks));
    border-left: 1px solid var(--color-line);
  }

  /* The tracks stay behind, so they do not lose their place. */
  .full {
    position: absolute;
    inset: 0;
    z-index: 25;
  }

  .edge {
    position: absolute;
    z-index: 21;
    touch-action: none;
  }

  .bottom .edge {
    inset: -4px 0 auto;
    height: 8px;
    cursor: ns-resize;
  }

  .right .edge {
    inset: 0 auto 0 -4px;
    width: 8px;
    cursor: ew-resize;
  }

  .edge::after {
    content: "";
    position: absolute;
    background: var(--color-violet);
    opacity: 0;
    transition: opacity var(--duration-quick);
  }

  .bottom .edge::after {
    inset: 3px 0;
  }

  .right .edge::after {
    inset: 0 3px;
  }

  .edge:hover::after,
  .edge:active::after,
  .edge:focus-visible::after {
    opacity: 1;
  }
</style>
