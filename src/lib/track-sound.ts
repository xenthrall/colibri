// What changes the sound of a track, in the order in which it goes through.
import { t } from "./i18n/index.svelte";
import type { Track } from "./types";

export type Stage = "cleaning" | "tuning" | "voice" | "choir" | "equalizer" | "compressor";
type Send = "echo" | "reverb";

interface Active<Id> {
  id: Id;
  name: string;
  on: boolean;
}

export const sectionId = (stage: Stage) => `sound-${stage}`;

export function stagesOf({ content, effects }: Track): Active<Stage>[] {
  const ofVoice: Active<Stage>[] =
    content.type === "audio"
      ? [
          { id: "cleaning", name: t.mixer.stages.cleaning, on: content.cleaning.enabled },
          { id: "tuning", name: t.mixer.stages.tuning, on: content.tuning.enabled },
          { id: "voice", name: t.mixer.stages.voice, on: content.voice.enabled },
          { id: "choir", name: t.mixer.stages.choir, on: content.choir.enabled },
        ]
      : [];
  return [
    ...ofVoice,
    { id: "equalizer", name: t.mixer.stages.equalizer, on: effects.equalizer.enabled },
    { id: "compressor", name: t.mixer.stages.compressor, on: effects.compressor.enabled },
  ];
}

export const sendsOf = ({ effects }: Track): Active<Send>[] => [
  { id: "echo", name: t.mixer.stages.echo, on: effects.echo > 0 },
  { id: "reverb", name: t.mixer.stages.reverb, on: effects.reverb > 0 },
];

/** The names of everything that is on. */
export const activeIn = (track: Track): string[] =>
  [...stagesOf(track), ...sendsOf(track)].filter(({ on }) => on).map(({ name }) => name);

/** The starting point that is exactly like the current settings, if any. */
export function chosenIn<Name extends string, Settings>(
  presets: Record<Name, Settings> | undefined,
  current: Settings,
): Name | null {
  const names = Object.keys(presets ?? {}) as Name[];
  // They come from the same types of Rust, so their fields have one order.
  const text = JSON.stringify(current);
  return names.find((name) => JSON.stringify(presets?.[name]) === text) ?? null;
}
