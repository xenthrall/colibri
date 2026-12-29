<script lang="ts">
  import Info from "@lucide/svelte/icons/info";
  import TriangleAlert from "@lucide/svelte/icons/triangle-alert";
  import X from "@lucide/svelte/icons/x";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";
</script>

<div
  class="pointer-events-none fixed inset-x-0 bottom-10 z-40 flex flex-col items-center gap-2 px-6"
>
  {#each studio.toasts as toast (toast.id)}
    <div
      class="toast pointer-events-auto flex max-w-xl items-center gap-3 rounded-panel border border-line bg-raised py-1.5 pr-1.5 pl-4 shadow-xl"
      role={toast.kind === "error" ? "alert" : "status"}
    >
      {#if toast.kind === "error"}
        <TriangleAlert size={18} class="shrink-0 text-track-gold" />
      {:else}
        <Info size={18} class="shrink-0 text-violet-bright" />
      {/if}
      <p class="py-1 whitespace-pre-line select-text">{toast.text}</p>
      <IconButton label={t.shell.closeMessage} onclick={() => studio.dismiss(toast.id)}>
        <X size={16} />
      </IconButton>
    </div>
  {/each}
</div>

<style>
  .toast {
    animation: arrive 180ms var(--ease-settle);
  }

  @keyframes arrive {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
  }
</style>
