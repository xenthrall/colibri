import { studio } from "./studio.svelte";

export const SHORTCUTS: [keys: string, action: string][] = [
  ["Espacio", "Reproducir o pausar"],
  ["R", "Grabar o terminar"],
  ["Inicio", "Ir al inicio"],
  ["S", "Dividir en el cursor"],
  ["Supr", "Eliminar el clip"],
  ["Ctrl + D", "Duplicar el clip"],
  ["Ctrl + Z", "Deshacer"],
  ["Ctrl + Mayús + Z", "Rehacer"],
  ["Ctrl + S", "Guardar"],
  ["Ctrl + rueda", "Acercar o alejar"],
  ["Alt al arrastrar", "Ignorar la cuadrícula"],
  ["Esc", "Quitar la selección"],
];

export function handleShortcut(event: KeyboardEvent) {
  if (event.altKey || isTyping(event.target)) return;
  const action = actionFor(event);
  if (!action) return;
  // Also avoids that Space presses the last button that was clicked.
  event.preventDefault();
  if (!event.repeat || event.ctrlKey) action();
}

function actionFor(event: KeyboardEvent): (() => unknown) | null {
  const key = event.key.toLowerCase();
  const control = event.ctrlKey || event.metaKey;

  if (key === "escape") return () => (studio.selectedClipId = null);
  if (!studio.project) return null;
  if (control) {
    switch (key) {
      case "z":
        return event.shiftKey ? studio.redo : studio.undo;
      case "y":
        return studio.redo;
      case "s":
        return studio.save;
      case "d":
        return studio.duplicateSelected;
    }
    return null;
  }
  switch (key) {
    case " ":
      return studio.togglePlay;
    case "r":
      return studio.record;
    case "s":
      return studio.splitSelected;
    case "home":
      return () => studio.seek(0);
    case "delete":
    case "backspace":
      return studio.deleteSelected;
  }
  return null;
}

function isTyping(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target instanceof HTMLInputElement) return !["range", "checkbox"].includes(target.type);
  return target.isContentEditable || target.matches("textarea, select");
}
