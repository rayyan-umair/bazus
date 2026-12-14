// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / parts / Vitals
//  Processor, memory and disk, small enough to live beside everything.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import type { Point } from "../api/types";

const SHOWN = 60;
const WIDTH = 120;
const HEIGHT = 22;

export function Vitals({ points }: { points: Point[] }) {
  const recent = points.slice(-SHOWN);
  if (recent.length < 2) return null;
  const x = (n: number) => ((n / (recent.length - 1)) * WIDTH).toFixed(1);
  const y = (value: number) => (HEIGHT - 1 - (value / 100) * (HEIGHT - 2)).toFixed(1);

  return (
    <dl className="vitals" aria-label="The latest readings">
      {(
        [
          ["cpu", "Processor"],
          ["memory", "Memory"],
          ["disk", "Disk"],
        ] as const
      ).map(([of, name]) => {
        const line = recent.map((p, n) => `${n === 0 ? "M" : "L"}${x(n)} ${y(p[of])}`).join("");
        return (
          <div key={of} className={of}>
            <dt>{name}</dt>
            <dd>{Math.round(recent[recent.length - 1]![of])}%</dd>
            <svg viewBox={`0 0 ${WIDTH} ${HEIGHT}`} preserveAspectRatio="none" aria-hidden="true">
              <path className="area" d={`${line}L${WIDTH} ${HEIGHT}L0 ${HEIGHT}Z`} />
              <path className="line" d={line} vectorEffect="non-scaling-stroke" />
            </svg>
          </div>
        );
      })}
    </dl>
  );
}
