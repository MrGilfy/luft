// Engine status: which engine the settings point to (or which one was found), checked via UCI.

import { analysis } from "./analysis.svelte";
import { ipc, type EngineError, type EngineInfo, type Install } from "./ipc";
import { settings } from "./settings.svelte";

type Status =
  | { state: "idle" }
  | { state: "checking" }
  | { state: "ok"; info: EngineInfo }
  | { state: "error"; error: EngineError };

class EngineStore {
  status = $state<Status>({ state: "idle" });
  /** How Luft is installed: where Stockfish comes from, so the hints say so. */
  install = $state<Install>("linux");
  #run = 0;
  #started = false;

  /** Learns the packaging once (for the hints). */
  start() {
    if (this.#started) return;
    this.#started = true;
    void ipc.appInfo().then((i) => (this.install = i?.install ?? "linux"));
    // So `missing` also knows about a chosen file that does not answer.
    if (this.status.state === "idle") void this.check();
  }

  /** No engine to work with: the background analysis found none, or the chosen or found one
   *  does not answer. Everything that needs an engine says so instead of promising results. */
  get missing(): boolean {
    if (this.status.state === "ok") return false;
    return analysis.status.state === "no-engine" || this.status.state === "error";
  }

  /** Probes the chosen engine, or searches for one when none is chosen. */
  async check() {
    const run = ++this.#run;
    this.status = { state: "checking" };
    let next: Status;
    try {
      const info = await ipc.engineProbe(settings.value.engine.path);
      next = info ? { state: "ok", info } : { state: "idle" };
    } catch (e) {
      next = { state: "error", error: toEngineError(e) };
    }
    if (run === this.#run) this.status = next;
  }

  /** Uses the file the user picked. If it is no UCI engine the previous choice stays and
   *  the error is returned for display. */
  async choose(path: string): Promise<EngineError | null> {
    try {
      const info = await ipc.engineProbe(path);
      if (!info) return null;
      await settings.update((s) => (s.engine.path = info.path));
      this.status = { state: "ok", info };
      return null;
    } catch (e) {
      return toEngineError(e);
    }
  }

  async useAutomatic() {
    await settings.update((s) => (s.engine.path = null));
    await this.check();
  }
}

function toEngineError(e: unknown): EngineError {
  if (e && typeof e === "object" && "kind" in e) return e as EngineError;
  return { kind: "start", detail: String(e) };
}

export const engine = new EngineStore();
