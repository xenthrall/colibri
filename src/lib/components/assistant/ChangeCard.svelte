<!-- A change to the song: what it does, and how it sounds before and after. -->
<script lang="ts">
  import Play from "@lucide/svelte/icons/play";
  import { assistant } from "$lib/assistant.svelte";
  import Choices from "$lib/components/ui/Choices.svelte";
  import TextButton from "$lib/components/ui/TextButton.svelte";
  import { language, t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { Change, Difference } from "$lib/types";

  let { change }: { change: Change } = $props();

  const texts = $derived(t.assistant);
  const answers = $derived(change.differences.length === 0);

  function describe(difference: Difference): string {
    const names = texts.differences;
    switch (difference.type) {
      case "tempo":
        return names.tempo(difference.bpm);
      case "key":
        return names.key(
          `${language.notes[difference.key.root]} ${t.notes.scales[difference.key.scale]}`,
        );
      case "renamed":
        return names.renamed(difference.track, difference.name);
      case "volume": {
        const db = Math.abs(difference.db).toLocaleString(undefined, { maximumFractionDigits: 1 });
        return names.volume(difference.track, difference.db > 0, db);
      }
      case "echo":
      case "reverb":
        return names[difference.type](difference.track, difference.more);
      case "notes": {
        const bars = difference.bars.map(([from, to]) =>
          from === to ? `${from}` : `${from}–${to}`,
        );
        return names.notes(difference.track, bars.join(", "));
      }
      default:
        return names[difference.type](difference.track);
    }
  }
</script>

<p class="select-text">{change.text}</p>
{#if answers}
  <p class="text-label text-faint">{texts.noChange}</p>
  <div><TextButton onclick={assistant.discard}>{texts.understood}</TextButton></div>
{:else}
  <div>
    <h3 class="mb-1 text-label font-semibold text-muted">{texts.whatChanges}</h3>
    <ul class="flex list-disc flex-col gap-1 pl-4 text-label text-muted select-text">
      {#each change.differences as difference, index (index)}
        <li>{describe(difference)}</li>
      {/each}
    </ul>
  </div>
  {#if assistant.heard}
    <Choices
      label={texts.compare}
      options={texts.versions}
      chosen={assistant.stage === "added" ? "after" : "before"}
      hint={(_, version) => texts.versionHints[version]}
      onchoose={(version) => (version === "after" ? assistant.add() : assistant.remove())}
    />
  {/if}
  <div class="flex flex-wrap gap-2">
    {#if assistant.heard}
      <TextButton primary disabled={studio.isRecording} onclick={assistant.keep}>
        {texts.accept}
      </TextButton>
    {:else}
      <TextButton primary disabled={studio.isRecording} onclick={assistant.listen}>
        <Play size={16} />
        {texts.listen}
      </TextButton>
    {/if}
    <TextButton disabled={studio.isRecording} onclick={assistant.discard}>
      {texts.forget}
    </TextButton>
  </div>
{/if}
