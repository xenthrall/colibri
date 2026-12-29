<!-- Text that becomes editable when clicked. Enter accepts, Escape cancels. -->
<script lang="ts">
  interface Props {
    value: string;
    label: string;
    onrename: (name: string) => unknown;
    class?: string;
  }

  let { value, label, onrename, class: className = "" }: Props = $props();

  function onkeydown(event: KeyboardEvent & { currentTarget: HTMLInputElement }) {
    if (event.key === "Escape") event.currentTarget.value = value;
    if (event.key === "Escape" || event.key === "Enter") event.currentTarget.blur();
  }

  function onblur(event: FocusEvent & { currentTarget: HTMLInputElement }) {
    const name = event.currentTarget.value.trim();
    if (name && name !== value) onrename(name);
    else event.currentTarget.value = value;
  }
</script>

<input
  type="text"
  class="w-full min-w-0 truncate rounded-[4px] bg-transparent px-1 hover:bg-hover focus:bg-canvas {className}"
  {value}
  title="{value} (haz clic para cambiar el nombre)"
  aria-label={label}
  maxlength="80"
  spellcheck="false"
  {onkeydown}
  {onblur}
/>
