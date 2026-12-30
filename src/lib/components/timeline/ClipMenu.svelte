<!-- What can be done with a clip, where it was clicked. -->
<script lang="ts">
  import { tick } from "svelte";
  import AudioWaveform from "@lucide/svelte/icons/audio-waveform";
  import Copy from "@lucide/svelte/icons/copy";
  import PencilLine from "@lucide/svelte/icons/pencil-line";
  import Piano from "@lucide/svelte/icons/piano";
  import Scissors from "@lucide/svelte/icons/scissors";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import MenuItem from "$lib/components/ui/MenuItem.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";

  const MARGIN = 8;
  let panel: HTMLDivElement;
  let open = $state(false);

  const selection = $derived(studio.selection);
  const blocked = $derived(studio.isRecording);

  /** Selects the clip under the pointer and shows its menu. */
  export async function show(event: MouseEvent) {
    const clip = (event.target as Element).closest<HTMLElement>("[data-clip]");
    if (!clip) return;
    studio.selectedClipId = Number(clip.dataset.clip);
    // Its options depend on the clip, and its size on them.
    await tick();
    if (!open) panel.showPopover();
    open = true;
    // With the menu key there is no pointer: it opens on the clip.
    const box = clip.getBoundingClientRect();
    const [x, y] = event.clientX || event.clientY ? [event.clientX, event.clientY] : [box.left + 16, box.top + 16];
    panel.style.left = `${Math.max(MARGIN, Math.min(x, window.innerWidth - panel.offsetWidth - MARGIN))}px`;
    panel.style.top = `${Math.max(MARGIN, Math.min(y, window.innerHeight - panel.offsetHeight - MARGIN))}px`;
    panel.querySelector<HTMLElement>("button:not(:disabled)")?.focus({ preventScroll: true });
  }

  function hide() {
    if (open) panel.hidePopover();
    open = false;
  }

  function choose(action: () => unknown) {
    hide();
    action();
  }

  function onkeydown(event: KeyboardEvent) {
    if (!open) return;
    const items = [...panel.querySelectorAll<HTMLElement>("button:not(:disabled)")];
    const at = items.indexOf(document.activeElement as HTMLElement);
    if (event.key === "Escape" || event.key === "Tab") hide();
    else if (event.key === "ArrowDown") items[(at + 1) % items.length]?.focus();
    else if (event.key === "ArrowUp") items[(at - 1 + items.length) % items.length]?.focus();
    // The menu item is pressed; the rest of the shortcuts wait.
    else if (event.key !== "Enter" && event.key !== " ") return;
    else return event.stopPropagation();
    event.preventDefault();
    event.stopPropagation();
  }

</script>

<!-- An automatic popover would close when the right button is released. -->
<svelte:window
  onpointerdowncapture={(event) => !panel.contains(event.target as Node) && hide()}
  onkeydowncapture={onkeydown}
  onblur={hide}
  onresize={hide}
/>

<div
  bind:this={panel}
  popover="manual"
  class="fixed m-0 rounded-panel border border-line bg-raised p-1.5 text-ink shadow-2xl"
>
  {#if selection?.type === "pattern"}
    {const { track, pattern } = $derived(selection)}
    <MenuItem onclick={() => choose(() => studio.openEditor(track.id, pattern.id))}>
      <PencilLine size={16} /> {t.timeline.editPattern[pattern.kind]}
    </MenuItem>
    <hr class="my-1.5 border-line" />
  {:else if selection?.type === "audio"}
    {const { clip } = $derived(selection)}
    <MenuItem disabled={blocked} onclick={() => choose(() => (studio.fitting = clip.id))}>
      <AudioWaveform size={16} /> {t.timeline.fitTempo}
    </MenuItem>
    <MenuItem disabled={blocked} onclick={() => choose(() => (studio.transcribing = clip.id))}>
      <Piano size={16} /> {t.timeline.toPiano}
    </MenuItem>
    <hr class="my-1.5 border-line" />
  {/if}
  <MenuItem disabled={blocked} shortcut="S" onclick={() => choose(studio.splitSelected)}>
    <Scissors size={16} /> {t.timeline.split}
  </MenuItem>
  <MenuItem disabled={blocked} shortcut="Ctrl + D" onclick={() => choose(studio.duplicateSelected)}>
    <Copy size={16} /> {t.timeline.duplicate}
  </MenuItem>
  <MenuItem disabled={blocked} shortcut={t.common.deleteKey} onclick={() => choose(studio.deleteSelected)}>
    <Trash2 size={16} /> {t.timeline.delete}
  </MenuItem>
</div>
