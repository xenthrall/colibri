<!-- The lower part of the window. Its top edge changes its height, which is
     the same for every editor and is remembered. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";

  interface Props {
    label: string;
    height: number;
    children: Snippet;
  }

  let { label, height, children }: Props = $props();

  const DEFAULT = 380;
  const MIN = 200;
  /** What is always left for the tracks. */
  const TRACKS = 128;
  const KEY_STEP = 20;

  let panel: HTMLElement;
  let dragged = $state<number | null>(null);
  let drag: { y: number; height: number } | null = null;

  const limited = (wanted: number) => {
    const room = (panel.parentElement?.clientHeight ?? Infinity) - TRACKS;
    return Math.round(Math.max(MIN, Math.min(room, wanted)));
  };

  async function save(panelHeight: number) {
    dragged = panelHeight;
    await studio.changeSettings({ panelHeight });
    if (dragged === panelHeight) dragged = null;
  }

  function onkeydown(event: KeyboardEvent) {
    const step = { ArrowUp: KEY_STEP, ArrowDown: -KEY_STEP }[event.key];
    if (!step) return;
    event.preventDefault();
    void save(limited(panel.offsetHeight + step));
  }
</script>

<section
  bind:this={panel}
  class="relative flex shrink-0 flex-col border-t border-line bg-panel"
  style:height={`${dragged ?? height}px`}
  style:min-height={`${MIN}px`}
  style:max-height={`calc(100% - ${TRACKS}px)`}
  aria-label={label}
>
  <!-- A separator that can be moved is a control, although Svelte does not know. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    class="edge"
    role="separator"
    aria-orientation="horizontal"
    aria-label={t.shell.panelHeight}
    aria-valuenow={dragged ?? height}
    tabindex="0"
    title={t.shell.panelHeightHint}
    onpointerdown={(event) => {
      if (event.button !== 0) return;
      event.currentTarget.setPointerCapture(event.pointerId);
      drag = { y: event.clientY, height: panel.offsetHeight };
    }}
    onpointermove={(event) => {
      if (drag) dragged = limited(drag.height + drag.y - event.clientY);
    }}
    onlostpointercapture={() => {
      drag = null;
      if (dragged !== null) void save(dragged);
    }}
    ondblclick={() => save(limited(DEFAULT))}
    {onkeydown}
  ></div>
  <div class="flex min-h-0 flex-1 flex-col gap-2.5 overflow-y-auto px-4 pt-2 pb-3">
    {@render children()}
  </div>
</section>

<style>
  .edge {
    position: absolute;
    inset: -4px 0 auto;
    z-index: 21;
    height: 8px;
    cursor: ns-resize;
    touch-action: none;
  }

  .edge::after {
    content: "";
    position: absolute;
    inset: 3px 0 auto;
    height: 2px;
    background: var(--color-violet);
    opacity: 0;
    transition: opacity var(--duration-quick);
  }

  .edge:hover::after,
  .edge:active::after,
  .edge:focus-visible::after {
    opacity: 1;
  }
</style>
