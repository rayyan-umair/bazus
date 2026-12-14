// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / screens / HotkeyPanel
//  Ctrl+Alt+B: what just happened?
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { useEffect } from "react";
import { source } from "../api";
import { Graph } from "../parts/Graph";
import { clock, sureness } from "../format";
import { useLoaded } from "../use";

const MINUTES = 60_000;

export function HotkeyPanel() {
  const load = useLoaded(async () => {
    const now = Date.now();
    return source.snapshot!({ from: now - 5 * MINUTES, to: now });
  }, "panel");
  useEffect(() => source.thisPc?.onNews(load.reload), [load.reload]);

  if (load.problem) return <div className="panel">{load.problem}</div>;
  if (!load.data) return <div className="panel">Looking</div>;

  const { timeline, problems, taken_at: now } = load.data;
  const latest = problems.find((p) => now - p.last_at < 10 * MINUTES);
  const busiest = (["disk", "cpu", "memory"] as const)
    .map((of) => ({ of, peak: Math.max(0, ...timeline.points.map((p) => p[of])) }))
    .sort((a, b) => b.peak - a.peak)[0]!;
  const name = { disk: "Disk", cpu: "Processor", memory: "Memory" }[busiest.of];

  return (
    <div className="panel">
      <p>Last 5 minutes</p>
      <h1>{latest?.cause ?? "Nothing stands out"}</h1>
      <Graph name={name} of={busiest.of} points={timeline.points} from={timeline.from} to={timeline.to} />
      {latest ? (
        <>
          <p className={`sure ${latest.confidence}`}>{sureness[latest.confidence]}</p>
          <ol className="evidence">
            {latest.evidence.slice(-4).map((e) => (
              <li key={`${e.at}${e.what}`}>
                <time className={e.role}>{clock(e.at)}</time>
                <span className="what">{e.what}</span>
              </li>
            ))}
          </ol>
        </>
      ) : (
        <p>If it still feels slow, give it two minutes. Some causes only show once they last.</p>
      )}
    </div>
  );
}
