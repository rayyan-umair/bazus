// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / parts / EvidenceList
//  The proof, in the order it happened.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import type { Evidence, Moment } from "../api/types";
import { clock, day } from "../format";
import { Band } from "./Band";

interface Props {
  evidence: Evidence[];
  now: Moment;
  /** Places to point at, because an answer cited them. */
  cited?: number[];
}

export function EvidenceList({ evidence, now, cited = [] }: Props) {
  const first = evidence[0]?.at ?? 0;
  const sameDay = evidence.every((e) => day(e.at, now) === day(first, now));

  return (
    <div>
      {evidence.length > 0 && <Band evidence={evidence} />}
      <ol className="evidence">
        {evidence.map((e, n) => (
          <li key={n} className={cited.includes(n) ? "cited" : undefined}>
            <time className={e.role} dateTime={new Date(e.at).toISOString()}>
              {!sameDay && <span>{day(e.at, now)}</span>} {clock(e.at)}
            </time>
            <span className="what">{e.what}</span>
            <span className="source">{e.source}</span>
          </li>
        ))}
      </ol>
    </div>
  );
}
