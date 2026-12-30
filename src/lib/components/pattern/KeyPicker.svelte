<!-- The key of the song, which guides every editor of notes and chords. -->
<script lang="ts">
  import { entriesOf, language, t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { Key, Scale } from "$lib/types";

  interface Props {
    songKey: Key | null;
    /** The song takes it, unless this says something else. */
    onchoose?: (key: Key | null) => void;
  }

  let { songKey, onchoose = (key) => void studio.edit({ type: "setKey", key }) }: Props = $props();

  const scales = $derived(entriesOf(t.notes.scales));
</script>

<select
  class="h-7 rounded-control bg-raised px-1.5 text-label"
  title={t.pattern.keyHint}
  aria-label={t.pattern.keyRoot}
  value={songKey?.root ?? "none"}
  onchange={(event) => {
    const { value } = event.currentTarget;
    const key = { scale: songKey?.scale ?? "minor", root: Number(value) };
    onchoose(value === "none" ? null : key);
  }}
>
  <option value="none">{t.pattern.noKey}</option>
  {#each language.notes as name, root (root)}<option value={root}>{name}</option>{/each}
</select>
{#if songKey}
  <select
    class="h-7 rounded-control bg-raised px-1.5 text-label"
    title={t.pattern.scaleHint}
    aria-label={t.pattern.scale}
    value={songKey.scale}
    onchange={(event) => {
      const scale = event.currentTarget.value as Scale;
      onchoose({ ...songKey, scale });
    }}
  >
    {#each scales as [scale, name] (scale)}<option value={scale}>{name}</option>{/each}
  </select>
{/if}
