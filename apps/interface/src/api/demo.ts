// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / api / demo
//  A bad day at reception, worked out by the real engine.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

// Made by `bazus demo lab/demo/story.json …`. The numbers, the reasoning and
// the wording all come from the same Rust code that runs on a PC.
import data from "./demo-data.json";
import type { Source } from "./source";
import type { Ai, Difference, OfficeOverview, Serving, Snapshot } from "./types";

const snapshot = data.snapshot as unknown as Snapshot;
const overview = data.office as unknown as OfficeOverview;

// The setup window works in the demo, but only in this tab's memory. It says
// so on every step, and nothing is sent anywhere.
const wait = (ms = 450) => new Promise((done) => setTimeout(done, ms));
const pretend = {
  done: false,
  joined: null as string | null,
  serving: null as Serving | null,
  preferences: { notifications: true, start_with_windows: true },
  ai: {
    settings: { service: "ollama", address: "http://127.0.0.1:11434", model: "", allow_remote: false },
    has_key: false,
    on: false,
  } as Ai,
};
const fakeLast = () => Date.now() - 4 * 60_000;

export const source: Source = {
  label: "Demo with a made-up PC",
  timeZone: "UTC",
  canTravel: false,
  snapshot: async () => snapshot,
  compare: async () => ({
    here: "Reception",
    there: "Front desk",
    differences: data.compared as Difference[],
  }),
  setup: {
    pretend: true,
    status: async () => ({
      done: pretend.done,
      computer: "RECEPTION",
      addresses: ["reception", "192.168.1.20"],
      joined: pretend.joined,
      serving: pretend.serving && structuredClone(pretend.serving),
    }),
    finish: async () => void (pretend.done = true),
    preferences: async () => ({ ...pretend.preferences }),
    startWithWindows: async (on) => void (pretend.preferences.start_with_windows = on),
    notify: async (on) => void (pretend.preferences.notifications = on),
    ai: async () => structuredClone(pretend.ai),
    saveAi: async (settings, key) => {
      await wait(200);
      if (!settings) {
        pretend.ai = { ...pretend.ai, on: false, has_key: false };
        return;
      }
      if (!settings.model.trim()) throw new Error("Choose a model first.");
      const local = /^https?:\/\/(127\.0\.0\.1|localhost|\[::1\])(:|\/|$)/.test(settings.address);
      if (!local && !settings.allow_remote)
        throw new Error("That address is not on this PC. Allow sending evidence out first.");
      if (!local && !settings.address.startsWith("https://"))
        throw new Error("An address outside this PC must use https.");
      const has_key = key.do === "set" ? key.key.trim() !== "" : key.do === "keep" && pretend.ai.has_key;
      pretend.ai = { settings, has_key, on: true };
    },
    testAi: async (settings) => {
      await wait(900);
      if (!settings.model.trim()) throw new Error("Choose a model first.");
      return `Demo: nothing was sent. On a PC, Bazus asks ${settings.model} one short question here and shows the reply.`;
    },
    joinOffice: async () => {
      await wait();
      pretend.joined = "https://office.example:8443";
      return pretend.joined;
    },
    leaveOffice: async () => void (pretend.joined = null),
    createOffice: async (office) => {
      await wait(1200);
      if (office.password.length < 12) throw new Error("Use at least 12 characters. A short sentence works well.");
      const name = office.names.find((n) => n.trim()) ?? "reception";
      const address = `https://${name.trim()}:${office.port}`;
      pretend.serving = {
        address,
        port: office.port,
        running: true,
        trouble: null,
        people: [office.person.trim()],
        pcs: office.include_this_pc ? [{ name: "RECEPTION", last_seen: fakeLast(), problems: 4 }] : [],
      };
      if (office.include_this_pc) pretend.joined = `https://localhost:${office.port}`;
      return address;
    },
    addPc: async (name) => {
      await wait();
      const serving = pretend.serving!;
      serving.pcs = [...serving.pcs.filter((pc) => pc.name !== name), { name, last_seen: null, problems: 0 }];
      return `${name}.bazusjoin (demo: no file was written)`;
    },
    removePc: async (name) => {
      pretend.serving!.pcs = pretend.serving!.pcs.filter((pc) => pc.name !== name);
    },
    setPerson: async (name, password) => {
      if (password.length < 12) throw new Error("Use at least 12 characters. A short sentence works well.");
      const people = pretend.serving!.people;
      if (!people.includes(name)) people.push(name);
    },
    removePerson: async (name) => {
      const serving = pretend.serving!;
      if (serving.people.length <= 1) throw new Error("Keep at least one person who can sign in.");
      serving.people = serving.people.filter((p) => p !== name);
    },
    restartOffice: async () => {},
  },
  office: {
    me: async () => "Dana",
    signIn: async () => {},
    signOut: async () => {},
    overview: async () => overview,
    pc: async (name) => {
      const shown = overview.findings.filter((f) => f.broken.includes(name)).map((f) => f.id);
      return {
        name,
        last_seen: snapshot.taken_at,
        findings: snapshot.problems.filter((p) => shown.includes(p.id)),
        changes: shown.length > 0 ? snapshot.changes : [],
      };
    },
  },
};
