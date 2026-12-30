<!-- A window over the studio. Escape or a click around it closes it. -->
<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import Toasts from "$lib/components/shell/Toasts.svelte";

  interface Props {
    label: string;
    /** Its size. */
    class: string;
    onclose: () => void;
    /** For the buttons inside. */
    close?: () => void;
    children: Snippet;
  }

  let { label, class: size, onclose, close = $bindable(), children }: Props = $props();

  let dialog: HTMLDialogElement;
  onMount(() => {
    close = () => dialog.close();
    dialog.showModal();
  });
</script>

<dialog
  bind:this={dialog}
  class="m-auto overflow-hidden rounded-panel border border-line bg-panel text-ink shadow-2xl backdrop:bg-canvas/70 {size}"
  aria-label={label}
  {onclose}
  onpointerdown={(event) => {
    // What is around it belongs to the dialog itself.
    if (event.target === dialog) dialog.close();
  }}
>
  {@render children()}
  <!-- Nothing outside of an open dialog can be reached. -->
  <Toasts />
</dialog>
