// Their list for the user is in `i18n`, in `shortcuts`.
import { keyboard } from "./keyboard.svelte";
import { studio } from "./studio.svelte";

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
    case "f":
      return () => studio.toggleFull();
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
