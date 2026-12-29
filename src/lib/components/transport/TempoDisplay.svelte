<!-- The tempo and the signature, which are also written here. -->
<script lang="ts">
  import { t } from "$lib/i18n/index.svelte";
  import { formatBpm } from "$lib/music";
  import { studio } from "$lib/studio.svelte";
  import type { Project } from "$lib/types";

  let { project }: { project: Project } = $props();

  const COMMON = ["2/4", "3/4", "4/4", "5/4", "6/8", "7/8", "12/8"];
  const signature = $derived(`${project.tempo.beats}/${project.tempo.beatUnit}`);
  const signatures = $derived(COMMON.includes(signature) ? COMMON : [...COMMON, signature]);
  const bpm = $derived(formatBpm(project.tempo.centiBpm));

  async function changeBpm(event: Event & { currentTarget: HTMLInputElement }) {
    const input = event.currentTarget;
    const value = input.valueAsNumber;
    if (Number.isFinite(value)) {
      await studio.edit({ type: "setBpm", centiBpm: Math.max(0, Math.round(value * 100)) });
    }
    // Rust keeps it between 30 and 300, so the text may have to be corrected.
    input.value = bpm;
  }

  function changeSignature(value: string) {
    const [beats, beatUnit] = value.split("/").map(Number);
    void studio.edit({ type: "setSignature", beats, beatUnit });
  }
</script>

<label class="cell w-17 rounded-none hover:bg-hover" title={t.transport.tempoHint}>
  <input
    type="number"
    min="30"
    max="300"
    step="1"
    value={bpm}
    class="digits w-full bg-transparent text-center disabled:opacity-45"
    aria-label={t.transport.tempoLabel}
    disabled={studio.isRecording}
    onchange={changeBpm}
    onkeydown={(event) => event.key === "Enter" && event.currentTarget.blur()}
  />
  <span class="caption">BPM</span>
</label>
<label class="cell w-17 rounded-r-control hover:bg-hover" title={t.transport.signature}>
  <select
    class="digits w-full bg-none p-0 text-center [text-align-last:center] disabled:opacity-45"
    aria-label={t.transport.signature}
    value={signature}
    disabled={studio.isRecording}
    onchange={(event) => changeSignature(event.currentTarget.value)}
  >
    {#each signatures as option (option)}<option>{option}</option>{/each}
  </select>
  <span class="caption">{t.transport.signatureShort}</span>
</label>

<style>
  /* The arrows of the browser. The ones of the keyboard still work. */
  input {
    appearance: textfield;
  }

  input::-webkit-inner-spin-button {
    display: none;
  }

  /* Wins over the arrow and the padding that every select has. */
  .cell select {
    padding: 0;
    background: none;
  }
</style>
