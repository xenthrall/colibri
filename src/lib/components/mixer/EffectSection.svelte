<!-- One of the things that change the sound of a track. While it is off, only
     its name and its starting points are in sight. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import Switch from "$lib/components/ui/Switch.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { sectionId, type Stage } from "$lib/track-sound";

  interface Props {
    stage: Stage;
    title: string;
    /** `title` with its article: "el compresor". */
    name: string;
    on: boolean;
    ontoggle: () => unknown;
    /** At the right of the title. */
    aside?: Snippet;
    starts?: Snippet;
    children: Snippet;
    class?: string;
  }

  let { stage, title, name, on, ontoggle, aside, starts, children, class: extra }: Props = $props();
</script>

<section
  id={sectionId(stage)}
  class={["flex flex-col gap-1.5", on && extra]}
  aria-label={title}
>
  <div class="flex min-h-7 items-center gap-2">
    <Switch label={on ? t.mixer.turnOff(name) : t.mixer.turnOn(name)} {on} onclick={ontoggle} />
    <h3 class={["font-semibold", { "text-muted": !on }]}>{title}</h3>
    <div class="ml-auto flex min-w-0 items-center">{@render aside?.()}</div>
  </div>
  {@render starts?.()}
  {#if on}{@render children()}{/if}
</section>
