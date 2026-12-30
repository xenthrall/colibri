<!-- Asks for a base, or for a change, and shows it before it goes into the song.
     It has its own column, so it can be used together with the editor and the
     mixer. -->
<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import Play from "@lucide/svelte/icons/play";
  import SettingsIcon from "@lucide/svelte/icons/settings";
  import Sparkles from "@lucide/svelte/icons/sparkles";
  import Trash from "@lucide/svelte/icons/trash-2";
  import X from "@lucide/svelte/icons/x";
  import { onMount, tick } from "svelte";
  import { assistant } from "$lib/assistant.svelte";
  import ChangeCard from "$lib/components/assistant/ChangeCard.svelte";
  import Choices from "$lib/components/ui/Choices.svelte";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import TextButton from "$lib/components/ui/TextButton.svelte";
  import { language, t } from "$lib/i18n/index.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { Settings } from "$lib/types";

  let { settings }: { settings: Settings } = $props();

  const texts = $derived(t.assistant);
  const { stage, task, written, progress } = $derived(assistant);
  const form = $derived(texts.tasks[task]);
  const base = $derived(written?.task === "create" ? written.base : null);
  const working = $derived(stage === "working");
  const elapsed = $derived(
    `${Math.floor(assistant.seconds / 60)}:${String(assistant.seconds % 60).padStart(2, "0")}`,
  );

  onMount(() => void assistant.load());

  /** In a low window the answer would be out of sight. It grows once heard. */
  function reveal(card: HTMLElement) {
    void assistant.heard;
    void tick().then(() => card.scrollIntoView({ block: "nearest" }));
  }
</script>

<aside
  class="flex w-80 shrink-0 flex-col border-l border-line bg-panel"
  aria-label={texts.title}
>
  <header class="flex items-center justify-between py-2 pr-2 pl-4">
    <h2 class="flex items-center gap-2 font-display text-base font-semibold">
      <Sparkles size={16} class="text-violet-bright" />
      {texts.title}
    </h2>
    <IconButton label={texts.close} onclick={assistant.toggle}><X size={18} /></IconButton>
  </header>

  <div class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-4 pt-1 pb-4">
    {#if !settings.assistant || assistant.provider?.hasKey === false}
      <p class="text-muted">{settings.assistant ? texts.needsKey : texts.isOff}</p>
      <div>
        <TextButton primary onclick={() => studio.openSettings("assistant")}>
          <SettingsIcon size={16} />
          {texts.setUp}
        </TextButton>
      </div>
    {:else}
      <form
        class="flex flex-col gap-3"
        onsubmit={(event) => {
          event.preventDefault();
          void assistant.ask();
        }}
      >
        {#if assistant.canChange && !working}
          <Choices
            label={texts.task}
            options={texts.taskNames}
            chosen={task}
            hint={(_, task) => texts.tasks[task].what}
            onchoose={assistant.choose}
          />
        {/if}
        <label class="font-semibold" for="assistant-request">{form.what}</label>
        <textarea
          id="assistant-request"
          class="h-24 w-full resize-none rounded-control border border-line bg-canvas px-3 py-2 select-text placeholder:text-faint disabled:opacity-60"
          placeholder={form.placeholder}
          maxlength="1000"
          disabled={working}
          bind:value={assistant.requests[task]}
          onkeydown={(event) => {
            if (event.key === "Enter" && !event.shiftKey) {
              event.preventDefault();
              void assistant.ask();
            }
          }}
        ></textarea>
        {#if !working}
          <Choices
            label={texts.ideas}
            options={form.ideas}
            hint={(name) => name}
            onchoose={(idea) => (assistant.requests[task] = form.requests[idea])}
          />
          {#if task === "change" && studio.project}
            <label class="flex items-center justify-between gap-3">
              <span class="text-label text-faint">{texts.where}</span>
              <select
                class="h-8 max-w-48 min-w-0 rounded-control bg-raised px-2.5"
                value={assistant.track === null ? "" : `${assistant.track}`}
                onchange={({ currentTarget: { value } }) =>
                  assistant.limitTo(value ? Number(value) : null)}
              >
                <option value="">{texts.wholeSong}</option>
                {#each studio.project.tracks as track (track.id)}
                  <option value={`${track.id}`}>{track.name}</option>
                {/each}
              </select>
            </label>
          {/if}
          <div>
            <p class="mb-1.5 text-label text-faint">{texts.care}</p>
            <Choices
              label={texts.care}
              options={texts.cares}
              chosen={assistant.care}
              hint={(_, care) => form.careHints[care]}
              onchoose={(care) => (assistant.care = care)}
            />
            <p class="mt-1.5 text-label text-faint">{form.careHints[assistant.care]}</p>
          </div>
          <div>
            <TextButton primary disabled={!assistant.requests[task].trim()} onclick={assistant.ask}>
              <Sparkles size={16} />
              {form.ask}
            </TextButton>
          </div>
        {/if}
      </form>

      {#if working && progress}
        <div class="card" {@attach reveal}>
          <p class="flex justify-between gap-2 font-semibold">
            <span role="status">
              {progress.stage === "correcting"
                ? texts.stages.correcting(progress.time)
                : texts.stages[progress.stage]}
            </span>
            <span class="digits text-muted">{elapsed}</span>
          </p>
          <div class="wait" aria-hidden="true"></div>
          <p class="text-label text-faint">{texts.keepWorking}</p>
          <div><TextButton onclick={assistant.cancel}>{texts.cancel}</TextButton></div>
        </div>
      {:else if written?.task === "change" && (stage === "ready" || stage === "added")}
        <div class="card" {@attach reveal}><ChangeCard change={written.change} /></div>
      {:else if base && (stage === "ready" || stage === "added")}
        <div class="card" {@attach reveal}>
          <div>
            <h3 class="font-display text-base font-semibold select-text">{base.title}</h3>
            <p class="text-label text-muted">
              {base.bpm} BPM · {language.notes[base.key.root]}
              {t.notes.scales[base.key.scale]}
            </p>
          </div>
          <p class="text-label text-muted">{base.tracks.join(" · ")}</p>
          {#if stage === "ready"}
            <p class="text-label text-faint">{texts.whereItGoes}</p>
            <div class="flex flex-wrap gap-2">
              <TextButton primary disabled={studio.isRecording} onclick={assistant.listen}>
                <Play size={16} />
                {texts.add}
              </TextButton>
              <TextButton onclick={assistant.discard}>{texts.forget}</TextButton>
            </div>
          {:else}
            <p class="flex items-center gap-2 text-label">
              <Check size={16} class="shrink-0 text-violet-bright" />
              {texts.isAdded}
            </p>
            <div class="flex flex-wrap gap-2">
              <TextButton primary onclick={assistant.keep}>{texts.keep}</TextButton>
              <TextButton disabled={studio.isRecording} onclick={assistant.remove}>
                <Trash size={16} />
                {texts.remove}
              </TextButton>
            </div>
          {/if}
        </div>
      {/if}

      <button
        type="button"
        class="mt-auto truncate rounded-control py-1 text-left text-label text-faint hover:text-ink"
        title={texts.changeModel}
        onclick={() => studio.openSettings("assistant")}
      >
        {texts.providers[settings.assistantProvider]} · {assistant.model ?? "…"}
      </button>
    {/if}
  </div>
</aside>

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
    padding: 0.875rem;
    scroll-margin: 1rem;
    border: 1px solid var(--color-line);
    border-radius: var(--radius-panel);
    background: var(--color-canvas);
  }

  /* Nobody knows how much is left, so it only says that it goes on. */
  .wait {
    height: 3px;
    border-radius: 2px;
    background: var(--gradient-ring);
    animation: breathe 1.6s ease-in-out infinite alternate;
  }

  @keyframes breathe {
    from {
      opacity: 0.25;
    }
  }
</style>
