// Samples are the truth; seconds only exist here, to be read by people.

/** `02:07.350` */
export function formatClock(samples: number, sampleRate: number): string {
  const totalMs = Math.floor((samples * 1000) / sampleRate);
  const minutes = Math.floor(totalMs / 60_000);
  const seconds = Math.floor(totalMs / 1000) % 60;
  return `${pad(minutes, 2)}:${pad(seconds, 2)}.${pad(totalMs % 1000, 3)}`;
}

/** `13,60 s` */
export function formatLength(samples: number, sampleRate: number): string {
  return `${(samples / sampleRate).toFixed(2).replace(".", ",")} s`;
}

export function formatDb(db: number): string {
  const sign = db > 0 ? "+" : db < 0 ? "−" : "";
  return `${sign}${Math.abs(db).toFixed(1).replace(".", ",")} dB`;
}

export function formatPan(pan: number): string {
  if (pan === 0) return "Centro";
  return `${Math.round(Math.abs(pan) * 100)} ${pan < 0 ? "izq." : "der."}`;
}

function pad(value: number, width: number): string {
  return String(value).padStart(width, "0");
}
