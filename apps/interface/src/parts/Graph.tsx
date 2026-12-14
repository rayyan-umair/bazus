// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / parts / Graph
//  One line, zero to a hundred percent.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import type { Point } from "../api/types";

interface Props {
  name: string;
  points: Point[];
  of: "cpu" | "memory" | "disk";
  from: number;
  to: number;
}

const WIDTH = 1000;
const HEIGHT = 68;

export function Graph({ name, points, of, from, to }: Props) {
  // A PC that was asleep has no samples. Drawing a line across that gap would
  // invent an afternoon that never happened, so the line is broken instead.
  const usual = (to - from) / 60;
  const pieces: Point[][] = [];
  for (const point of points) {
    const piece = pieces[pieces.length - 1];
    const last = piece?.[piece.length - 1];
    if (piece && last && point.at - last.at < Math.max(usual, 150_000)) piece.push(point);
    else pieces.push([point]);
  }
  const x = (at: number) => (((at - from) / (to - from)) * WIDTH).toFixed(1);
  const y = (value: number) => (HEIGHT - 2 - (value / 100) * (HEIGHT - 4)).toFixed(1);
  const line = (piece: Point[]) => piece.map((p, n) => `${n === 0 ? "M" : "L"}${x(p.at)} ${y(p[of])}`).join("");
  const area = (piece: Point[]) =>
    `${line(piece)}L${x(piece[piece.length - 1]!.at)} ${HEIGHT}L${x(piece[0]!.at)} ${HEIGHT}Z`;
  const peak = Math.round(points.reduce((most, p) => Math.max(most, p[of]), 0));

  return (
    <div className="graph">
      <div className="name">
        <strong>{name}</strong>
        <span>{points.length > 0 ? `Peak ${peak}%` : "Not recorded"}</span>
      </div>
      <svg
        className={of}
        viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={`${name}, peak ${peak} percent`}
      >
        <path className="area" d={pieces.map(area).join("")} />
        <path className="line" d={pieces.map(line).join("")} vectorEffect="non-scaling-stroke" />
      </svg>
    </div>
  );
}
