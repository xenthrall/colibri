<!-- What every editor of patterns has on top: hear it, choose it, change its
     length and put it in the song. -->
<script lang="ts">
  import Copy from "@lucide/svelte/icons/copy";
  import ListMusic from "@lucide/svelte/icons/list-music";
  import Play from "@lucide/svelte/icons/play";
  import Plus from "@lucide/svelte/icons/plus";
  import Square from "@lucide/svelte/icons/square";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import type { Snippet } from "svelte";
  import PanelControls from "$lib/components/shell/PanelControls.svelte";
  import EditableName from "$lib/components/ui/EditableName.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import MenuItem from "$lib/components/ui/MenuItem.svelte";
  import Popover from "$lib/components/ui/Popover.svelte";
  import Slider from "$lib/components/ui/Slider.svelte";
  import TextButton from "$lib/components/ui/TextButton.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { ExamplePattern, Pattern, Project } from "$lib/types";

  interface Props {
    pattern: Pattern;
    project: Project;
    /** Patterns to start from. */
    examples: ExamplePattern[];
    /** Controls that only one editor has. */
    children?: Snippet;
  }

  let { pattern, project, examples, children }: Props = $props();

  const patterns = $derived(project.patterns.filter(({ kind }) => (kind === "drums") === (pattern.kind === "drums")));
  /** This pattern, and not the one of another instrument. */
  const alone = $derived(studio.transport === "pattern" && studio.patternTick !== null);
  const blocked = $derived(studio.isRecording);
</script>

<div class="flex shrink-0 flex-wrap items-center gap-x-1.5 gap-y-2 @wide:flex-nowrap">
  <button
    type="button"
    class="mr-1 flex h-8 shrink-0 items-center gap-2 rounded-control bg-violet px-3 font-semibold text-on-violet hover:bg-violet/80 disabled:pointer-events-none disabled:opacity-40"
    title={t.pattern.playHint}
    aria-pressed={alone}
    disabled={blocked}
    onclick={studio.togglePattern}
  >
    {#if alone}<Square size={15} fill="currentColor" /> {t.pattern.stop}
    {:else}<Play size={15} fill="currentColor" /> {t.pattern.play}{/if}
  </button>

  <Popover label={t.pattern.choose}>
    {#snippet trigger()}<ListMusic size={18} />{/snippet}
    {#snippet children(close)}
      {const choose = (action: () => unknown) => () => {
        close();
        action();
      }}
      <div class="max-h-72 min-w-48 overflow-y-auto">
        {#each patterns as other (other.id)}
          <MenuItem onclick={choose(() => studio.showPattern(other.id))}>
            <span
              class="size-2 rounded-full {other.id === pattern.id ? 'bg-violet-bright' : ''}"
            ></span>
            {other.name}
          </MenuItem>
        {/each}
        {#if pattern.kind !== "drums"}
          <hr class="my-1.5 border-line" />
          {#each [["melody", t.pattern.newMelody], ["chords", t.pattern.newChords]] as const as [kind, name] (kind)}
            <MenuItem
              disabled={blocked}
              onclick={choose(() => studio.addPattern(kind))}
            >
              <Plus size={14} />
              {name}
            </MenuItem>
          {/each}
        {/if}
        <hr class="my-1.5 border-line" />
        <p class="px-2.5 py-1 text-label text-faint">{t.pattern.startFromExample}</p>
        {#each examples as example (example)}
          <MenuItem
            disabled={blocked}
            onclick={choose(() => studio.addExample(example))}
          >
            <Plus size={14} />
            {t.pattern.examples[example]}
          </MenuItem>
        {/each}
      </div>
    {/snippet}
  </Popover>
  <h2 class="w-44 min-w-15 shrink font-semibold">
    <EditableName
      value={pattern.name}
      label={t.pattern.name}
      onrename={(name) => studio.edit({ type: "renamePattern", pattern: pattern.id, name })}
    />
  </h2>
  <IconButton
    label={t.pattern.new}
    disabled={blocked}
    onclick={() => studio.addPattern(pattern.kind)}
  >
    <Plus size={17} />
  </IconButton>
  <IconButton
    label={t.pattern.duplicate}
    disabled={blocked}
    onclick={() => studio.duplicatePattern(pattern)}
  >
    <Copy size={16} />
  </IconButton>
  <IconButton
    label={t.pattern.delete}
    disabled={blocked || patterns.length < 2}
    onclick={() => studio.edit({ type: "deletePattern", pattern: pattern.id })}
  >
    <Trash2 size={16} />
  </IconButton>

  <div
    class="ml-2 flex shrink-0 rounded-control bg-raised p-0.5"
    role="group"
    aria-label={t.pattern.bars}
  >
    {#each [1, 2, 4, 8] as bars (bars)}
      <button
        type="button"
        class="digits h-7 min-w-8 rounded-[6px] px-2 {bars === pattern.bars
          ? 'bg-violet text-on-violet'
          : 'text-muted hover:text-ink'}"
        title={t.pattern.barCount(bars)}
        aria-pressed={bars === pattern.bars}
        disabled={blocked}
        onclick={() => studio.edit({ type: "setPatternBars", pattern: pattern.id, bars })}
        >{bars}</button
      >
    {/each}
  </div>

  <!-- In a narrow panel there is only room for its name. -->
  <div class="ml-2 w-44 min-w-20 @max-[72rem]:[&_.value]:hidden">
    <Slider
      name={t.pattern.swing}
      label={t.pattern.swingHint}
      min={0}
      max={100}
      step={1}
      value={pattern.swing}
      format={t.percent}
      onslide={(swing) =>
        studio.editContinuously({ type: "setSwing", pattern: pattern.id, swing })}
    />
  </div>
  {@render children?.()}

  <div class="ml-auto flex shrink-0 items-center gap-1">
    <TextButton
      title={t.pattern.placeHint}
      disabled={blocked}
      onclick={() => studio.placePattern()}><Plus size={16} /> {t.pattern.place}</TextButton
    >
    <div class="hidden @wide:block"><PanelControls panel="editor" /></div>
  </div>
</div>
