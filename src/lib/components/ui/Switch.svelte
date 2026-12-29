<!-- On or off, visible from afar. -->
<script lang="ts">
  interface Props {
    label: string;
    on: boolean;
    disabled?: boolean;
    onclick: () => unknown;
  }

  let { label, on, disabled = false, onclick }: Props = $props();
</script>

<button
  type="button"
  role="switch"
  class={[
    "h-4.5 w-8 shrink-0 rounded-full p-0.5 transition-colors duration-(--duration-quick) disabled:pointer-events-none disabled:opacity-45",
    on ? "bg-violet" : "bg-control",
  ]}
  title={label}
  aria-label={label}
  aria-checked={on}
  {disabled}
  {onclick}
>
  <span
    class={[
      "block size-3.5 rounded-full transition-transform duration-(--duration-quick)",
      on ? "translate-x-3.5 bg-on-violet" : "bg-panel",
    ]}
  ></span>
</button>
