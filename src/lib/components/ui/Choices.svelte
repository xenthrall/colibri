<!-- A few options in sight, of which one can be chosen. -->
<script lang="ts" generics="Option extends string">
  interface Props {
    label: string;
    options: Record<Option, string>;
    /** `null` if it is none of them. Without it, they are only actions. */
    chosen?: Option | null;
    hint: (name: string, option: Option) => string;
    onchoose: (option: Option) => unknown;
  }

  let { label, options, chosen, hint, onchoose }: Props = $props();

  const list = $derived(Object.entries(options) as [Option, string][]);
</script>

<div class="flex flex-wrap gap-1.5" role="group" aria-label={label}>
  {#each list as [option, name] (option)}
    <button
      type="button"
      class={[
        "h-7 rounded-control px-2.5 text-label font-semibold transition-colors",
        option === chosen
          ? "bg-violet text-on-violet"
          : "bg-raised text-muted hover:bg-hover hover:text-ink",
      ]}
      title={hint(name, option)}
      aria-pressed={chosen === undefined ? undefined : option === chosen}
      onclick={() => onchoose(option)}>{name}</button
    >
  {/each}
</div>
