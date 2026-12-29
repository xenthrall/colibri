<script lang="ts">
  import NoteGrid from "$lib/components/piano/NoteGrid.svelte";
  import NoteTools from "$lib/components/piano/NoteTools.svelte";
  import { NoteEditor } from "$lib/note-editor.svelte";
  import type { Pattern, Project, Track } from "$lib/types";

  interface Props {
    track: Track;
    pattern: Pattern;
    project: Project;
  }

  let { track, pattern, project }: Props = $props();

  const editor = new NoteEditor(() => ({ track, pattern, project }));
</script>

<div class="flex min-h-0 flex-1 flex-col gap-2">
  <div class="flex shrink-0 items-center gap-1">
    <NoteTools {editor} songKey={project.key} />
  </div>
  <NoteGrid {editor} tempo={project.tempo} songKey={project.key} />
</div>
