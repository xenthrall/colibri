import { MediaQuery } from "svelte/reactivity";
import { studio } from "./studio.svelte";

/** The theme that is being seen, after asking the system if that was chosen. */
class CurrentTheme {
  private systemIsDark = new MediaQuery("(prefers-color-scheme: dark)", true);

  current = $derived.by((): "light" | "dark" => {
    const chosen = studio.settings?.theme;
    // Until the settings arrive, what Rust left when it opened the window.
    if (!chosen) return document.documentElement.dataset.theme === "light" ? "light" : "dark";
    if (chosen !== "system") return chosen;
    return this.systemIsDark.current ? "dark" : "light";
  });
}

export const theme = new CurrentTheme();
