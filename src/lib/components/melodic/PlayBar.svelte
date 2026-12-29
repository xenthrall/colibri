<!-- What is needed while the keys of the computer play the instrument. -->
<script lang="ts">
  import Minus from "@lucide/svelte/icons/minus";
  import Plus from "@lucide/svelte/icons/plus";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import Slider from "$lib/components/ui/Slider.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { chordName } from "$lib/chords";
  import { keyboard } from "$lib/keyboard.svelte";
  import { noteName } from "$lib/notes";
  import { pen } from "$lib/pen.svelte";

  const pitches = $derived([...keyboard.held].sort((a, b) => a - b));
  const playing = $derived(chordName(pitches) ?? pitches.map(noteName).join(" "));
</script>

<div class="flex shrink-0 flex-wrap items-center gap-x-4 gap-y-2 text-label" role="group" aria-label={t.melodic.play}>
  <div class="flex items-center" role="group" aria-label={t.melodic.keyboardOctave}>
    <IconButton label={t.melodic.octaveDown} onclick={() => keyboard.moveOctave(-1)}>
      <Minus size={15} />
    </IconButton>
    <span class="min-w-15 text-center whitespace-nowrap">{t.melodic.octave(keyboard.octave)}</span>
    <IconButton label={t.melodic.octaveUp} onclick={() => keyboard.moveOctave(1)}>
      <Plus size={15} />
    </IconButton>
  </div>
  <div class="w-44 min-w-32">
    <Slider
      name={t.melodic.strength}
      label={t.melodic.strengthHint}
      min={1}
      max={127}
      step={1}
      value={keyboard.velocity}
      resetTo={96}
      format={String}
      onslide={async (value) => {
        keyboard.velocity = value;
      }}
    />
  </div>
  <span
    class={["whitespace-nowrap", keyboard.pedal ? "text-violet-bright" : "text-faint"]}
    title={t.melodic.pedalHint}
  >
    {t.melodic.pedal}
  </span>
  <label
    class="flex items-center gap-1.5 whitespace-nowrap"
    title={t.melodic.correctHint}
  >
    <input type="checkbox" class="accent-violet" bind:checked={pen.correct} />
    {t.melodic.correct}
  </label>
  <p class="ml-auto truncate text-body font-semibold" role="status">{playing}</p>
</div>
