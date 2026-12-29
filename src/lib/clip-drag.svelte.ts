import type { DragMode } from "./dragging";

/** Pointers tremble; less than this is a click, not a drag. */
const DRAG_THRESHOLD = 3;

interface Options<Clip> {
  /** Called when the pointer goes down, before knowing if it is a drag. */
  select: () => void;
  canDrag: () => boolean;
  /** How the clip looks after moving some pixels. Alt ignores the magnet. */
  preview: (mode: DragMode, pixels: number, free: boolean) => Clip;
  /** Nearest valid track, counted from the current one. */
  limitRows: (rows: number) => number;
  commit: (mode: DragMode, clip: Clip, rows: number) => Promise<unknown>;
}

interface Drag<Clip> {
  mode: DragMode;
  x: number;
  y: number;
  scrollLeft: number;
  /** Top of each lane. Between two there may be the takes of a track. */
  tops: number[];
  row: number;
  /** What is shown. `null` until the pointer really moves. */
  clip: Clip | null;
  rows: number;
}

type ClipEvent = PointerEvent & { currentTarget: HTMLElement };

/**
 * Follows the pointer while a clip is moved or trimmed. The screen changes at
 * once; Rust only hears about it when the pointer is released.
 */
export class ClipDrag<Clip> {
  private drag = $state.raw<Drag<Clip> | null>(null);
  clip = $derived(this.drag?.clip ?? null);
  rows = $derived(this.drag?.rows ?? 0);
  /** Vertical distance, in pixels, to the track where it would land. */
  offsetY = $derived(this.drag ? distance(this.drag, this.rows) : 0);

  constructor(private options: Options<Clip>) {}

  start(event: ClipEvent, mode: DragMode) {
    if (event.button !== 0) return;
    event.stopPropagation();
    this.options.select();
    if (!this.options.canDrag()) return;

    event.currentTarget.setPointerCapture(event.pointerId);
    const timeline = event.currentTarget.closest(".timeline");
    const lanes = [...(timeline?.querySelectorAll(".lane") ?? [])];
    this.drag = {
      mode,
      x: event.clientX,
      y: event.clientY,
      scrollLeft: scrollLeftOf(event),
      tops: lanes.map((lane) => lane.getBoundingClientRect().top),
      row: lanes.findIndex((lane) => lane.contains(event.currentTarget)),
      clip: null,
      rows: 0,
    };
  }

  move(event: ClipEvent) {
    const drag = this.drag;
    if (!drag) return;
    event.stopPropagation();
    const dx = event.clientX - drag.x + scrollLeftOf(event) - drag.scrollLeft;
    const dy = event.clientY - drag.y;
    if (!drag.clip && Math.hypot(dx, dy) < DRAG_THRESHOLD) return;

    const rows = drag.mode === "move" ? closestRow(drag, dy) : 0;
    this.drag = {
      ...drag,
      clip: this.options.preview(drag.mode, dx, event.altKey),
      rows: this.options.limitRows(rows),
    };
  }

  /** The preview stays on screen until Rust answers, so nothing jumps. */
  async end(event: PointerEvent) {
    event.stopPropagation();
    const finished = this.drag;
    if (finished?.clip) {
      await this.options.commit(finished.mode, finished.clip, finished.rows);
    }
    if (this.drag === finished) this.drag = null;
  }

  cancel() {
    this.drag = null;
  }
}

/** Pixels from the lane of the clip to another one, counted from it. */
function distance({ tops, row }: { tops: number[]; row: number }, rows: number): number {
  return (tops[row + rows] ?? tops[row]) - tops[row];
}

function closestRow(drag: { tops: number[]; row: number }, dy: number): number {
  const rows = drag.tops.map((_, index) => index - drag.row);
  const away = (rows: number) => Math.abs(distance(drag, rows) - dy);
  return rows.reduce((best, next) => (away(next) < away(best) ? next : best), 0);
}

function scrollLeftOf(event: ClipEvent): number {
  return event.currentTarget.closest(".timeline")?.scrollLeft ?? 0;
}

/** Clips only fit in tracks of their own kind. */
export function limitRows(kinds: string[], from: number, rows: number): number {
  const target = Math.max(0, Math.min(kinds.length - 1, from + rows));
  const step = target > from ? -1 : 1;
  let index = target;
  while (index !== from && kinds[index] !== kinds[from]) index += step;
  return index - from;
}
