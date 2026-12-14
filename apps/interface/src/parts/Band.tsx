// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / parts / Band
//  A steady line, until something shakes it.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import type { Evidence } from "../api/types";

/** Quiet time shown before the first thing happened, so "normal" can be seen. */
const BEFORE = 0.16;
const WIDTH = 1000;
const MIDDLE = 22;

export function Band({ evidence }: { evidence: Evidence[] }) {
  const first = evidence[0]!.at;
  const length = evidence[evidence.length - 1]!.at - first;
  const place = (at: number) => BEFORE + (length > 0 ? (at - first) / length : 0.5) * (0.97 - BEFORE);
  // Context is true but innocent. The line shakes from the cause on, or, when
  // nobody knows the cause, from the first thing that went wrong.
  const stray = evidence.find((e) => e.role === "cause") ?? evidence.find((e) => e.role === "effect") ?? evidence[0]!;
  const start = place(stray.at) * WIDTH;
  const shocks = evidence.filter((e) => e.role === "effect").map((e) => place(e.at) * WIDTH);

  // The shaking is strongest at each thing that broke, and dies down between.
  let shaken = `M${start.toFixed(0)} ${MIDDLE}`;
  for (let x = start + 5, up = true; x < WIDTH; x += 5, up = !up) {
    const nearest = Math.min(...shocks.map((shock) => Math.abs(shock - x)), 400);
    const swing = 1.5 + 15 * Math.exp(-nearest / 22);
    shaken += `L${x.toFixed(0)} ${(MIDDLE + (up ? -swing : swing)).toFixed(1)}`;
  }

  return (
    <div className="band-line" aria-hidden="true">
      <svg viewBox={`0 0 ${WIDTH} 44`} preserveAspectRatio="none">
        <path className="steady" d={`M0 ${MIDDLE}H${start.toFixed(0)}`} vectorEffect="non-scaling-stroke" />
        <path className="shaken" d={shaken} vectorEffect="non-scaling-stroke" />
      </svg>
      {evidence.map((e, n) => (
        <span key={n} className={`point ${e.role}`} style={{ left: `${place(e.at) * 100}%` }} />
      ))}
    </div>
  );
}
