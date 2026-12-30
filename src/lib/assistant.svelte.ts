// What the assistant is doing. The base or the change that it writes waits in
// Rust until it is added; here is only what can be seen of it.
import * as api from "./api";
import { studio } from "./studio.svelte";
import type { Base, Care, Change, Progress, ProviderState } from "./types";

export type Task = "create" | "change";

type Written = { task: "create"; base: Base } | { task: "change"; change: Change };

class Assistant {
  open = $state(false);
  requests = $state<Record<Task, string>>({ create: "", change: "" });
  private chosenTask = $state<Task>("change");
  private chosenTrack = $state<number | null>(null);
  care = $state<Care>("quick");

  /** Unknown until the keyring answers. */
  providers = $state.raw<ProviderState[] | null>(null);
  progress = $state.raw<Progress | null>(null);
  seconds = $state(0);
  written = $state.raw<Written | null>(null);
  private added = $state(false);
  /** Whether what waits was already played in the song. */
  heard = $state(false);

  /** In an empty song there is nothing to change. */
  canChange = $derived(
    studio.project?.tracks.some(({ content }) => content.clips.length > 0) ?? false,
  );
  task = $derived<Task>(this.canChange ? this.chosenTask : "create");
  /** The only track that can change, or `null` for all the song. */
  track = $derived(
    studio.project?.tracks.find(({ id }) => id === this.chosenTrack)?.id ?? null,
  );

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
    if (!this.written) return "asking";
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

  choose = (task: Task) => (this.chosenTask = task);
  limitTo = (track: number | null) => (this.chosenTrack = track);

  ask = async () => {
    const { task, track, care } = this;
    const request = this.requests[task].trim();
    if (!request || this.progress) return;
    const start = performance.now();
    this.seconds = 0;
    this.progress = { stage: "composing" };
    // What is already in the song stays: the new request begins there.
    if (this.added) await this.forget();
    const clock = setInterval(() => {
      this.seconds = Math.floor((performance.now() - start) / 1000);
    }, 1000);
    const follow = (progress: Progress) => {
      this.progress = progress;
    };
    try {
      if (task === "create") {
        const base = await api.composeBase(request, care, follow);
        if (base) this.receive({ task, base });
      } else {
        const change = await api.changeSong(request, care, track, follow);
        if (change) this.receive({ task, change });
      }
    } catch (error) {
      studio.fail(error);
    }
    clearInterval(clock);
    this.progress = null;
  };

  private receive(written: Written) {
    this.written = written;
    this.added = false;
    this.heard = false;
    this.open = true;
  }

  cancel = () => api.cancelBase();

  /** Puts it in the song. What is playing goes on. */
  add = async () => {
    if (this.stage === "added") return true;
    this.added = await studio.addBase();
    return this.added;
  };

  /** Puts it in the song and plays it from where it begins. */
  listen = async () => {
    const { written } = this;
    if (!written || !(await this.add())) return;
    this.heard = true;
    studio.seek(written.task === "change" ? written.change.from : 0);
    if (studio.transport !== "playing") await studio.togglePlay();
  };

  /** Leaves the song as it was, without forgetting it. */
  remove = async () => {
    if (this.stage !== "added") return true;
    if (!(await studio.removeBase())) return false;
    this.added = false;
    return true;
  };

  keep = async () => {
    if (await this.add()) await this.forget();
  };

  discard = async () => {
    if (await this.remove()) await this.forget();
  };

  private forget() {
    this.written = null;
    this.added = false;
    return studio.forgetBase();
  }
}

export const assistant = new Assistant();
