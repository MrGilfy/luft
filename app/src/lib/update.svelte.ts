// The update hint, Windows only: a few seconds after the start Luft asks the backend whether a
// newer release is out (the backend asks GitHub at most once a day, only after the user agreed,
// and never in the Flatpak or a Linux package). The hint links to the release page; closing it hides that version.

import { engine } from "./engine.svelte";
import { ipc, type UpdateInfo } from "./ipc";
import { settings } from "./settings.svelte";

/** Not during the start itself: the first screen and the sync come first. */
export const START_DELAY_MS = 5000;

class UpdateStore {
  /** The newer release the last check found. */
  info = $state<UpdateInfo | null>(null);
  #started = false;

  start() {
    if (this.#started) return;
    this.#started = true;
    setTimeout(() => void this.check(), START_DELAY_MS);
  }

  /** Asks again (at most once a day, the backend decides); errors leave no hint. */
  async check() {
    try {
      this.info = await ipc.updateCheck();
    } catch {
      this.info = null;
    }
  }

  /** The newer release, while this installation checks for updates. */
  get available(): UpdateInfo | null {
    return engine.install === "windows" && settings.value.updates.check === true ? this.info : null;
  }

  /** The sidebar's hint: the newer release unless its hint was closed. */
  get hint(): UpdateInfo | null {
    const info = this.available;
    return info && info.version !== settings.value.updates.dismissed ? info : null;
  }

  /** The answer to the welcome screen's question, or the switch in Settings. */
  async consent(on: boolean) {
    await settings.update((s) => (s.updates.check = on));
    if (on) await this.check();
  }

  dismiss() {
    const version = this.info?.version;
    if (version) void settings.update((s) => (s.updates.dismissed = version));
  }

  open() {
    if (this.info) void ipc.updateOpen(this.info.version);
  }
}

export const update = new UpdateStore();
