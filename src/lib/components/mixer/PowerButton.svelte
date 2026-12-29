<script lang="ts">
  import Power from "@lucide/svelte/icons/power";
  import ToggleButton from "$lib/components/ui/ToggleButton.svelte";

  /** `name` with its article: "el compresor". */
  let { name, on, onclick }: { name: string; on: boolean; onclick: () => unknown } = $props();
</script>

<ToggleButton label={`${on ? "Apagar" : "Encender"} ${name}`} pressed={on} {onclick}>
  <Power size={15} />
</ToggleButton>
