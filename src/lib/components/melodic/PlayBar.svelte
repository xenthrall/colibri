<!-- What is needed while the keys of the computer play the instrument. -->
<script lang="ts">
  import Minus from "@lucide/svelte/icons/minus";
  import Plus from "@lucide/svelte/icons/plus";
  import IconButton from "$lib/components/ui/IconButton.svelte";
  import Slider from "$lib/components/ui/Slider.svelte";
  import { chordName } from "$lib/chords";
  import { keyboard } from "$lib/keyboard.svelte";
  import { noteName } from "$lib/notes";
  import { pen } from "$lib/pen.svelte";

  const pitches = $derived([...keyboard.held].sort((a, b) => a - b));
  const playing = $derived(chordName(pitches) ?? pitches.map(noteName).join(" "));
</script>

<div class="flex shrink-0 items-center gap-4 text-label" role="group" aria-label="Tocar">
  <div class="flex items-center" role="group" aria-label="Octava del teclado">
    <IconButton label="Bajar una octava (Z)" onclick={() => keyboard.moveOctave(-1)}>
      <Minus size={15} />
    </IconButton>
    <span class="min-w-15 text-center whitespace-nowrap">Octava {keyboard.octave}</span>
    <IconButton label="Subir una octava (X)" onclick={() => keyboard.moveOctave(1)}>
      <Plus size={15} />
    </IconButton>
  </div>
  <div class="w-32 min-w-20">
    <Slider
      label="Fuerza con la que tocan las letras (C y V)"
      min={1}
      max={127}
      step={1}
      value={keyboard.velocity}
      resetTo={96}
      format={(value) => `Fuerza ${value}`}
      onslide={async (value) => {
        keyboard.velocity = value;
      }}
    />
  </div>
  <span
    class={["whitespace-nowrap", keyboard.pedal ? "text-violet-bright" : "text-faint"]}
    title="Mientras presionas B, las notas siguen sonando al soltarlas"
  >
    Pedal (B)
  </span>
  <label
    class="flex items-center gap-1.5 whitespace-nowrap"
    title="Al grabar con R, cada nota se mueve a la línea más cercana de la cuadrícula"
  >
    <input type="checkbox" class="accent-violet" bind:checked={pen.correct} />
    Cuadrar lo que grabe
  </label>
  <p class="ml-auto truncate text-body font-semibold" role="status">{playing}</p>
</div>
