<script lang="ts">
  import Grid from "@lucide/svelte/icons/grid-3x3";
  import Keyboard from "@lucide/svelte/icons/keyboard";
  import Magnet from "@lucide/svelte/icons/magnet";
  import ZoomIn from "@lucide/svelte/icons/zoom-in";
  import ZoomOut from "@lucide/svelte/icons/zoom-out";
  import Rows3 from "@lucide/svelte/icons/rows-3";
  import SettingsIcon from "@lucide/svelte/icons/settings";
  import SlidersVertical from "@lucide/svelte/icons/sliders-vertical";
  import Sparkles from "@lucide/svelte/icons/sparkles";
  import { assistant } from "$lib/assistant.svelte";
  import SelectionInfo from "$lib/components/shell/SelectionInfo.svelte";
  import MenuItem from "$lib/components/ui/MenuItem.svelte";
  import { entriesOf, t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { SnapStep, TimelineUnit } from "$lib/types";
  import ThemeMenu from "$lib/components/shell/ThemeMenu.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import Popover from "$lib/components/ui/Popover.svelte";
</script>

{#snippet shortcuts(title: string, list: [keys: string, action: string][])}
  <section>
    <h3 class="mb-2 text-label text-faint">{title}</h3>
    <dl class="grid grid-cols-[auto_1fr] gap-x-5 gap-y-1.5 text-body">
      {#each list as [keys, action] (keys)}
        <dt class="font-semibold">{keys}</dt>
        <dd class="text-muted">{action}</dd>
      {/each}
    </dl>
  </section>
{/snippet}

<footer
  class="flex h-(--statusbar-height) shrink-0 items-center gap-1 border-t border-line bg-panel px-3 text-label"
>
  <IconButton
    label={studio.settings?.snap
      ? t.shell.snapOn
      : t.shell.snapOff}
    pressed={studio.settings?.snap ?? false}
    onclick={() => studio.changeSettings({ snap: !studio.settings?.snap })}
  >
    <Magnet size={16} />
  </IconButton>
  <IconButton
    label={studio.showGrid ? t.shell.hideGrid : t.shell.showGrid}
    pressed={studio.showGrid}
    onclick={() => (studio.showGrid = !studio.showGrid)}
  >
    <Grid size={16} />
  </IconButton>
  {#if studio.settings}
    {const { snapTo, timelineUnit } = $derived(studio.settings)}
    <select
      class="h-5.5 rounded-[5px] bg-raised px-1.5"
      title={t.shell.snapToHint}
      aria-label={t.shell.snapTo}
      value={snapTo}
      onchange={(event) =>
        studio.changeSettings({ snapTo: event.currentTarget.value as SnapStep })}
    >
      {#each entriesOf(t.settings.snapSteps) as [step, name] (step)}<option value={step}>{name}</option>{/each}
    </select>
    <select
      class="mx-1 h-5.5 rounded-[5px] bg-raised px-1.5"
      title={t.shell.timelineUnit}
      aria-label={t.shell.timelineUnit}
      value={timelineUnit}
      onchange={(event) =>
        studio.changeSettings({ timelineUnit: event.currentTarget.value as TimelineUnit })}
    >
      {#each entriesOf(t.settings.timelineUnits) as [unit, name] (unit)}<option value={unit}>{name}</option
        >{/each}
    </select>
  {/if}
  <Popover label={t.shell.shortcuts}>
    {#snippet trigger()}<Keyboard size={17} />{/snippet}
    <div class="flex max-h-[70vh] gap-4 overflow-y-auto p-3">
      {@render shortcuts(t.shell.shortcutsAnywhere, t.shortcuts.anywhere)}
      <div class="flex flex-col gap-4">
        {@render shortcuts(t.shell.shortcutsNotes, t.shortcuts.notes)}
        {@render shortcuts(t.shell.shortcutsPlaying, t.shortcuts.keyboard)}
      </div>
    </div>
  </Popover>

  <ThemeMenu />
  <IconButton label={t.shell.openSettings} onclick={() => studio.openSettings()}>
    <SettingsIcon size={16} />
  </IconButton>

  <p class={["truncate px-2 text-muted", { "sr-only": !studio.busy }]} role="status">
    {studio.busy}
  </p>
  <div class="flex min-w-0 flex-1 justify-center">
    {#if studio.project && studio.selection}
      <SelectionInfo selection={studio.selection} project={studio.project} />
    {/if}
  </div>

  {#if studio.project}
    <span class="digits px-2 text-faint max-[1240px]:hidden" title={t.shell.sampleRate}>
      {studio.project.sampleRate.toLocaleString(t.locale)} Hz
    </span>
  {/if}
  {#if studio.project}
    <button
      type="button"
      class={[
        "mr-1 flex h-5.5 shrink-0 items-center gap-1.5 rounded-[5px] px-2 transition-colors duration-(--duration-quick) hover:bg-hover",
        studio.mixerShown ? "bg-raised text-violet-bright" : "text-muted",
      ]}
      title={t.shell.toggleMixer}
      aria-pressed={studio.mixerShown}
      onclick={studio.toggleMixer}
    >
      <SlidersVertical size={15} /> {t.shell.mixer}
    </button>
    <button
      type="button"
      class={[
        "mr-1 flex h-5.5 shrink-0 items-center gap-1.5 rounded-[5px] px-2 transition-colors duration-(--duration-quick) hover:bg-hover",
        assistant.open ? "bg-raised text-violet-bright" : "text-muted",
      ]}
      title={t.assistant.toggle}
      aria-pressed={assistant.open}
      onclick={assistant.toggle}
    >
      <Sparkles size={15} /> {t.assistant.title}
    </button>
  {/if}
  <Popover label={t.shell.trackHeight}>
    {#snippet trigger()}<Rows3 size={16} />{/snippet}
    {#snippet children(close)}
      {#each entriesOf(t.settings.trackSizes) as [trackSize, name] (trackSize)}
        <MenuItem
          chosen={studio.settings?.trackSize === trackSize}
          onclick={() => {
            close();
            void studio.changeSettings({ trackSize });
          }}>{name}</MenuItem
        >
      {/each}
    {/snippet}
  </Popover>
  <IconButton
    label={t.shell.zoomOut}
    onclick={() => studio.zoomTo(studio.pixelsPerSecond / 1.5)}
  >
    <ZoomOut size={16} />
  </IconButton>
  <IconButton
    label={t.shell.zoomIn}
    onclick={() => studio.zoomTo(studio.pixelsPerSecond * 1.5)}
  >
    <ZoomIn size={16} />
  </IconButton>
</footer>

<style>
  footer :global(.icon-button) {
    width: 1.625rem;
    height: 1.5rem;
  }
</style>
