// Limits of the effects. The limits mirror `model/effects.rs`.
import { proportional } from "./units";

/** Where a frequency goes in the drawing of the equalizer. */
export const audible = proportional(20, 20_000);
export const MAX_LOW_CUT = 1000;
export const MAX_BAND_DB = 15;
