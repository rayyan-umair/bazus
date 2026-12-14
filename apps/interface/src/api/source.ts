// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / api / source
//  What a home must be able to do.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import type {
  Ai,
  AiSettings,
  Answer,
  Comparison,
  Cost,
  Dismissal,
  DismissReason,
  Identity,
  KeyChange,
  Moment,
  NewOffice,
  OfficeOverview,
  PcReport,
  Preferences,
  ProcessLine,
  SetupStatus,
  Snapshot,
  Use,
} from "./types";

export interface Range {
  from: Moment;
  to: Moment;
}

/** Things that only make sense on the PC that is being looked at. */
export interface ThisPc {
  liveProcesses(): Promise<ProcessLine[]>;
  identify(pid: number): Promise<Identity | null>;
  endTask(pids: number[], name: string): Promise<void>;
  watch(finding: string, headline: string): Promise<void>;
  stopWatching(finding: string): Promise<void>;
  dismiss(finding: string, headline: string, reason: DismissReason): Promise<void>;
  dismissed(): Promise<Dismissal[]>;
  bringBack(finding: string): Promise<void>;
  /** Replaces user names, addresses and the like. */
  hideNames(text: string): Promise<string>;
  /** Asks where to save. Resolves to null when the person cancels. */
  saveCase(note: string): Promise<string | null>;
  openCase(): Promise<boolean>;
  closeCase(): Promise<void>;
  ask(finding: string, question: string): Promise<Answer>;
  preferences(): Promise<Preferences>;
  startWithWindows(on: boolean): Promise<void>;
  notify(on: boolean): Promise<void>;
  ownCost(): Promise<Cost>;
  /** Calls back when the recorder has news. Returns a way to stop. */
  onNews(callback: () => void): () => void;
}

/**
 * Everything the setup window can set. Each part is also in Settings, and
 * each has a command line twin for people who prefer scripts.
 */
export interface Setup {
  /** Nothing is saved or sent. The demo says so on every step. */
  pretend: boolean;
  status(): Promise<SetupStatus>;
  finish(how: Use): Promise<void>;
  preferences(): Promise<Pick<Preferences, "notifications" | "start_with_windows">>;
  startWithWindows(on: boolean): Promise<void>;
  notify(on: boolean): Promise<void>;
  ai(): Promise<Ai>;
  /** `null` switches asking off and forgets the key. */
  saveAi(settings: AiSettings | null, key: KeyChange): Promise<void>;
  /** Asks the model one tiny question. Resolves to a sentence about it. */
  testAi(settings: AiSettings, key: KeyChange): Promise<string>;
  /** Asks for a join file and connects. Null when the person cancels. */
  joinOffice(): Promise<string | null>;
  leaveOffice(): Promise<void>;
  /** Resolves to the address PCs will use. */
  createOffice(office: NewOffice): Promise<string>;
  /** Asks where to save the PC's join file. Null when cancelled. */
  addPc(name: string): Promise<string | null>;
  removePc(name: string): Promise<void>;
  setPerson(name: string, password: string): Promise<void>;
  removePerson(name: string): Promise<void>;
  restartOffice(): Promise<void>;
}

export interface Office {
  me(): Promise<string | null>;
  signIn(name: string, password: string): Promise<void>;
  signOut(): Promise<void>;
  overview(): Promise<OfficeOverview>;
  pc(name: string): Promise<PcReport>;
}

/**
 * Where the data comes from. A home leaves out what it cannot do, and the
 * screens leave out the matching buttons. No screen ever asks "am I the demo?".
 */
export interface Source {
  /** Shown in the corner, so nobody mistakes a story for their own PC. */
  label: string | null;
  /** The zone to show times in. The demo's story happens in UTC. */
  timeZone?: string;
  snapshot?(range?: Range): Promise<Snapshot>;
  /** False when only the opening stretch of the timeline exists. */
  canTravel: boolean;
  /** Asks for a case file and compares with it. Null when cancelled. */
  compare?(): Promise<Comparison | null>;
  thisPc?: ThisPc;
  office?: Office;
  setup?: Setup;
}
