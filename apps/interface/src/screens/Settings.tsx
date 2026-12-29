// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / screens / Settings
//  Few switches, each with its consequence beside it.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { useEffect, useState } from "react";
import { source, type Setup } from "../api";
import { AiForm, draftFrom, keyChange, missing, type AiDraft } from "../parts/AiForm";
import { OfficeAdmin } from "../parts/OfficeAdmin";
import { memory } from "../format";
import { useEvery, useLoaded } from "../use";

export function Settings({ reload, openSetup }: { reload: () => void; openSetup: () => void }) {
  const pc = source.thisPc!;
  const preferences = useLoaded(pc.preferences, "preferences");
  const [openCase, setOpenCase] = useState(false);
  const [problem, setProblem] = useState<string>();

  const open = async () => {
    try {
      setProblem(undefined);
      if (await pc.openCase()) {
        setOpenCase(true);
        reload();
      }
    } catch (error) {
      setProblem((error as Error).message);
    }
  };

  return (
    <div className="settings">
      <div className="intro">
        <h1>Settings</h1>
        {source.setup && (
          <button type="button" className="button" onClick={openSetup}>
            Run setup again
          </button>
        )}
      </div>
      <section className="glass">
        <h2>Recording</h2>
        <label className="switch">
          <input
            type="checkbox"
            checked={preferences.data?.start_with_windows ?? false}
            onChange={(e) =>
              void pc
                .startWithWindows(e.target.checked)
                .then(preferences.reload, (error: Error) => setProblem(error.message))
            }
          />
          <span>
            <strong>Start with Windows</strong>
            <span>Bazus can only explain what it was there for.</span>
          </span>
        </label>
        <label className="switch">
          <input
            type="checkbox"
            checked={preferences.data?.notifications ?? false}
            onChange={(e) =>
              void pc.notify(e.target.checked).then(preferences.reload, (error: Error) => setProblem(error.message))
            }
          />
          <span>
            <strong>Tell me about new problems</strong>
            <span>One quiet notification per problem, never a second one.</span>
          </span>
        </label>
      </section>
      <OwnCost />
      <section className="glass">
        <h2>Somebody else's case</h2>
        <p>Open a case file to see every screen as it was on that PC. Your own history stays untouched.</p>
        {problem && <p role="alert">{problem}</p>}
        <div className="buttons">
          <button type="button" className="button main" onClick={() => void open()}>
            Open a case file
          </button>
          {openCase && (
            <button
              type="button"
              className="button"
              onClick={() =>
                void pc.closeCase().then(() => {
                  setOpenCase(false);
                  reload();
                })
              }
            >
              Back to this PC
            </button>
          )}
        </div>
      </section>
      <Dismissed reload={reload} />
      {source.setup && <OfficeSettings setup={source.setup} />}
      {source.setup && <AskSettings setup={source.setup} />}
    </div>
  );
}

function OwnCost() {
  const cost = useLoaded(source.thisPc!.ownCost, "cost");
  useEvery(5_000, cost.reload);
  if (!cost.data) return null;
  const { running, history_mb } = cost.data;
  return (
    <section className="glass">
      <h2>What Bazus costs you</h2>
      <dl className="facts">
        {running && (
          <>
            <div>
              <dt>Processor</dt>
              <dd>{running.cpu.toFixed(2)}% on average since it started</dd>
            </div>
            <div>
              <dt>Memory</dt>
              <dd>{memory(running.memory_mb)}, plus this window while it is open</dd>
            </div>
          </>
        )}
        <div>
          <dt>Disk</dt>
          <dd>{memory(history_mb)} of at most 256 MB</dd>
        </div>
      </dl>
    </section>
  );
}

const REASON = { normal: "Normal here", wrong_cause: "Bazus got it wrong", fixed: "Fixed" };

function Dismissed({ reload }: { reload: () => void }) {
  const list = useLoaded(source.thisPc!.dismissed, "dismissed");
  if (!list.data || list.data.length === 0) return null;
  const bringBack = (finding: string) =>
    void source.thisPc!.bringBack(finding).then(() => {
      list.reload();
      reload();
    });
  return (
    <section className="glass">
      <h2>Dismissed problems</h2>
      <ul className="rows">
        {list.data.map((d) => (
          <li key={d.finding}>
            <span className="grow">
              <strong>{d.headline}</strong>
              <span className="quiet">{REASON[d.reason]}</span>
            </span>
            <button type="button" className="button small" onClick={() => bringBack(d.finding)}>
              Bring back<span className="unseen"> {d.headline}</span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

function OfficeSettings({ setup }: { setup: Setup }) {
  const status = useLoaded(setup.status, "setup-status");
  const [said, setSaid] = useState<string>();
  const act = (work: () => Promise<unknown>) => {
    setSaid(undefined);
    work().then(status.reload, (error: Error) => setSaid(error.message));
  };
  if (!status.data) return null;
  const { joined, serving } = status.data;
  return (
    <section className="glass whole">
      <h2>Office</h2>
      {joined ? (
        <div className="line">
          <p>
            This PC reports its conclusions to <code>{joined}</code> every five minutes.
          </p>
          <button type="button" className="button" onClick={() => act(setup.leaveOffice)}>
            Stop reporting
          </button>
        </div>
      ) : (
        <div className="line">
          <p>This PC reports to nobody.</p>
          <button type="button" className="button" onClick={() => act(setup.joinOffice)}>
            Join an office
          </button>
        </div>
      )}
      {said && <p role="alert">{said}</p>}
      {serving && (
        <>
          <h3>The office this PC runs</h3>
          <OfficeAdmin serving={serving} setup={setup} changed={status.reload} />
        </>
      )}
    </section>
  );
}

function AskSettings({ setup }: { setup: Setup }) {
  const loaded = useLoaded(setup.ai, "ai");
  const [draft, setDraft] = useState<AiDraft>();
  const [result, setResult] = useState<{ good: boolean; text: string }>();
  useEffect(() => {
    if (loaded.data) setDraft((mine) => mine ?? draftFrom(loaded.data!));
  }, [loaded.data]);
  if (!draft) return null;

  const save = (event: React.FormEvent) => {
    event.preventDefault();
    setup.saveAi(draft.on ? draft.settings : null, keyChange(draft)).then(
      () => {
        setResult({ good: true, text: draft.on ? "Saved." : "Switched off. Any saved key was forgotten." });
        setDraft({ ...draft, key: "", hasKey: draft.on && (draft.hasKey || draft.key.trim() !== "") });
      },
      (error: Error) => setResult({ good: false, text: error.message }),
    );
  };
  const change = (next: AiDraft) => {
    setDraft(next);
    setResult(undefined);
  };

  return (
    <form className="glass whole" onSubmit={save}>
      <h2>AI answers</h2>
      <p>
        Optional. A language model can answer questions about a problem. It sees that one problem, must point at
        evidence, and can do nothing else.
      </p>
      <AiForm draft={draft} change={change} setup={setup} />
      <div className="buttons">
        <button type="submit" className="button main" disabled={missing(draft).length > 0}>
          Save
        </button>
        {result && (
          <p role={result.good ? "status" : "alert"} className={result.good ? "result good" : "result bad"}>
            {result.text}
          </p>
        )}
      </div>
    </form>
  );
}
