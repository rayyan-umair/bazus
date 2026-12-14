// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / screens / Office
//  What do the broken PCs have that the others lack?
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { useState } from "react";
import { source } from "../api";
import type { Fact, FleetFinding, OfficeOverview } from "../api/types";
import { count, midSentence, moment, sureness } from "../format";
import { Choice } from "../parts/Choice";
import { EvidenceList } from "../parts/EvidenceList";
import { Message } from "../parts/Message";
import { useEvery, useLoaded } from "../use";
import { changeTitle } from "./Changes";
import { SignIn } from "./SignIn";

export function Office() {
  const office = source.office!;
  const me = useLoaded(office.me, "me");
  const overview = useLoaded(async () => (me.data ? office.overview() : null), me.data ?? "nobody");
  useEvery(60_000, overview.reload, Boolean(me.data));
  const [pc, setPc] = useState<string>();

  if (me.data === null) return <SignIn done={me.reload} />;
  if (overview.problem)
    return <Message title="The office cannot be shown" text={overview.problem} retry={overview.reload} />;
  if (!overview.data) return null;
  if (overview.data.pcs.length === 0) {
    return (
      <Message
        title="No PCs yet"
        text="On the server, run: bazus office add-pc NAME --server ADDRESS. Then use the file it makes on that PC."
      />
    );
  }
  if (pc) return <OnePc name={pc} back={() => setPc(undefined)} />;
  return (
    <Everybody
      overview={overview.data}
      me={me.data}
      openPc={setPc}
      signOut={() => void office.signOut().then(me.reload)}
    />
  );
}

interface Props {
  overview: OfficeOverview;
  me: string;
  openPc: (name: string) => void;
  signOut: () => void;
}

function Everybody({ overview: { pcs, findings }, me, openPc, signOut }: Props) {
  const [chosen, setChosen] = useState<string>();
  const finding = findings.find((f) => f.id === chosen) ?? findings[0];
  const names = pcs.map((pc) => pc.name);
  // A PC that has gone quiet is neither fine nor broken. Say so.
  const silent = finding ? names.filter((n) => !finding.broken.includes(n) && !finding.healthy.includes(n)) : [];

  return (
    <div className="office">
      <div className="intro row-of-two">
        <div>
          <h1>{finding ? headline(finding) : "All PCs are fine"}</h1>
          <p>{finding ? reasoning(finding) : `${count(pcs.length, "PC")} reporting, and none has a problem.`}</p>
        </div>
        <p className="me">
          {count(pcs.length, "PC")}. Signed in as {me}.{" "}
          {!source.label && (
            <button type="button" className="button small" onClick={signOut}>
              Sign out
            </button>
          )}
        </p>
      </div>
      {findings.length > 1 && (
        <Choice
          label="Problems in the office"
          options={findings.map((f) => [f.id, `${f.headline} (${f.broken.length})`] as const)}
          chosen={finding?.id ?? null}
          choose={setChosen}
        />
      )}
      <div className="groups">
        {groups(finding, names).map((group) => (
          <section key={group.title} className="glass" style={{ flexGrow: Math.max(group.pcs.length, 3) }}>
            <h2>{group.title}</h2>
            <p>{group.summary}</p>
            <div className="pcs">
              {group.pcs.map((name) => {
                const broken = finding?.broken.includes(name) ?? false;
                return (
                  <button key={name} type="button" className={broken ? "pc broken" : "pc"} onClick={() => openPc(name)}>
                    <svg width="30" height="24" viewBox="0 0 30 24" fill="none" aria-hidden="true">
                      <rect x="2" y="2" width="26" height="16" rx="2.5" stroke="currentColor" strokeWidth="2" />
                      <path d="M10 22H20" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
                      {broken && <circle cx="15" cy="10" r="4" className="stray" />}
                    </svg>
                    <strong>{name}</strong>
                    <span>{broken ? "Has the problem" : "Fine"}</span>
                  </button>
                );
              })}
            </div>
          </section>
        ))}
      </div>
      {finding && (
        <section>
          <h2>What to do</h2>
          <p>{finding.next_step}</p>
          {silent.length > 0 && <p>Not compared, because they have not reported for days: {silent.join(", ")}.</p>}
        </section>
      )}
    </div>
  );
}

const factName = (fact: Fact) => `${fact.subject} ${fact.value}`;

function headline({ broken, headline, shared, confidence }: FleetFinding): string {
  const who = `${count(broken.length, "PC")}: ${headline}`;
  return shared && confidence === "likely" ? `${who}. All have ${factName(shared.fact)}` : who;
}

function reasoning({ broken, healthy, shared, ties, confidence }: FleetFinding): string {
  if (!shared) {
    return broken.length === 1
      ? "Only this PC is affected, so there is nothing to compare."
      : "The affected PCs have nothing in common that the others lack.";
  }
  if (ties.length > 0) {
    return `They share ${factName(shared.fact)}, but also ${ties.map(factName).join(" and ")}. From here, nobody can tell which one it is.`;
  }
  if (confidence === "likely") {
    return `None of the other ${healthy.length} have it. Chance alone would deal this split about ${odds(shared.chance)}.`;
  }
  return `${shared.with_broken.length} of ${broken.length} affected PCs have ${factName(shared.fact)}, and ${shared.with_healthy.length} of the ${healthy.length} healthy ones do too.`;
}

const odds = (chance: number) => `once in ${Math.max(Math.round(1 / chance), 2).toLocaleString("en")} tries`;

function groups(finding: FleetFinding | undefined, names: string[]) {
  if (!finding) return [{ title: "Everybody", summary: "No problems", pcs: names }];
  const { shared, broken, healthy } = finding;
  if (!shared) {
    return [
      { title: "Affected", summary: sureness.unknown, pcs: broken },
      { title: "Fine", summary: count(healthy.length, "PC"), pcs: healthy },
    ];
  }
  const part = (title: string, bad: string[], good: string[]) => ({
    title,
    summary: `${bad.length} of ${count(bad.length + good.length, "PC")} affected`,
    pcs: [...bad, ...good],
  });
  return [
    part(`With ${factName(shared.fact)}`, shared.with_broken, shared.with_healthy),
    part("Without it", shared.without_broken, shared.without_healthy),
  ];
}

function OnePc({ name, back }: { name: string; back: () => void }) {
  const report = useLoaded(() => source.office!.pc(name), name);
  const now = source.label ? (report.data?.last_seen ?? 0) : Date.now();
  return (
    <div className="office">
      <div className="intro row-of-two">
        <div>
          <h1>{name}</h1>
          <p>
            {report.data?.last_seen
              ? `Last heard from ${midSentence(moment(report.data.last_seen, now))}`
              : "It has not reported yet."}
          </p>
        </div>
        <button type="button" className="button" onClick={back}>
          Back to all PCs
        </button>
      </div>
      {report.problem && <Message title="This PC cannot be shown" text={report.problem} retry={report.reload} />}
      {report.data?.findings.length === 0 && <p>It has no problems.</p>}
      {report.data?.findings.map((finding) => (
        <article key={finding.id} className="glass detail">
          <div>
            <p className={`sure ${finding.confidence}`}>{sureness[finding.confidence]}</p>
            <h2>{finding.cause}</h2>
          </div>
          <p className="why">{finding.why}</p>
          <EvidenceList evidence={finding.evidence} now={now} />
        </article>
      ))}
      {report.data && report.data.changes.length > 0 && (
        <section>
          <h2>Recent changes</h2>
          <dl className="facts">
            {[...report.data.changes]
              .sort((a, b) => b.at - a.at)
              .slice(0, 20)
              .map((change) => (
                <div key={`${change.at}${change.kind}${change.subject}`}>
                  <dt>{moment(change.at, now)}</dt>
                  <dd>{changeTitle(change)}</dd>
                </div>
              ))}
          </dl>
        </section>
      )}
    </div>
  );
}
