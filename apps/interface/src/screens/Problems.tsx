// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / screens / Problems
//  What went wrong, what caused it, and how we know.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { useState } from "react";
import { source } from "../api";
import type { Answer, Confidence, DismissReason, Finding, Snapshot, WatchLine } from "../api/types";
import { clock, count, day, midSentence, sureness, when } from "../format";
import { Choice } from "../parts/Choice";
import { EvidenceList } from "../parts/EvidenceList";
import { Message } from "../parts/Message";
import { Table, type Column } from "../parts/Table";
import { matches, Search, Toolbar } from "../parts/Toolbar";
import { Week } from "../parts/Week";
import { report } from "../report";

interface Props {
  shown: Snapshot;
  showOnTimeline: (finding: Finding) => void;
  reload: () => void;
}

type Show = "all" | Confidence;
const RANK: Record<Confidence, number> = { likely: 3, possible: 2, unknown: 1 };
const SHORT: Record<Confidence, string> = { likely: "Likely", possible: "Possible", unknown: "Unclear" };

export function Problems({ shown, showOnTimeline, reload }: Props) {
  const [chosen, setChosen] = useState<string>();
  const [search, setSearch] = useState("");
  const [show, setShow] = useState<Show>("all");
  const { problems, taken_at: now } = shown;

  const rows = problems.filter(
    (p) => (show === "all" || p.confidence === show) && matches(search, p.headline, p.cause, p.subject),
  );
  const finding = rows.find((p) => p.id === chosen) ?? rows[0];

  if (problems.length === 0) {
    const quiet = shown.recorded_from < now - 3_600_000;
    return (
      <Message
        title={quiet ? "Nothing went wrong" : "Bazus is getting to know this PC"}
        text={
          quiet
            ? `Bazus has looked at everything since ${midSentence(day(shown.recorded_from, now))}, ${clock(shown.recorded_from)}.`
            : "Keep it running. It learns what normal looks like, so it can tell you when something is not."
        }
      />
    );
  }

  const unclear = problems.filter((p) => p.confidence === "unknown").length;
  const columns: Column<Finding>[] = [
    { key: "lamp", label: "", className: "lamp-cell", cell: (p) => <span className={`lamp ${p.confidence}`} /> },
    { key: "problem", label: "Problem", className: "strong", sort: (p) => p.headline, cell: (p) => p.headline },
    {
      key: "cause",
      label: "Cause",
      className: "fill soft wide-only",
      sort: (p) => p.cause,
      cell: (p) => (p.confidence === "unknown" ? sureness.unknown : p.cause),
    },
    {
      key: "sure",
      label: "Confidence",
      className: "wide-only",
      sort: (p) => RANK[p.confidence],
      cell: (p) => <span className={`sure ${p.confidence}`}>{SHORT[p.confidence]}</span>,
    },
    { key: "times", label: "Times", className: "num wide-only", sort: (p) => p.count, cell: (p) => p.count },
    { key: "last", label: "Last seen", className: "num", sort: (p) => p.last_at, cell: (p) => when(p.last_at, now) },
  ];

  return (
    <div className="screen stacked">
      <Toolbar
        title="Problems"
        sum={
          <>
            {count(problems.length, "found", "found")}
            {problems.length - unclear > 0 && `, ${problems.length - unclear} with a cause worth checking`}
            {unclear > 0 && `, ${unclear} ${unclear === 1 ? "needs" : "need"} more evidence`}
          </>
        }
      >
        <Search label="Find a problem" value={search} set={setSearch} />
        <Choice
          label="Show"
          options={[
            ["all", "All"],
            ["likely", "Likely"],
            ["possible", "Possible"],
            ["unknown", "Unclear"],
          ]}
          chosen={show}
          choose={setShow}
        />
      </Toolbar>
      <Week shown={shown} chosen={finding?.id ?? ""} choose={setChosen} />
      <Watches watches={shown.watches} reload={reload} />
      <Table
        label="Problems"
        rows={rows}
        columns={columns}
        idOf={(p) => p.id}
        chosen={finding?.id}
        choose={setChosen}
        empty={
          problems.length === 0
            ? "Nothing has gone wrong yet. Bazus keeps recording, and a problem appears here with its cause as soon as there is one."
            : "No problem matches. Clear the search, or show all."
        }
      />
      {/* The key starts the detail afresh, so an answer about one problem
        never stays on the screen under another. */}
      {finding && (
        <Detail key={finding.id} finding={finding} shown={shown} showOnTimeline={showOnTimeline} reload={reload} />
      )}
    </div>
  );
}

function Detail({ finding, shown, showOnTimeline, reload }: Props & { finding: Finding }) {
  const [answer, setAnswer] = useState<Answer>();
  const watched = shown.watches.some((w) => w.finding === finding.id);
  const inView = finding.last_at >= shown.timeline.from && finding.last_at <= shown.timeline.to;
  const pc = source.thisPc;

  return (
    <article className="pane" aria-label={finding.headline}>
      <header className="pane-head">
        <div>
          <p className={`sure ${finding.confidence}`}>{sureness[finding.confidence]}</p>
          <h2>{finding.cause}</h2>
        </div>
        <div className="buttons">
          {(source.canTravel || inView) && (
            <button type="button" className="button main" onClick={() => showOnTimeline(finding)}>
              Show on timeline
            </button>
          )}
          <CopyReport finding={finding} now={shown.taken_at} />
          {pc && (
            <button
              type="button"
              className="button"
              aria-pressed={watched}
              onClick={() =>
                void (watched ? pc.stopWatching(finding.id) : pc.watch(finding.id, finding.headline)).then(reload)
              }
            >
              {watched ? "Watching for 7 days" : "I changed something. Watch it"}
            </button>
          )}
        </div>
      </header>
      <div className="pane-body">
        <div className="main-column">
          <p className="why">{finding.why}</p>
          <EvidenceList evidence={finding.evidence} now={shown.taken_at} cited={answer?.cites} />
        </div>
        <div className="side-column">
          <section>
            <h3>What to try</h3>
            <p>{finding.next_step}</p>
          </section>
          {pc && <AskWhy finding={finding.id} answer={answer} setAnswer={setAnswer} />}
          {pc && (
            <div className="buttons">
              <SaveCase />
              <Dismiss finding={finding} reload={reload} />
            </div>
          )}
        </div>
      </div>
    </article>
  );
}

function CopyReport({ finding, now }: { finding: Finding; now: number }) {
  const [label, setLabel] = useState("Copy report");
  const copy = async () => {
    try {
      const text = report(finding, now);
      await navigator.clipboard.writeText(source.thisPc ? await source.thisPc.hideNames(text) : text);
      setLabel("Report copied");
    } catch {
      setLabel("Copying is not allowed here");
    }
  };
  return (
    <button type="button" className="button" onClick={() => void copy()}>
      {label}
    </button>
  );
}

const REASONS: [DismissReason, string][] = [
  ["fixed", "I fixed it"],
  ["normal", "This is normal here"],
  ["wrong_cause", "Bazus got it wrong"],
];

function Dismiss({ finding, reload }: { finding: Finding; reload: () => void }) {
  const [open, setOpen] = useState(false);
  const [problem, setProblem] = useState<string>();
  if (!open) {
    return (
      <button type="button" className="button" onClick={() => setOpen(true)}>
        Dismiss
      </button>
    );
  }
  const dismiss = (reason: DismissReason) =>
    void source.thisPc!.dismiss(finding.id, finding.headline, reason).then(reload, (e: Error) => setProblem(e.message));
  return (
    <div className="case">
      <p>Why? A fixed problem comes back if it happens again. The others stay hidden until you undo it in Settings.</p>
      <div className="buttons">
        {REASONS.map(([reason, text]) => (
          <button key={reason} type="button" className="button" onClick={() => dismiss(reason)}>
            {text}
          </button>
        ))}
        <button type="button" className="button" onClick={() => setOpen(false)}>
          Cancel
        </button>
      </div>
      {problem && <p role="alert">{problem}</p>}
    </div>
  );
}

function AskWhy(props: { finding: string; answer?: Answer; setAnswer: (answer?: Answer) => void }) {
  const [question, setQuestion] = useState("");
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string>();

  const ask = async (event: React.FormEvent) => {
    event.preventDefault();
    setBusy(true);
    setProblem(undefined);
    props.setAnswer(undefined);
    try {
      props.setAnswer(await source.thisPc!.ask(props.finding, question));
    } catch (error) {
      setProblem((error as Error).message);
    } finally {
      setBusy(false);
    }
  };

  return (
    <form className="ask" onSubmit={ask}>
      <label htmlFor="question">Ask about this</label>
      <div>
        <input
          id="question"
          value={question}
          maxLength={500}
          onChange={(e) => setQuestion(e.target.value)}
          placeholder="Could it be something else?"
        />
        <button type="submit" className="button" disabled={busy || !question.trim()}>
          {busy ? "Thinking" : "Ask"}
        </button>
      </div>
      {props.answer && (
        <p className="answer" role="status">
          {props.answer.text}{" "}
          <small>
            {props.answer.enough
              ? "Written by a language model. The evidence it used is marked above."
              : "The model says the evidence is not enough."}
          </small>
        </p>
      )}
      {problem && (
        <p className="answer" role="alert">
          {problem}
        </p>
      )}
    </form>
  );
}

function SaveCase() {
  const [open, setOpen] = useState(false);
  const [note, setNote] = useState("");
  const [result, setResult] = useState<string>();

  const save = async () => {
    try {
      const path = await source.thisPc!.saveCase(note);
      if (path) {
        setResult(`Saved to ${path}`);
        setOpen(false);
      }
    } catch (error) {
      setResult((error as Error).message);
    }
  };

  if (!open) {
    return (
      <>
        <button type="button" className="button" onClick={() => setOpen(true)}>
          Save a case file
        </button>
        {result && <p role="status">{result}</p>}
      </>
    );
  }
  return (
    <div className="case">
      <label htmlFor="note">What happened, in your own words</label>
      <textarea id="note" rows={2} value={note} onChange={(e) => setNote(e.target.value)} />
      <p>
        The file holds the last three days. User names, addresses and network names are replaced. An app can write
        anything in a log, so send it only to somebody you trust.
      </p>
      <div className="buttons">
        <button type="button" className="button main" onClick={() => void save()}>
          Choose where to save
        </button>
        <button type="button" className="button" onClick={() => setOpen(false)}>
          Cancel
        </button>
      </div>
    </div>
  );
}

function Watches({ watches, reload }: { watches: WatchLine[]; reload: () => void }) {
  if (watches.length === 0) return null;
  const says = ({ verdict, days }: WatchLine) => {
    switch (verdict.state) {
      case "waiting":
        return `Quiet for ${count(verdict.quiet_days, "day")} of ${days}`;
      case "held":
        return `It has not come back in ${days} days`;
      case "came_back":
        return "It came back";
      case "not_enough_seen":
        return "The PC was hardly on, so this proves nothing";
    }
  };
  return (
    <section className="watches" aria-label="Fixes being watched">
      <h3>Did the fix work?</h3>
      {watches.map((w) => (
        <div key={w.finding} className={w.verdict.state}>
          <span>
            <strong>{w.headline}</strong>
            <span>{says(w)}</span>
          </span>
          {source.thisPc && (
            <button
              type="button"
              className="button small"
              onClick={() => void source.thisPc!.stopWatching(w.finding).then(reload)}
            >
              Stop<span className="unseen"> watching {w.headline}</span>
            </button>
          )}
        </div>
      ))}
    </section>
  );
}
