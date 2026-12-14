// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / parts / OfficeAdmin
//  The office this PC serves: who may sign in, and which PCs report.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { useState } from "react";
import type { Setup } from "../api";
import type { Serving } from "../api/types";
import { gap } from "../format";

const NAME = /^[\p{L}\p{N}][\p{L}\p{N} ._-]{0,39}$/u;
export const goodName = (name: string) => NAME.test(name) && name.trim() === name;

export function OfficeAdmin({ serving, setup, changed }: { serving: Serving; setup: Setup; changed: () => void }) {
  const [pc, setPc] = useState("");
  const [person, setPerson] = useState({ name: "", password: "" });
  const [said, setSaid] = useState<{ good: boolean; text: string }>();
  const [busy, setBusy] = useState(false);

  const run = async (work: () => Promise<string | null | void>, done?: (value: string) => string) => {
    setBusy(true);
    setSaid(undefined);
    try {
      const value = await work();
      if (typeof value === "string" && done) setSaid({ good: true, text: done(value) });
      changed();
    } catch (error) {
      setSaid({ good: false, text: (error as Error).message });
    } finally {
      setBusy(false);
    }
  };

  const addPc = (event: React.FormEvent) => {
    event.preventDefault();
    const name = pc.trim();
    void run(
      () => setup.addPc(name),
      (where) =>
        `Saved ${where}. Carry it to ${name}, and pick it in Bazus there: setup, or Settings → Join an office.`,
    ).then(() => setPc(""));
  };
  const addPerson = (event: React.FormEvent) => {
    event.preventDefault();
    const name = person.name.trim();
    const known = serving.people.includes(name);
    void run(
      async () => {
        await setup.setPerson(name, person.password);
        return name;
      },
      () => (known ? `Changed the password of ${name}.` : `${name} can now sign in.`),
    ).then(() => setPerson({ name: "", password: "" }));
  };

  return (
    <div className="office-admin">
      <dl className="facts">
        <div>
          <dt>Address</dt>
          <dd>
            <code>{serving.address}</code>
          </dd>
        </div>
        <div>
          <dt>Server</dt>
          <dd>
            {serving.running ? (
              <span className="state on">Running while Bazus runs</span>
            ) : (
              <span className="state">Stopped{serving.trouble ? `: ${serving.trouble}` : ""}</span>
            )}
          </dd>
          {!serving.running && (
            <button type="button" className="button small" onClick={() => void run(setup.restartOffice)}>
              Start
            </button>
          )}
        </div>
      </dl>

      <h3>PCs that report here</h3>
      {serving.pcs.length === 0 ? (
        <p className="quiet">None yet. Make a join file for each PC.</p>
      ) : (
        <ul className="rows">
          {serving.pcs.map((p) => (
            <li key={p.name}>
              <strong>{p.name}</strong>
              <span className="quiet">
                {p.last_seen ? `reported ${gap(Math.max(0, Date.now() - p.last_seen))} ago` : "has not reported yet"}
                {p.problems > 0 ? `, ${p.problems} problem${p.problems === 1 ? "" : "s"}` : ""}
              </span>
              <button
                type="button"
                className="button small"
                disabled={busy}
                onClick={() => void run(() => setup.removePc(p.name))}
              >
                Remove<span className="unseen"> {p.name}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
      <form className="inline" onSubmit={addPc}>
        <div className="field">
          <label htmlFor="new-pc">PC name</label>
          <input id="new-pc" value={pc} placeholder="Front desk" onChange={(e) => setPc(e.target.value)} />
        </div>
        <button type="submit" className="button main" disabled={busy || !goodName(pc.trim())}>
          Save a join file
        </button>
      </form>
      <p className="quiet">
        A join file holds that PC's secret. Making one again for the same name cancels the old one, which is also how
        you cut off a lost laptop.
      </p>

      <h3>People who can sign in</h3>
      <ul className="rows">
        {serving.people.map((name) => (
          <li key={name}>
            <strong>{name}</strong>
            <button
              type="button"
              className="button small"
              disabled={busy || serving.people.length <= 1}
              onClick={() => void run(() => setup.removePerson(name))}
            >
              Remove<span className="unseen"> {name}</span>
            </button>
          </li>
        ))}
      </ul>
      <form className="inline" onSubmit={addPerson}>
        <div className="field">
          <label htmlFor="person-name">Name</label>
          <input
            id="person-name"
            value={person.name}
            autoComplete="off"
            onChange={(e) => setPerson({ ...person, name: e.target.value })}
          />
        </div>
        <div className="field">
          <label htmlFor="person-password">Password</label>
          <input
            id="person-password"
            type="password"
            autoComplete="new-password"
            value={person.password}
            placeholder="12 characters or more"
            onChange={(e) => setPerson({ ...person, password: e.target.value })}
          />
        </div>
        <button
          type="submit"
          className="button"
          disabled={busy || !goodName(person.name.trim()) || person.password.length < 12}
        >
          {serving.people.includes(person.name.trim()) ? "Change password" : "Add person"}
        </button>
      </form>
      <p className="quiet">Somebody removed while signed in stays signed in until Bazus restarts on this PC.</p>
      {said && (
        <p role={said.good ? "status" : "alert"} className={said.good ? "result good" : "result bad"}>
          {said.text}
        </p>
      )}
    </div>
  );
}
