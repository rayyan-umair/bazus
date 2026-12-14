// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / screens / Timeline
//  Task Manager above, Event Viewer below, one clock.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { useEffect, useState } from "react";
import { source, type Range } from "../api";
import type { Finding, Snapshot } from "../api/types";
import { appName, clock, day, midSentence, moment, sureness } from "../format";
import { Choice } from "../parts/Choice";
import { EvidenceList } from "../parts/EvidenceList";
import { Chart } from "../parts/Chart";
import { Toolbar } from "../parts/Toolbar";

const HOUR = 3_600_000;
const MOST_MOMENTS = 5;

interface Props {
  shown: Snapshot;
  focus?: string;
  setFocus: (finding: string | undefined) => void;
  setRange: (range?: Range) => void;
}

/** The stretch a finding is about, never so short that it cannot be seen. */
function stretch(finding: Finding): Range {
  const times = finding.evidence.map((e) => e.at);
  return { from: Math.min(...times), to: Math.max(...times, finding.last_at) };
}

function withRoom({ from, to }: Range, now: number): Range {
  const start = Math.max(from, to - 24 * HOUR);
  const room = Math.max((to - start) * 0.15, 10 * 60_000);
  return { from: start - room, to: Math.min(to + room, now) };
}

export function Timeline({ shown, focus, setFocus, setRange }: Props) {
  const { timeline, problems, taken_at: now } = shown;
  const { from, to } = timeline;
  const visible = (f: Finding) => f.last_at >= from && f.last_at <= to;
  const moments = problems.filter((f) => source.canTravel || visible(f)).slice(0, MOST_MOMENTS);
  const chosen = problems.find((f) => f.id === focus) ?? moments.find(visible);

  // Asked for something outside the picture? Move the picture.
  const outside = source.canTravel && chosen && !visible(chosen);
  useEffect(() => {
    if (outside && chosen) setRange(withRoom(stretch(chosen), now));
    // Only a new choice should move the picture, not every fresh snapshot.
  }, [outside, chosen?.id]); // eslint-disable-line react-hooks/exhaustive-deps

  const band = chosen && visible(chosen) ? stretch(chosen) : null;

  // A drag across the chart zooms in. This PC fetches the stretch afresh, in
  // finer detail; a case file or the demo only narrows what it already has.
  const [view, setView] = useState<Range | null>(null);
  useEffect(() => setView(null), [from, to]);
  const { from: shownFrom, to: shownTo } = view ?? { from, to };
  const zoomTo = (range: Range) => (source.canTravel ? setRange(range) : setView(range));

  const choose = (id: string) => {
    const finding = problems.find((f) => f.id === id);
    setFocus(id);
    setView(null);
    if (source.canTravel && finding) setRange(withRoom(stretch(finding), now));
  };
  const jump = (length: number) => {
    setFocus(undefined);
    setRange({ from: now - length, to: now });
  };

  return (
    <div className="screen stacked timeline">
      <Toolbar
        title="Timeline"
        sum={`${clock(shownFrom)} to ${clock(shownTo)}, ${
          day(shownFrom, now) === day(shownTo, now)
            ? midSentence(day(shownTo, now))
            : `from ${midSentence(moment(shownFrom, now))}`
        }`}
      >
        {view && (
          <button type="button" className="button" onClick={() => setView(null)}>
            Show all
          </button>
        )}
        {moments.length > 0 && (
          <Choice
            strong
            label="Moments"
            options={moments.map((f) => [f.id, f.subject === "Disk" ? "Slowdown" : appName(f.subject)] as const)}
            chosen={chosen?.id ?? null}
            choose={choose}
          />
        )}
        {source.canTravel && (
          <Choice
            label="Stretch of time"
            options={[
              [String(HOUR), "1 hour"],
              [String(6 * HOUR), "6 hours"],
              [String(24 * HOUR), "24 hours"],
            ]}
            chosen={null}
            choose={(length) => jump(Number(length))}
          />
        )}
      </Toolbar>

      <Chart
        points={timeline.points}
        tracks={timeline.tracks}
        from={shownFrom}
        to={shownTo}
        band={band && { ...band, label: chosen!.headline }}
        zoom={zoomTo}
      />

      {chosen && visible(chosen) && (
        <article className="pane" aria-live="polite" aria-label={chosen.headline}>
          <header className="pane-head">
            <div>
              <p className={`sure ${chosen.confidence}`}>{sureness[chosen.confidence]}</p>
              <h2>{chosen.cause}</h2>
            </div>
          </header>
          <div className="pane-body">
            <div className="main-column">
              <EvidenceList evidence={chosen.evidence} now={now} />
            </div>
            <div className="side-column">
              <p>{chosen.why}</p>
            </div>
          </div>
        </article>
      )}
    </div>
  );
}
