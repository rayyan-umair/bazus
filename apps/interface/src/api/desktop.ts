// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / api / desktop
//  Talks to the program around this page.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Source } from "./source";

// Rust answers with a plain sentence when something fails. Wrap it, so that
// every screen can treat every home the same way.
async function call<T>(command: string, input?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, input);
  } catch (problem) {
    throw new Error(String(problem));
  }
}

export const source: Source = {
  label: null,
  canTravel: true,
  compare: () => call("compare"),
  snapshot: (range) => call("snapshot", { range: range ? [range.from, range.to] : null }),
  thisPc: {
    liveProcesses: () => call("live_processes"),
    identify: (pid) => call("identify", { pid }),
    endTask: (pids, name) => call("end_task", { pids, name }),
    watch: (finding, headline) => call("watch", { finding, headline }),
    stopWatching: (finding) => call("stop_watching", { finding }),
    dismiss: (finding, headline, reason) => call("dismiss", { finding, headline, reason }),
    dismissed: () => call("dismissed"),
    bringBack: (finding) => call("bring_back", { finding }),
    hideNames: (text) => call("hide_names", { text }),
    saveCase: (note) => call("save_case", { note }),
    openCase: () => call("open_case"),
    closeCase: () => call("close_case"),
    ask: (finding, question) => call("ask", { finding, question }),
    preferences: () => call("preferences"),
    startWithWindows: (on) => call("start_with_windows", { on }),
    notify: (on) => call("notify", { on }),
    ownCost: () => call("own_cost"),
    onNews: (callback) => {
      const stop = listen("news", callback);
      return () => void stop.then((end) => end());
    },
  },
  setup: {
    pretend: false,
    status: () => call("setup_status"),
    finish: (how) => call("finish_setup", { how }),
    preferences: () => call("preferences"),
    startWithWindows: (on) => call("start_with_windows", { on }),
    notify: (on) => call("notify", { on }),
    ai: () => call("ai_settings"),
    saveAi: (settings, key) => call("save_ai_settings", { settings, key }),
    testAi: (settings, key) => call("test_ai", { settings, key }),
    joinOffice: () => call("join_office"),
    leaveOffice: () => call("leave_office"),
    createOffice: (office) => call("create_office_here", { office }),
    addPc: (name) => call("office_add_pc", { name }),
    removePc: (name) => call("office_remove_pc", { name }),
    setPerson: (name, password) => call("office_set_person", { name, password }),
    removePerson: (name) => call("office_remove_person", { name }),
    restartOffice: () => call("office_restart"),
  },
};
