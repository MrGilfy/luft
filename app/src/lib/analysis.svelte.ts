// Status of the background analysis, shared by the status bar and the review.

import { ipc, type AnalysisStatus } from "./ipc";

class AnalysisStore {
  status = $state<AnalysisStatus>({ state: "", game_id: null, done: 0, total: 0, queued: 0, held: false, error: null, remaining_s: null });
  private started = false;

  start() {
    if (this.started) return;
    this.started = true;
    void ipc.onAnalysisStatus((s) => (this.status = s));
    void ipc.analysisStatus().then((s) => {
      if (s) this.status = s;
    });
  }
}

export const analysis = new AnalysisStore();
