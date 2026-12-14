// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / parts / Week
//  Seven days of work, and the moments that went wrong.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import type { Finding, Role, Snapshot } from "../api/types";
import { calendarDay, clock, day, halfHourOfDay, shortDay } from "../format";

const HALF_HOUR = 1_800_000;
const PER_DAY = 48;
const DAYS = 7;

interface Trouble {
  finding: Finding;
  role: Role;
  what: string;
}

interface Props {
  shown: Snapshot;
  chosen: string;
  choose: (finding: string) => void;
}

export function Week({ shown, chosen, choose }: Props) {
  const now = shown.taken_at;
  const busy = new Map(shown.week.map((h) => [h.at, h.busy]));
  // Most PCs idle at a few percent. The root lifts quiet hours enough to be
  // seen, without making a busy one look like a calm one.
  const height = (percent: number) => `${Math.max(Math.sqrt(percent / 100) * 100, 8)}%`;

  // One half hour can hold several things. The cause is worth more than its
  // effects, and the problem that is open is worth more than the others.
  const troubles = new Map<number, Trouble>();
  for (const finding of [...shown.problems]
    .reverse()
    .sort((a, b) => Number(a.id === chosen) - Number(b.id === chosen))) {
    for (const e of [...finding.evidence].sort((a, b) => Number(a.role === "cause") - Number(b.role === "cause"))) {
      if (e.role !== "context")
        troubles.set(Math.floor(e.at / HALF_HOUR) * HALF_HOUR, { finding, role: e.role, what: e.what });
    }
  }

  // Count back from now, and the rows end up on local days even when a clock
  // change made one of them an hour shorter.
  const current = Math.floor(now / HALF_HOUR) * HALF_HOUR;
  const rows = new Map<string, { at: number; column: number }[]>();
  for (let n = (DAYS + 1) * PER_DAY; n >= 0; n--) {
    const at = current - n * HALF_HOUR;
    const key = calendarDay(at);
    rows.set(key, [...(rows.get(key) ?? []), { at, column: halfHourOfDay(at) + 1 }]);
  }

  return (
    <section className="week" aria-label="How busy this PC was in the last seven days, and when things went wrong">
      <div className="days">
        {[...rows.values()].slice(-DAYS).map((cells) => {
          const name = day(cells[0]!.at, now);
          return (
            <div key={name} className="one-day">
              <span className="name" title={name}>
                {shortDay(cells[0]!.at, now)}
              </span>
              <div className="half-hours">
                {cells.map(({ at, column }) => {
                  const trouble = troubles.get(at);
                  const load = busy.get(at);
                  const style = { gridColumn: column, height: load === undefined ? undefined : height(load) };
                  if (!trouble)
                    return <span key={at} style={style} className={load === undefined ? "unknown" : "load"} />;
                  return (
                    <button
                      key={at}
                      type="button"
                      style={{ gridColumn: column }}
                      className={`${trouble.role}${trouble.finding.id === chosen ? " open" : ""}`}
                      title={`${name} ${clock(at)}. ${trouble.what}`}
                      aria-label={`${name} ${clock(at)}. ${trouble.what}. Show ${trouble.finding.headline}`}
                      onClick={() => choose(trouble.finding.id)}
                    />
                  );
                })}
              </div>
            </div>
          );
        })}
        <div className="one-day hours" aria-hidden="true">
          <span className="name" />
          <div>
            {["00:00", "06:00", "12:00", "18:00", "24:00"].map((hour) => (
              <span key={hour}>{hour}</span>
            ))}
          </div>
        </div>
      </div>
      <ul className="legend">
        <li className="load">How busy it was</li>
        <li className="cause">What started it</li>
        <li className="effect">What it broke</li>
        <li className="unknown">PC off, or not recorded</li>
      </ul>
    </section>
  );
}
