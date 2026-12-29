import type { DrumPreset, DrumSound, ExamplePattern } from "./types";

/** From top to bottom, as they are usually drawn: cymbals above, kick below. */
export const DRUM_SOUNDS: { sound: DrumSound; name: string; pitch: number }[] = [
  { sound: "crash", name: "Platillo de choque", pitch: 49 },
  { sound: "ride", name: "Platillo de ritmo", pitch: 51 },
  { sound: "openHat", name: "Platillo abierto", pitch: 46 },
  { sound: "closedHat", name: "Platillo cerrado", pitch: 42 },
  { sound: "highTom", name: "Tom agudo", pitch: 50 },
  { sound: "midTom", name: "Tom medio", pitch: 47 },
  { sound: "lowTom", name: "Tom grave", pitch: 43 },
  { sound: "clap", name: "Palmas", pitch: 39 },
  { sound: "rim", name: "Aro", pitch: 37 },
  { sound: "snare", name: "Caja", pitch: 38 },
  { sound: "kick", name: "Bombo", pitch: 36 },
];

export const DRUM_PRESETS: Record<DrumPreset, string> = {
  electronic: "Electrónica",
  acoustic: "Acústica",
  rock: "Rock",
  jazz: "Jazz",
};

/** Who recorded each kit. Some licenses require it to be in sight. */
export const DRUM_CREDITS: Record<DrumPreset, string> = {
  electronic: "Sonidos hechos con fórmulas.",
  acoustic: "Grabaciones: DRSKit, de Lars Muldjord y Bent Bisballe Nyeng, DrumGizmo (CC BY 4.0), adaptadas.",
  rock: "Grabaciones: MuldjordKit, de Lars Muldjord, y aro de DRSKit, DrumGizmo (CC BY 4.0), adaptadas.",
  jazz: "Grabaciones: Virtuosity Drums, de Versilian Studios (CC0), adaptadas.",
};

/** Patterns to start from. */
export const RHYTHMS: Partial<Record<ExamplePattern, string>> = {
  pop: "Pop",
  ballad: "Balada",
  hipHop: "Hip hop",
  rock: "Rock",
  funk: "Funk",
  rimBallad: "Balada con aro",
  jazz: "Jazz",
  tomFill: "Redoble de toms",
};
