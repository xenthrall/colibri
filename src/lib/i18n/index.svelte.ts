// The language of the interface. `t` has its phrases: `t.shell.save`.
//
// Reading `t` inside a component follows the language, so everything changes
// at once. For that reason it is never kept in a constant outside of one.
import { en } from "./en";
import { es, type Texts } from "./es";
import type { Settings } from "../types";

const LANGUAGES = { es, en };
type Spoken = keyof typeof LANGUAGES;

const SOLFEGE = ["Do", "Do♯", "Re", "Re♯", "Mi", "Fa", "Fa♯", "Sol", "Sol♯", "La", "La♯", "Si"];
const LETTERS = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];

/** The first one of the system that Colibrí speaks, or English. */
function systemLanguage(): Spoken {
  const known = navigator.languages.map((tag) => tag.slice(0, 2).toLowerCase());
  return known.find((code): code is Spoken => code in LANGUAGES) ?? "en";
}

class CurrentLanguage {
  private chosen = $state<Settings["language"]>("system");
  private noteNames = $state<Settings["noteNames"]>("language");

  current = $derived<Spoken>(this.chosen === "system" ? systemLanguage() : this.chosen);
  texts = $derived<Texts>(LANGUAGES[this.current]);
  usesLetters = $derived(
    this.noteNames === "language" ? this.current === "en" : this.noteNames === "letters",
  );
  /** From C up. */
  notes = $derived(this.usesLetters ? LETTERS : SOLFEGE);

  follow(settings: Settings) {
    this.chosen = settings.language;
    this.noteNames = settings.noteNames;
  }
}

export const language = new CurrentLanguage();

export const t = new Proxy(es, {
  get: (_, section) => Reflect.get(language.texts, section),
});

/** The options of a list, with their names. */
export const entriesOf = <Option extends string>(names: Record<Option, string>) =>
  Object.entries(names) as [Option, string][];
