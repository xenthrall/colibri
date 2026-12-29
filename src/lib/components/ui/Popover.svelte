<!-- A small panel next to its button. The browser's own popover closes it with
     Escape or by clicking outside. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    label: string;
    trigger: Snippet;
    children: Snippet<[close: () => void]>;
    triggerClass?: string;
    onopen?: () => void;
  }

  let { label, trigger, children, triggerClass = "icon-button", onopen }: Props = $props();

  const id = $props.id();
  const MARGIN = 8;
  let button: HTMLButtonElement;
  let panel: HTMLDivElement;
  let open = $state(false);

  function place() {
    // The panel can be in another window.
    const { innerWidth, innerHeight } = button.ownerDocument.defaultView ?? window;
    const anchor = button.getBoundingClientRect();
    const { offsetWidth: width, offsetHeight: height } = panel;
    const left = Math.min(anchor.left, innerWidth - width - MARGIN);
    const below = anchor.bottom + 4;
    const fits = below + height + MARGIN <= innerHeight;
    panel.style.left = `${Math.max(MARGIN, left)}px`;
    panel.style.top = `${fits ? below : Math.max(MARGIN, anchor.top - height - 4)}px`;
  }

  function ontoggle(event: ToggleEvent) {
    open = event.newState === "open";
    if (open) {
      place();
      onopen?.();
    }
  }
</script>

<svelte:window onresize={() => open && place()} />

<button
  bind:this={button}
  type="button"
  class={triggerClass}
  title={label}
  aria-label={label}
  aria-expanded={open}
  popovertarget={id}
>
  {@render trigger()}
</button>

<div
  bind:this={panel}
  {id}
  popover="auto"
  data-tauri-drag-region="false"
  class="fixed m-0 rounded-panel border border-line bg-raised p-1.5 text-ink shadow-2xl"
  {ontoggle}
>
  {@render children(() => panel.hidePopover())}
</div>
