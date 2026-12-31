// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / screens / Setup
//  Every choice Bazus needs, asked once, in plain words, with a review
//  before anything is saved.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! Nothing is written until "Apply", except joining an office: that needs a
//! file the person picks, and it is tested on the spot so a wrong file shows
//! up while they are still looking at it.

import { useEffect, useMemo, useState } from "react";
import type { Setup as SetupApi } from "../api";
import type { SetupStatus, Use } from "../api/types";
import { AiForm, describe, draftFrom, keyChange, missing, type AiDraft } from "../parts/AiForm";
import { Logo } from "../parts/Logo";
import { goodName, OfficeAdmin } from "../parts/OfficeAdmin";

type Step = "welcome" | "use" | "pc" | "join" | "office" | "ai" | "review" | "done";

const TITLES: Record<Step, string> = {
  welcome: "Welcome",
  use: "How you'll use it",
  pc: "This PC",
  join: "Join an office",
  office: "Your office",
  ai: "AI answers",
  review: "Review",
  done: "Done",
};

interface OfficeDraft {
  names: { name: string; on: boolean }[];
  extra: string;
  port: number;
  person: string;
  password: string;
  again: string;
  includeThisPc: boolean;
}

type Progress = { label: string; state: "waiting" | "working" | "done" | "failed"; error?: string }[];

export function Setup({ setup, close }: { setup: SetupApi; close: () => void }) {
  const [status, setStatus] = useState<SetupStatus>();
  const [step, setStep] = useState<Step>("welcome");
  const [use, setUse] = useState<Use>("alone");
  const [prefs, setPrefs] = useState({ start_with_windows: true, notifications: true });
  const [office, setOffice] = useState<OfficeDraft>();
  const [ai, setAi] = useState<AiDraft>();
  const [joining, setJoining] = useState<{ working: boolean; error?: string }>({ working: false });
  const [progress, setProgress] = useState<Progress>();
  const [created, setCreated] = useState(false);
  const [problem, setProblem] = useState<string>();

  const refresh = () => setup.status().then(setStatus, (error: Error) => setProblem(error.message));

  useEffect(() => {
    Promise.all([setup.status(), setup.preferences(), setup.ai()]).then(
      ([s, p, a]) => {
        setStatus(s);
        // A second run starts from what is already set.
        if (s.done) setPrefs(p);
        setUse(s.serving ? "serve" : s.joined ? "join" : "alone");
        setAi(draftFrom(a));
        setOffice({
          names: s.addresses.map((name) => ({ name, on: true })),
          extra: "",
          port: 8443,
          person: "",
          password: "",
          again: "",
          includeThisPc: true,
        });
      },
      (error: Error) => setProblem(error.message),
    );
  }, [setup]);

  const steps: Step[] = useMemo(
    () => [
      "welcome",
      "use",
      "pc",
      ...(use === "join" ? ["join" as const] : use === "serve" ? ["office" as const] : []),
      "ai",
      "review",
      "done",
    ],
    [use],
  );
  const at = steps.indexOf(step);
  const next = () => setStep(steps[Math.min(at + 1, steps.length - 1)]!);
  const back = () => setStep(steps[Math.max(at - 1, 0)]!);

  // Leaving halfway is safe on a second run, when everything is already set, and always in the demo. The first run
  // on a PC has to end with Apply, or Bazus would start with no settings at all.
  const canLeave = Boolean(status?.done) || setup.pretend;
  const busy = progress?.some((p) => p.state === "working") ?? false;
  useEffect(() => {
    if (!canLeave || busy) return;
    const leave = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !event.defaultPrevented) close();
    };
    window.addEventListener("keydown", leave);
    return () => window.removeEventListener("keydown", leave);
  }, [canLeave, busy, close]);

  if (problem) {
    return (
      <Frame steps={steps} at={at} pretend={setup.pretend}>
        <h1>Setup could not start</h1>
        <p role="alert">{problem}</p>
        <div className="setup-nav">
          <button type="button" className="button" onClick={close}>
            Close
          </button>
        </div>
      </Frame>
    );
  }
  if (!status || !office || !ai) return <Frame steps={steps} at={0} pretend={setup.pretend} />;

  const names = [
    ...office.names.filter((n) => n.on).map((n) => n.name),
    ...office.extra.split(/[\s,]+/).filter(Boolean),
  ];
  const officeGaps = status.serving
    ? []
    : [
        ...(names.length === 0 ? ["at least one name or address"] : []),
        ...(office.port < 1024 || office.port > 65535 ? ["a port between 1024 and 65535"] : []),
        ...(!goodName(office.person.trim()) ? ["your sign-in name"] : []),
        ...(office.password.length < 12 ? ["a password of 12 characters or more"] : []),
        ...(office.password.length >= 12 && office.password !== office.again ? ["the same password twice"] : []),
      ];
  const blocked: Partial<Record<Step, string[]>> = {
    join: status.joined ? [] : ["a join file"],
    office: officeGaps,
    ai: missing(ai),
  };
  const gaps = blocked[step] ?? [];

  const join = () => {
    setJoining({ working: true });
    setup.joinOffice().then(
      (server) => {
        setJoining({ working: false });
        if (server) void refresh();
      },
      (error: Error) => setJoining({ working: false, error: error.message }),
    );
  };

  const apply = async () => {
    type Task = { label: string; run: () => Promise<unknown>; skip?: boolean };
    const tasks: Task[] = [
      {
        label: `${prefs.start_with_windows ? "Start" : "Do not start"} with Windows`,
        run: () => setup.startWithWindows(prefs.start_with_windows),
      },
      {
        label: `Notifications ${prefs.notifications ? "on" : "off"}`,
        run: () => setup.notify(prefs.notifications),
      },
      ...(use === "serve" && !status.serving
        ? [
            {
              label: "Create the office, its certificates and your sign-in",
              skip: created,
              run: async () => {
                await setup.createOffice({
                  names,
                  port: office.port,
                  person: office.person.trim(),
                  password: office.password,
                  include_this_pc: office.includeThisPc,
                });
                setCreated(true);
              },
            },
          ]
        : []),
      ...(use === "alone" && status.joined
        ? [{ label: "Stop reporting to the office", run: () => setup.leaveOffice() }]
        : []),
      {
        label: ai.on ? "Save the AI choice" : "Keep AI answers off",
        run: () => setup.saveAi(ai.on ? ai.settings : null, keyChange(ai)),
      },
      { label: "Finish", run: () => setup.finish(use) },
    ];
    const shown: Progress = tasks.map((t) => ({ label: t.label, state: t.skip ? "done" : "waiting" }));
    setProgress([...shown]);
    for (const [n, task] of tasks.entries()) {
      if (task.skip) continue;
      shown[n] = { ...shown[n]!, state: "working" };
      setProgress([...shown]);
      try {
        await task.run();
        shown[n] = { ...shown[n]!, state: "done" };
        setProgress([...shown]);
      } catch (error) {
        shown[n] = { ...shown[n]!, state: "failed", error: (error as Error).message };
        setProgress([...shown]);
        return;
      }
    }
    // Clear the password from memory, then show what came out.
    setOffice({ ...office, password: "", again: "" });
    await refresh();
    setStep("done");
  };
  const failed = progress?.some((p) => p.state === "failed");
  const working = progress?.some((p) => p.state === "working");

  return (
    <Frame steps={steps} at={at} pretend={setup.pretend}>
      {step === "welcome" && (
        <>
          <h1>Set up Bazus</h1>
          <p className="lead">
            A few questions, about two minutes. Every answer can be changed later in Settings, and nothing is saved
            until you see it all on one page and choose Apply.
          </p>
          <ul className="plain">
            <li>Whether this PC works alone, reports to an office, or runs the office.</li>
            <li>When Bazus starts, and whether it tells you about new problems.</li>
            <li>Optionally, an AI model that can answer questions about a problem, on this PC or with your key.</li>
          </ul>
          <p className="quiet">
            Bazus records on this PC from the moment it is installed. Nothing leaves this PC unless you choose an office
            or an AI service here.
          </p>
        </>
      )}

      {step === "use" && (
        <>
          <h1>How will you use Bazus?</h1>
          <fieldset className="options tall">
            <legend className="unseen">How you will use Bazus</legend>
            <Choice
              picked={use === "alone"}
              pick={() => setUse("alone")}
              title="Just this PC"
              text="For home, or a PC you look after on its own. Everything stays here."
            />
            <Choice
              picked={use === "join"}
              pick={() => setUse("join")}
              title="This PC reports to an office"
              text="Somebody gave you a join file. This PC sends its conclusions there every five minutes."
            />
            <Choice
              picked={use === "serve"}
              pick={() => setUse("serve")}
              title="This PC runs the office"
              text="For the person who looks after several PCs. One page shows what they have in common when they break."
            />
          </fieldset>
          {use === "alone" && status.joined && (
            <p className="note">This PC reports to {status.joined} now. Apply will stop that.</p>
          )}
        </>
      )}

      {step === "pc" && (
        <>
          <h1>This PC</h1>
          <label className="switch">
            <input
              type="checkbox"
              checked={prefs.start_with_windows}
              onChange={(e) => setPrefs({ ...prefs, start_with_windows: e.target.checked })}
            />
            <span>
              <strong>Start with Windows</strong>
              <span>Recommended. Bazus can only explain what happened while it was running. It sits in the tray.</span>
            </span>
          </label>
          <label className="switch">
            <input
              type="checkbox"
              checked={prefs.notifications}
              onChange={(e) => setPrefs({ ...prefs, notifications: e.target.checked })}
            />
            <span>
              <strong>Tell me about new problems</strong>
              <span>One quiet notification per problem, never a second one for the same thing.</span>
            </span>
          </label>
          <p className="quiet">
            Bazus keeps 14 days of history, at most 256 MB, in a folder only your Windows account can read.
          </p>
        </>
      )}

      {step === "join" && (
        <>
          <h1>Join an office</h1>
          <p className="lead">
            The person who runs your office makes a join file for this PC. It ends in <code>.bazusjoin</code> and
            usually arrives on a USB stick or by a private message.
          </p>
          {status.joined ? (
            <p className="result good" role="status">
              Connected. This PC reports to <code>{status.joined}</code>. The join file was deleted, because it held
              this PC's secret.
            </p>
          ) : (
            <>
              <div className="buttons">
                <button type="button" className="button main" disabled={joining.working} onClick={join}>
                  {joining.working ? "Connecting…" : "Choose the join file"}
                </button>
                <button
                  type="button"
                  className="button"
                  onClick={() => {
                    setUse("alone");
                    setStep("ai");
                  }}
                >
                  I don't have one yet
                </button>
              </div>
              {joining.error && (
                <p className="result bad" role="alert">
                  {joining.error}
                </p>
              )}
              <p className="quiet">
                Bazus tries the connection before it keeps anything, so a wrong file changes nothing. Only conclusions
                travel: no process lists, no files, and names are hidden.
              </p>
            </>
          )}
        </>
      )}

      {step === "office" && (
        <>
          <h1>Your office</h1>
          {status.serving ? (
            <>
              <p className="lead">This PC already runs an office. Manage it here or later in Settings.</p>
              <OfficeAdmin serving={status.serving} setup={setup} changed={() => void refresh()} />
            </>
          ) : (
            <>
              <p className="lead">
                This PC will keep the office running whenever Bazus runs. Pick one that stays on during office hours.
              </p>
              <fieldset className="names">
                <legend>Names the other PCs will use for this one</legend>
                {office.names.map((n, i) => (
                  <label key={n.name} className="check">
                    <input
                      type="checkbox"
                      checked={n.on}
                      onChange={(e) =>
                        setOffice({
                          ...office,
                          names: office.names.map((m, j) => (j === i ? { ...m, on: e.target.checked } : m)),
                        })
                      }
                    />
                    <code>{n.name}</code>
                    <span className="quiet">{/^\d/.test(n.name) ? "its address on this network" : "its name"}</span>
                  </label>
                ))}
                <div className="field">
                  <label htmlFor="extra-names">Other names (optional)</label>
                  <input
                    id="extra-names"
                    value={office.extra}
                    placeholder="bazus.office.lan, 10.0.0.5"
                    spellCheck={false}
                    onChange={(e) => setOffice({ ...office, extra: e.target.value })}
                  />
                  <small>
                    They go into the certificate and cannot be added later without new join files. The first one goes
                    into the join files: <code>{names[0] ?? "none yet"}</code>.
                  </small>
                </div>
              </fieldset>
              <div className="grid2">
                <div className="field">
                  <label htmlFor="port">Port</label>
                  <input
                    id="port"
                    type="number"
                    min={1024}
                    max={65535}
                    value={office.port}
                    onChange={(e) => setOffice({ ...office, port: Number(e.target.value) })}
                  />
                  <small>8443 unless something else uses it.</small>
                </div>
                <div className="field">
                  <label htmlFor="person">Your sign-in name</label>
                  <input
                    id="person"
                    value={office.person}
                    autoComplete="off"
                    placeholder="dana"
                    onChange={(e) => setOffice({ ...office, person: e.target.value })}
                  />
                  <small>For the office page in a browser.</small>
                </div>
                <div className="field">
                  <label htmlFor="password">Password</label>
                  <input
                    id="password"
                    type="password"
                    autoComplete="new-password"
                    value={office.password}
                    placeholder="12 characters or more"
                    onChange={(e) => setOffice({ ...office, password: e.target.value })}
                  />
                  <small>A short sentence works well.</small>
                </div>
                <div className="field">
                  <label htmlFor="again">Password again</label>
                  <input
                    id="again"
                    type="password"
                    autoComplete="new-password"
                    value={office.again}
                    onChange={(e) => setOffice({ ...office, again: e.target.value })}
                  />
                </div>
              </div>
              <label className="switch">
                <input
                  type="checkbox"
                  checked={office.includeThisPc}
                  onChange={(e) => setOffice({ ...office, includeThisPc: e.target.checked })}
                />
                <span>
                  <strong>This PC reports to its own office too</strong>
                  <span>It then counts among the PCs on the office page.</span>
                </span>
              </label>
              <p className="note">
                Windows may ask whether Bazus may use the network. Allow private networks only. Never open this port to
                the internet; for people outside, use the VPN you already have.
              </p>
            </>
          )}
        </>
      )}

      {step === "ai" && (
        <>
          <h1>AI answers</h1>
          <p className="lead">
            Optional. On a problem, you can ask “why?” and a language model answers from that problem's evidence only.
            It must cite the evidence, it cannot run anything, and Bazus works fully without it.
          </p>
          <AiForm draft={ai} change={setAi} setup={setup} />
        </>
      )}

      {step === "review" && (
        <>
          <h1>Review</h1>
          <dl className="facts review">
            <Row
              label="Use"
              value={{ alone: "Just this PC", join: "Reports to an office", serve: "Runs the office" }[use]}
              edit={() => setStep("use")}
            />
            <Row
              label="This PC"
              value={`${prefs.start_with_windows ? "Starts" : "Does not start"} with Windows, notifications ${prefs.notifications ? "on" : "off"}`}
              edit={() => setStep("pc")}
            />
            {use === "join" && (
              <Row label="Office" value={status.joined ?? "Not connected"} edit={() => setStep("join")} />
            )}
            {use === "serve" && (
              <Row
                label="Office"
                value={
                  status.serving
                    ? `Already running at ${status.serving.address}`
                    : `https://${names[0] ?? "?"}:${office.port}, sign in as ${office.person.trim()}${office.includeThisPc ? ", this PC reports too" : ""}`
                }
                edit={() => setStep("office")}
              />
            )}
            <Row label="AI answers" value={describe(ai)} edit={() => setStep("ai")} />
          </dl>
          {progress && (
            <ol className="progress" aria-live="polite">
              {progress.map((p) => (
                <li key={p.label} className={p.state}>
                  <span className="mark" aria-hidden="true" />
                  <span>
                    {p.label}
                    {p.error && <span className="result bad"> {p.error}</span>}
                  </span>
                  <span className="unseen">{p.state}</span>
                </li>
              ))}
            </ol>
          )}
          {failed && (
            <p className="quiet">Fix it with Edit, then Apply again. What already worked is not done twice.</p>
          )}
        </>
      )}

      {step === "done" && (
        <>
          <h1>Bazus is ready</h1>
          {use === "serve" && status.serving ? (
            <>
              <p className="lead">
                Your office runs at <code>{status.serving.address}</code>. Now make a join file for each PC, then open
                the address in a browser and sign in.
              </p>
              <OfficeAdmin serving={status.serving} setup={setup} changed={() => void refresh()} />
              <p className="note">
                The browser will warn about the certificate the first time, because it was made for this office and
                nobody else knows it. That is expected on your own network.
              </p>
            </>
          ) : (
            <p className="lead">
              {use === "join" && status.joined
                ? `This PC is recording and reports to ${status.joined}.`
                : "This PC is recording. The first conclusions appear as soon as something happens."}{" "}
              Problems shows what went wrong; Timeline shows when.
            </p>
          )}
          {setup.pretend && (
            <p className="note">This was the demo: nothing was saved, and the PC in the other screens is made up.</p>
          )}
        </>
      )}

      <div className="setup-nav">
        {step !== "welcome" && step !== "done" && (
          <button type="button" className="button" onClick={back} disabled={working}>
            Back
          </button>
        )}
        <span className="grow">
          {gaps.length > 0 && <span className="hint">Still needed: {gaps.join(", ")}.</span>}
        </span>
        {canLeave && step !== "done" && (
          <button type="button" className="button" onClick={close} disabled={working} aria-keyshortcuts="Escape">
            Cancel
          </button>
        )}
        {step === "review" ? (
          <button type="button" className="button main" disabled={working} onClick={() => void apply()}>
            {failed ? "Apply again" : "Apply"}
          </button>
        ) : step === "done" ? (
          <button type="button" className="button main" onClick={close}>
            Open Bazus
          </button>
        ) : (
          <button type="button" className="button main" disabled={gaps.length > 0} onClick={next}>
            {step === "welcome" ? "Start" : "Next"}
          </button>
        )}
      </div>
    </Frame>
  );
}

function Frame({
  steps,
  at,
  pretend,
  children,
}: {
  steps: Step[];
  at: number;
  pretend: boolean;
  children?: React.ReactNode;
}) {
  return (
    <div className="setup">
      <aside className="setup-side">
        <Logo />
        <ol aria-label="Steps">
          {steps.map((s, n) => (
            <li
              key={s}
              className={n < at ? "past" : n === at ? "now" : undefined}
              aria-current={n === at ? "step" : undefined}
            >
              <span className="dot" aria-hidden="true">
                {n < at ? "✓" : n + 1}
              </span>
              {TITLES[s]}
            </li>
          ))}
        </ol>
        {pretend && <p className="pretend">Demo. Nothing you enter is saved or sent.</p>}
      </aside>
      <section className="setup-main" aria-live="polite">
        <div className="setup-page" onKeyDown={enterGoesOn}>
          {children}
        </div>
      </section>
    </div>
  );
}

/** Enter in a text field moves on, like in any form, when the step is complete. */
function enterGoesOn(event: React.KeyboardEvent) {
  const field = event.target as HTMLInputElement;
  if (event.key !== "Enter" || field.tagName !== "INPUT" || ["checkbox", "radio"].includes(field.type)) return;
  // A field inside its own small form, like "Save a join file", submits that form instead.
  if (field.form) return;
  const main = event.currentTarget.querySelector<HTMLButtonElement>(".setup-nav .button.main");
  if (main && !main.disabled) {
    event.preventDefault();
    main.click();
  }
}

function Choice({ picked, pick, title, text }: { picked: boolean; pick: () => void; title: string; text: string }) {
  return (
    <label className={picked ? "option picked" : "option"}>
      <input type="radio" name="use" checked={picked} onChange={pick} />
      <strong>{title}</strong>
      <span>{text}</span>
    </label>
  );
}

function Row({ label, value, edit }: { label: string; value: string; edit: () => void }) {
  return (
    <div>
      <dt>{label}</dt>
      <dd>{value}</dd>
      <button type="button" className="button small" onClick={edit}>
        Edit<span className="unseen"> {label}</span>
      </button>
    </div>
  );
}
