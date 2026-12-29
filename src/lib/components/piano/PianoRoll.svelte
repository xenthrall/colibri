<script lang="ts">
  import NoteGrid from "$lib/components/piano/NoteGrid.svelte";
  import NoteTools from "$lib/components/piano/NoteTools.svelte";
  import { NoteEditor } from "$lib/note-editor.svelte";
  import { studio } from "$lib/studio.svelte";
  import type { Pattern, Project, Track } from "$lib/types";

  interface Props {
    track: Track;
    pattern: Pattern;
    project: Project;
  }

  let { track, pattern, project }: Props = $props();

  const recorded = $derived(studio.played?.pattern === pattern.id ? studio.played.notes : []);

  const editor = new NoteEditor(() => ({ track, pattern, project }));
</script>

<div class="flex min-h-0 flex-1 flex-col gap-2">
  <div class="flex shrink-0 flex-wrap items-center gap-x-1 gap-y-2">
    <NoteTools {editor} songKey={project.key} />
  </div>
  <NoteGrid {editor} {recorded} tempo={project.tempo} songKey={project.key} />
</div>
