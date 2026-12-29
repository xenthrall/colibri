// Where the editor and the mixer can be, and how much room they take.
import type { PanelPlace, Settings } from "./types";

/** Both can be seen at once while they are in different places. */
export type PanelName = "editor" | "mixer";

export const PANELS: PanelName[] = ["editor", "mixer"];

/** The arrangement of a new installation. Rust has the same values. */
export const USUAL_PANELS = {
  editorPlace: "bottom",
  mixerPlace: "right",
  panelHeight: 380,
  sidePanelWidth: 440,
} as const satisfies Partial<Settings>;

/** What changes with the place of a panel. `tracks` is always left for them. */
export const PLACES = {
  bottom: { size: "panelHeight", min: 200, tracks: 128 },
  right: { size: "sidePanelWidth", min: 340, tracks: 480 },
} as const satisfies Record<PanelPlace, object>;
