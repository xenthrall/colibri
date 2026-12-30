// What the assistant is doing. The base that it writes waits in Rust until it is
// added; here is only what can be seen of it.
import * as api from "./api";
import { studio } from "./studio.svelte";
import type { Base, Care, Progress, ProviderState } from "./types";

class Assistant {
  open = $state(false);
  request = $state("");
  care = $state<Care>("quick");

  /** Unknown until the keyring answers. */
  providers = $state.raw<ProviderState[] | null>(null);
  progress = $state.raw<Progress | null>(null);
  seconds = $state(0);
  base = $state.raw<Base | null>(null);
  private added = $state(false);

  /** The provider that the user chose, and what is known of it. */
  provider = $derived(
    this.providers?.find(({ provider }) => provider === studio.settings?.assistantProvider),
  );
  model = $derived(
    this.provider &&
      (studio.settings?.assistantModels[this.provider.provider] ?? this.provider.models[0]),
  );

  /** Once added, it can be taken away until something else changes. After that
   *  it is a part of the song like any other. */
  stage = $derived.by((): "asking" | "working" | "ready" | "added" => {
    if (this.progress) return "working";
    if (!this.base) return "asking";
    if (studio.baseAdded) return "added";
    return this.added ? "asking" : "ready";
  });

  toggle = () => {
    this.open = !this.open;
    if (this.open) void this.load();
  };

  async load() {
    try {
      this.providers = await api.assistantProviders();
    } catch (error) {
      studio.fail(error);
    }
  }

  /** Returns whether it was saved. An empty key takes away the one there was. */
  async saveKey(provider: ProviderState["provider"], key: string): Promise<boolean> {
    try {
      await api.saveAssistantKey(provider, key);
      await this.load();
      return true;
    } catch (error) {
      studio.fail(error);
      return false;
    }
  }

  compose = async () => {
    const request = this.request.trim();
    if (!request || this.progress) return;
    const start = performance.now();
    this.seconds = 0;
    this.progress = { stage: "composing" };
    const clock = setInterval(() => {
      this.seconds = Math.floor((performance.now() - start) / 1000);
    }, 1000);
    try {
      const base = await api.composeBase(request, this.care, (progress) => {
        this.progress = progress;
      });
      if (base) {
        this.base = base;
        this.added = false;
        this.open = true;
      }
    } catch (error) {
      studio.fail(error);
    }
    clearInterval(clock);
    this.progress = null;
  };

  cancel = () => api.cancelBase();

  /** Adds it to the song and plays it from the beginning. */
  add = async () => {
    if (!(await studio.addBase())) return;
    this.added = true;
    studio.seek(0);
    if (studio.transport !== "playing") await studio.togglePlay();
  };

  remove = async () => {
    if (await studio.removeBase()) this.added = false;
  };

  forget = () => {
    this.base = null;
    return api.forgetBase();
  };
}

export const assistant = new Assistant();
