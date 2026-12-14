// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / parts / Chart
//  Three graphs and every app on one clock, to point at and pull apart.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//
// Everything in here shares one horizontal axis. That is the whole point:
// a crash, a disk at 100% and an app that just started, under one finger.

import { useId, useMemo, useRef, useState, type PointerEvent } from "react";
import type { Point, Track } from "../api/types";
import { clock } from "../format";

export interface Range {
  from: number;
  to: number;
}

interface Props {
  points: Point[];
  tracks: Track[];
  from: number;
  to: number;
  /** The stretch a chosen problem is about. */
  band?: (Range & { label: string }) | null;
  /** Called with the stretch somebody dragged across. */
  zoom: (range: Range) => void;
}

const METRICS = [
  ["cpu", "Processor"],
  ["memory", "Memory"],
  ["disk", "Disk"],
] as const;
type Metric = (typeof METRICS)[number][0];

const WIDTH = 1000;
const HEIGHT = 64;
/** Too narrow to mean anything: a click, not a drag. */
const SMALLEST_DRAG = 0.015;

export function Chart({ points, tracks, from, to, band, zoom }: Props) {
  const area = useRef<HTMLDivElement>(null);
  const [hover, setHover] = useState<number | null>(null);
  const [drag, setDrag] = useState<{ start: number; end: number } | null>(null);
  const uid = useId();

  const length = Math.max(to - from, 1);
  const place = (at: number) => (at - from) / length;
  const percent = (at: number) => `${Math.min(Math.max(place(at), 0), 1) * 100}%`;
  const shown = useMemo(() => points.filter((p) => p.at >= from && p.at <= to), [points, from, to]);
  const lanes = tracks.filter((t) => t.name !== "Changes");
  const changes = tracks.find((t) => t.name === "Changes")?.marks ?? [];
  const happenings = [
    ...lanes.flatMap((t) => t.marks.map((m) => ({ ...m, kind: "trouble" as const }))),
    ...changes.map((m) => ({ ...m, kind: "change" as const })),
  ].filter((m) => m.at >= from && m.at <= to);

  const fraction = (event: PointerEvent) => {
    const box = area.current!.getBoundingClientRect();
    return Math.min(Math.max((event.clientX - box.left) / box.width, 0), 1);
  };
  const down = (event: PointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    const f = fraction(event);
    setDrag({ start: f, end: f });
  };
  const move = (event: PointerEvent) => {
    const f = fraction(event);
    setHover(f);
    if (drag) setDrag({ ...drag, end: f });
  };
  const up = () => {
    if (drag && Math.abs(drag.end - drag.start) > SMALLEST_DRAG) {
      const [a, b] = [Math.min(drag.start, drag.end), Math.max(drag.start, drag.end)];
      zoom({ from: from + a * length, to: from + b * length });
    }
    setDrag(null);
  };

  const ticks = timeTicks(from, to);
  const hoverAt = hover === null ? null : from + hover * length;

  return (
    <section className="chart" aria-label="Processor, memory and disk, with what each app did">
      <div className="chart-body">
        {/* The shared layer: time lines, things that happened, the problem's stretch. */}
        <div className="chart-layer" aria-hidden="true">
          {ticks.map((at) => (
            <span key={at} className="grid-line" style={{ left: percent(at) }} />
          ))}
          {happenings.map((m) => (
            <span
              key={`${m.kind}${m.at}${m.what}`}
              className={`event-line ${m.kind}`}
              style={{ left: percent(m.at) }}
            />
          ))}
          {band && band.to >= from && band.from <= to && (
            <div
              className="focus"
              style={{ left: percent(band.from), width: `calc(${percent(band.to)} - ${percent(band.from)})` }}
            >
              <span>{band.label}</span>
            </div>
          )}
        </div>

        {METRICS.map(([of, name]) => (
          <MetricRow key={of} of={of} name={name} points={shown} place={place} uid={uid} />
        ))}

        <div className="lanes">
          {lanes.map((track) => (
            <div key={track.name} className="lane-row">
              <span className="row-name" title={track.name}>
                {track.name}
              </span>
              <div className="lane">
                {track.spans
                  .filter(([a, b]) => b >= from && a <= to)
                  .map(([a, b]) => (
                    <span
                      key={a}
                      className="span"
                      style={{ left: percent(a), width: `calc(${percent(b)} - ${percent(a)})` }}
                    />
                  ))}
                {track.marks
                  .filter((m) => m.at >= from && m.at <= to)
                  .map((m) => (
                    <span
                      key={`${m.at}${m.what}`}
                      className="dot"
                      style={{ left: percent(m.at) }}
                      role="img"
                      aria-label={`${clock(m.at)} ${m.what}`}
                    />
                  ))}
              </div>
            </div>
          ))}
          {changes.length > 0 && (
            <div className="lane-row">
              <span className="row-name">Changes</span>
              <div className="lane">
                {changes
                  .filter((m) => m.at >= from && m.at <= to)
                  .map((m) => (
                    <span
                      key={`${m.at}${m.what}`}
                      className="flag"
                      style={{ left: percent(m.at) }}
                      role="img"
                      aria-label={`${clock(m.at)} ${m.what}`}
                    />
                  ))}
              </div>
            </div>
          )}
        </div>

        <div className="axis" aria-hidden="true">
          {ticks.map((at) => (
            <span key={at} style={{ left: percent(at) }}>
              {clock(at)}
            </span>
          ))}
        </div>

        {/* On top of everything: where the pointer is, and what it is dragging. */}
        <div
          ref={area}
          className="chart-touch"
          onPointerDown={down}
          onPointerMove={move}
          onPointerUp={up}
          onPointerCancel={() => setDrag(null)}
          onPointerLeave={() => !drag && setHover(null)}
        >
          {drag && Math.abs(drag.end - drag.start) > 0.002 && (
            <div
              className="brush"
              style={{
                left: `${Math.min(drag.start, drag.end) * 100}%`,
                width: `${Math.abs(drag.end - drag.start) * 100}%`,
              }}
            />
          )}
          {hoverAt !== null && hover !== null && (
            <>
              <span className="crosshair" style={{ left: `${hover * 100}%` }} />
              <Readout
                at={hoverAt}
                left={hover}
                points={shown}
                lanes={lanes}
                happenings={happenings}
                near={length * 0.02}
              />
            </>
          )}
        </div>
      </div>
      <p className="chart-hint">Point at the chart to read it. Drag across it to zoom in.</p>
    </section>
  );
}

function MetricRow(props: { of: Metric; name: string; points: Point[]; place: (at: number) => number; uid: string }) {
  const { of, name, points, place, uid } = props;
  const values = points.map((p) => p[of]);
  const peak = Math.round(Math.max(0, ...values));
  const average = values.length ? Math.round(values.reduce((a, b) => a + b, 0) / values.length) : 0;
  const pieces = split(points);
  const gradient = `${uid}-${of}`.replace(/:/g, "");
  const xy = (p: Point): [number, number] => [place(p.at) * WIDTH, HEIGHT - 2 - (p[of] / 100) * (HEIGHT - 4)];
  const lines = pieces.map((piece) => smooth(piece.map(xy)));
  const areas = pieces.map((piece, n) => {
    const first = xy(piece[0]!);
    const last = xy(piece[piece.length - 1]!);
    return `${lines[n]}L${last[0].toFixed(1)} ${HEIGHT}L${first[0].toFixed(1)} ${HEIGHT}Z`;
  });

  return (
    <div className={`metric ${of}`}>
      <div className="row-name">
        <strong>{name}</strong>
        <span>{points.length ? `Peak ${peak}%, usually ${average}%` : "Not recorded"}</span>
      </div>
      <svg
        viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={`${name}, peak ${peak} percent`}
      >
        <defs>
          <linearGradient id={gradient} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="currentColor" stopOpacity="0.32" />
            <stop offset="1" stopColor="currentColor" stopOpacity="0.02" />
          </linearGradient>
        </defs>
        {[25, 50, 75].map((level) => (
          <path
            key={level}
            className="level"
            d={`M0 ${HEIGHT - 2 - (level / 100) * (HEIGHT - 4)}H${WIDTH}`}
            vectorEffect="non-scaling-stroke"
          />
        ))}
        <path d={areas.join("")} fill={`url(#${gradient})`} />
        <path className="line" d={lines.join("")} vectorEffect="non-scaling-stroke" />
      </svg>
    </div>
  );
}

interface Happening {
  at: number;
  what: string;
  kind: "trouble" | "change";
}

function Readout(props: {
  at: number;
  left: number;
  points: Point[];
  lanes: Track[];
  happenings: Happening[];
  near: number;
}) {
  const { at, left, points, lanes, happenings, near } = props;
  const point = nearest(points, at);
  const running = lanes.filter((t) => t.spans.some(([a, b]) => a <= at && at <= b)).map((t) => t.name);
  const close = happenings
    .filter((h) => Math.abs(h.at - at) <= near)
    .sort((a, b) => Math.abs(a.at - at) - Math.abs(b.at - at))
    .slice(0, 3);
  const flip = left > 0.62;

  return (
    <div className={flip ? "readout flip" : "readout"} style={{ left: `${left * 100}%` }}>
      <time>{clock(point?.at ?? at)}</time>
      {point &&
        METRICS.map(([of, name]) => (
          <div key={of} className={`reading ${of}`}>
            <span>{name}</span>
            <strong>{Math.round(point[of])}%</strong>
          </div>
        ))}
      {running.length > 0 && <p className="running">Running: {running.join(", ")}</p>}
      {close.map((h) => (
        <p key={`${h.at}${h.what}`} className={`happened ${h.kind}`}>
          <time>{clock(h.at)}</time> {h.what}
        </p>
      ))}
    </div>
  );
}

/** A sleeping PC has no samples. A line across the gap would invent an afternoon. */
function split(points: Point[]): Point[][] {
  if (points.length === 0) return [];
  const usual = (points[points.length - 1]!.at - points[0]!.at) / Math.max(points.length - 1, 1);
  const pieces: Point[][] = [[points[0]!]];
  for (const point of points.slice(1)) {
    const piece = pieces[pieces.length - 1]!;
    if (point.at - piece[piece.length - 1]!.at < Math.max(usual * 4, 150_000)) piece.push(point);
    else pieces.push([point]);
  }
  return pieces;
}

/**
 * A curve through every sample that never swings past them: monotone cubic,
 * after Fritsch and Carlson. A plain spline would draw a dip below zero or a
 * peak above a hundred that never happened.
 */
export function smooth(xy: [number, number][]): string {
  const n = xy.length;
  if (n === 0) return "";
  const f = (v: number) => v.toFixed(1);
  if (n < 3) return xy.map(([x, y], i) => `${i ? "L" : "M"}${f(x)} ${f(y)}`).join("");
  const slopes = xy.slice(1).map(([x, y], i) => (y - xy[i]![1]) / Math.max(x - xy[i]![0], 1e-6));
  const tangents = xy.map((_, i) => {
    if (i === 0) return slopes[0]!;
    if (i === n - 1) return slopes[n - 2]!;
    const [a, b] = [slopes[i - 1]!, slopes[i]!];
    return a * b <= 0 ? 0 : (2 * a * b) / (a + b);
  });
  let path = `M${f(xy[0]![0])} ${f(xy[0]![1])}`;
  for (let i = 0; i < n - 1; i++) {
    const [[x0, y0], [x1, y1]] = [xy[i]!, xy[i + 1]!];
    const third = (x1 - x0) / 3;
    path += `C${f(x0 + third)} ${f(y0 + tangents[i]! * third)} ${f(x1 - third)} ${f(y1 - tangents[i + 1]! * third)} ${f(x1)} ${f(y1)}`;
  }
  return path;
}

function nearest(points: Point[], at: number): Point | undefined {
  let [low, high] = [0, points.length - 1];
  if (high < 0) return undefined;
  while (high - low > 1) {
    const middle = (low + high) >> 1;
    if (points[middle]!.at < at) low = middle;
    else high = middle;
  }
  return Math.abs(points[low]!.at - at) <= Math.abs(points[high]!.at - at) ? points[low] : points[high];
}

const MINUTE = 60_000;
const STEPS = [1, 2, 5, 10, 15, 20, 30, 60, 120, 180, 360, 720, 1440].map((m) => m * MINUTE);

/** Round times, about six of them, whatever the stretch. */
export function timeTicks(from: number, to: number): number[] {
  const step = STEPS.find((s) => (to - from) / s <= 7) ?? STEPS[STEPS.length - 1]!;
  const ticks: number[] = [];
  for (let at = Math.ceil(from / step) * step; at <= to; at += step) ticks.push(at);
  return ticks;
}
