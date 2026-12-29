import { keyboard } from "./keyboard.svelte";
import { studio } from "./studio.svelte";

export const SHORTCUTS: [keys: string, action: string][] = [
  ["Espacio", "Reproducir o pausar"],
  ["Mayús + Espacio", "Escuchar solo el patrón"],
  ["R", "Grabar o terminar"],
  ["L", "Activar o quitar el bucle"],
  ["M", "Metrónomo"],
  ["T", "Marcar el tempo (varias veces)"],
  ["E", "Mostrar u ocultar el editor"],
  ["P", "Tocar con el teclado"],
  ["X", "Mostrar u ocultar el mezclador"],
  ["Inicio", "Ir al inicio"],
  ["S", "Dividir en el cursor"],
  ["Clic derecho", "Opciones del clip"],
  ["Supr", "Eliminar el clip"],
  ["Ctrl + D", "Duplicar el clip"],
  ["Ctrl + Z", "Deshacer"],
  ["Ctrl + Mayús + Z", "Rehacer"],
  ["Ctrl + S", "Guardar"],
  ["Ctrl + rueda", "Acercar o alejar"],
  ["Alt al arrastrar", "Ignorar la cuadrícula"],
  ["Ctrl + ,", "Configuración"],
  ["Esc", "Quitar la selección"],
];

/** Only while the piano roll has the focus. `NoteGrid.svelte` handles them. */
export const NOTE_SHORTCUTS: [keys: string, action: string][] = [
  ["Entrar", "Escribir una nota y avanzar"],
  ["Flechas", "Mover el cursor o la selección"],
  ["Mayús + ↑ ↓", "Mover una octava"],
  ["Mayús + ← →", "Acortar o alargar"],
  ["+ y −", "Más o menos intensidad"],
  ["Clic derecho o Supr", "Borrar"],
  ["Mayús + arrastrar", "Seleccionar varias"],
  ["Ctrl + A", "Seleccionar todas"],
  ["Ctrl + C, X, V", "Copiar, cortar y pegar"],
];

/** Only while «Tocar» is on. `keyboard.svelte.ts` handles them. */
export const KEYBOARD_SHORTCUTS: [keys: string, action: string][] = [
  ["A S D F G H J K L", "Teclas blancas, desde Do"],
  ["W E · T Y U · O", "Teclas negras"],
  ["Z y X", "Bajar o subir una octava"],
  ["C y V", "Tocar más suave o más fuerte"],
  ["B", "Pedal, mientras se mantiene"],
  ["R", "Grabar lo que tocas en el patrón"],
  ["P o Esc", "Dejar de tocar"],
];

export function handleShortcut(event: KeyboardEvent) {
  if ((event.ctrlKey || event.metaKey) && event.key === ",") {
    event.preventDefault();
    keyboard.releaseAll();
    studio.settingsOpen = true;
    return;
  }
  // What is behind the settings waits.
  if (studio.settingsOpen || event.altKey || isTyping(event.target)) return;
  if (keyboard.handleDown(event)) return;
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
      return event.shiftKey ? studio.togglePattern : studio.togglePlay;
    case "l":
      return studio.toggleLoop;
    case "m":
      return () => studio.changeSettings({ metronome: !studio.settings?.metronome });
    case "t":
      return () => studio.tapTempo(event.timeStamp);
    case "e":
      return studio.toggleEditor;
    case "p":
      return keyboard.toggle;
    case "x":
      return studio.toggleMixer;
    case "r":
      return keyboard.record;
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
