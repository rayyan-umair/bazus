// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / api / types
//  The same shapes as crates/model and crates/view, seen from this side.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

/** Milliseconds since 1970, UTC. */
export type Moment = number;

export type Confidence = "unknown" | "possible" | "likely";
export type Role = "cause" | "effect" | "context";
export type ChangeKind = "driver" | "windows_update" | "app" | "service" | "startup" | "setting";

export interface Evidence {
  at: Moment;
  what: string;
  source: string;
  role: Role;
}

export interface Finding {
  id: string;
  rule: string;
  kind: "problem" | "warning";
  subject: string;
  headline: string;
  cause: string;
  confidence: Confidence;
  why: string;
  next_step: string;
  first_at: Moment;
  last_at: Moment;
  count: number;
  culprit?: string;
  evidence: Evidence[];
}

export interface WindowsEvent {
  at: Moment;
  source: string;
  code: number;
  channel?: string;
  level: "critical" | "error" | "warning" | "info";
  message?: string;
  fields?: Record<string, string>;
}

export interface EventLine {
  kind: "problem" | "change" | "normal";
  title: string;
  means: string;
  matters: string;
  count: number;
  first_at: Moment;
  last_at: Moment;
  near: Evidence[];
  original: WindowsEvent;
}

export interface Change {
  at: Moment;
  not_before?: Moment;
  kind: ChangeKind;
  subject: string;
  before?: string;
  after?: string;
}

export interface ChangeLine extends Change {
  blamed_for: string | null;
}

export interface Point {
  at: Moment;
  cpu: number;
  memory: number;
  disk: number;
}

export interface Track {
  name: string;
  spans: [Moment, Moment][];
  marks: { at: Moment; what: string }[];
}

export interface Timeline {
  from: Moment;
  to: Moment;
  points: Point[];
  tracks: Track[];
}

export interface ProcessLine {
  title: string;
  name: string;
  what: string | null;
  pids: number[];
  cpu: number;
  memory_mb: number;
  io_mb_s: number;
  handles: number;
  started_by: string[];
  worth_a_look: string | null;
  can_end: boolean;
}

export type Verdict =
  | { state: "waiting"; quiet_days: number }
  | { state: "held" }
  | { state: "came_back"; at: Moment }
  | { state: "not_enough_seen" };

export interface WatchLine {
  finding: string;
  headline: string;
  since: Moment;
  days: number;
  verdict: Verdict;
}

export interface Snapshot {
  pc: string;
  taken_at: Moment;
  recorded_from: Moment;
  problems: Finding[];
  events: EventLine[];
  changes: ChangeLine[];
  timeline: Timeline;
  processes: ProcessLine[];
  watches: WatchLine[];
  /** How busy each recorded half hour was, in percent. */
  week: { at: Moment; busy: number }[];
}

export interface Fact {
  kind: ChangeKind;
  subject: string;
  value: string;
}

export interface FleetFinding {
  id: string;
  headline: string;
  next_step: string;
  broken: string[];
  healthy: string[];
  confidence: Confidence;
  shared: {
    fact: Fact;
    with_broken: string[];
    with_healthy: string[];
    without_broken: string[];
    without_healthy: string[];
    chance: number;
  } | null;
  ties: Fact[];
}

export interface OfficeOverview {
  pcs: { name: string; last_seen: Moment | null; problems: number }[];
  findings: FleetFinding[];
}

export interface PcReport {
  name: string;
  last_seen: Moment | null;
  findings: Finding[];
  changes: Change[];
}

export interface Identity {
  path: string;
  /** What the file says about itself. Anybody can write anything here. */
  description: string | null;
  company: string | null;
}

export interface Answer {
  text: string;
  cites: number[];
  enough: boolean;
}

export interface AiSettings {
  service: "ollama" | "open_ai_compatible";
  address: string;
  model: string;
  allow_remote: boolean;
}

export type DismissReason = "normal" | "wrong_cause" | "fixed";

export interface Dismissal {
  finding: string;
  headline: string;
  reason: DismissReason;
  at: Moment;
}

export interface Difference {
  kind: ChangeKind;
  subject: string;
  here: string | null;
  there: string | null;
  suspected_of: string | null;
}

export interface Comparison {
  here: string;
  there: string;
  differences: Difference[];
}

export interface Cost {
  running: { cpu: number; memory_mb: number } | null;
  history_mb: number;
}

export interface Preferences {
  notifications: boolean;
  start_with_windows: boolean;
  office_server: string | null;
}

// ── Setup ──────────────────────────────────────────────────────────────

export interface Ai {
  settings: AiSettings;
  /** A key is saved in Windows Credential Manager. The key never comes back. */
  has_key: boolean;
  /** False when asking is switched off. */
  on: boolean;
}

export type KeyChange = { do: "keep" } | { do: "set"; key: string } | { do: "forget" };

export interface OfficePc {
  name: string;
  last_seen: Moment | null;
  problems: number;
}

export interface Serving {
  address: string;
  port: number;
  running: boolean;
  trouble: string | null;
  people: string[];
  pcs: OfficePc[];
}

export interface SetupStatus {
  done: boolean;
  computer: string;
  /** Names and addresses other PCs could use to reach this one. */
  addresses: string[];
  joined: string | null;
  serving: Serving | null;
}

export interface NewOffice {
  names: string[];
  port: number;
  person: string;
  password: string;
  include_this_pc: boolean;
}

export type Use = "alone" | "join" | "serve";
