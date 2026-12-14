// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / screens / Events
//  What Windows wrote down, in plain words.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { useState } from "react";
import type { EventLine, Snapshot } from "../api/types";
import { clock, count, day, midSentence, moment, shortDay } from "../format";
import { Choice } from "../parts/Choice";
import { Message } from "../parts/Message";
import { Table, type Column } from "../parts/Table";
import { matches, Search, Toolbar } from "../parts/Toolbar";

type Filter = "all" | EventLine["kind"];
const KIND = { problem: "Problem", change: "Change", normal: "Normal activity" };
const idOf = (e: EventLine) => `${e.first_at} ${e.title}`;

export function Events({ shown }: { shown: Snapshot }) {
  const [filter, setFilter] = useState<Filter>("all");
  const [search, setSearch] = useState("");
  const [chosen, setChosen] = useState<string>();
  const [original, setOriginal] = useState<"explained" | "original">("explained");
  const now = shown.taken_at;

  if (shown.events.length === 0) {
    return <Message title="No events yet" text="Bazus reads the Windows logs every ten seconds. Give it a moment." />;
  }
  const rows = shown.events.filter(
    (e) =>
      (filter === "all" || e.kind === filter) &&
      matches(search, e.title, e.original.source, String(e.original.code), e.original.message),
  );
  const event = rows.find((e) => idOf(e) === chosen) ?? rows[0];
  const problems = shown.events.filter((e) => e.kind === "problem").length;

  const columns: Column<EventLine>[] = [
    { key: "lamp", label: "", className: "lamp-cell", cell: (e) => <span className={`lamp ${e.kind}`} /> },
    {
      key: "time",
      label: "Time",
      className: "num nowrap",
      sort: (e) => e.last_at,
      cell: (e) => (
        <>
          <span className="soft">{shortDay(e.last_at, now)}</span> {clock(e.last_at)}
        </>
      ),
    },
    { key: "what", label: "What happened", className: "fill strong", sort: (e) => e.title, cell: (e) => e.title },
    {
      key: "source",
      label: "Source",
      className: "soft wide-only",
      sort: (e) => e.original.source,
      cell: (e) => e.original.source,
    },
    {
      key: "id",
      label: "ID",
      className: "num soft wide-only",
      sort: (e) => e.original.code,
      cell: (e) => e.original.code,
    },
    { key: "times", label: "Times", className: "num", sort: (e) => e.count, cell: (e) => (e.count > 1 ? e.count : "") },
  ];

  return (
    <div className="screen stacked">
      <Toolbar
        title="Events"
        sum={`${count(shown.events.length, "entry", "entries")}, ${problems} of them problems. Repeats are folded.`}
      >
        <Search label="Find an event or ID" value={search} set={setSearch} />
        <Choice
          label="Show"
          options={[
            ["all", "All"],
            ["problem", "Problems"],
            ["change", "Changes"],
            ["normal", "Normal"],
          ]}
          chosen={filter}
          choose={setFilter}
        />
      </Toolbar>
      <Table
        label="Events"
        rows={rows}
        columns={columns}
        idOf={idOf}
        chosen={event && idOf(event)}
        choose={setChosen}
        order={{ key: "time", down: true }}
        empty="Nothing of this kind was recorded."
      />
      {event && (
        <article className="pane" aria-label={event.title}>
          <header className="pane-head">
            <div>
              <p className={`kind ${event.kind}`}>
                {KIND[event.kind]}, {midSentence(moment(event.last_at, now))}
                {event.count > 1 && `, ${count(event.count, "time")} since ${midSentence(moment(event.first_at, now))}`}
              </p>
              <h2>{event.title}</h2>
            </div>
            <Choice
              label="View"
              options={[
                ["explained", "Explained"],
                ["original", "Original"],
              ]}
              chosen={original}
              choose={setOriginal}
            />
          </header>
          <div className="pane-body">
            {original === "explained" ? <Explained event={event} now={now} /> : <Original event={event} />}
          </div>
        </article>
      )}
    </div>
  );
}

function Explained({ event, now }: { event: EventLine; now: number }) {
  return (
    <>
      <div className="main-column">
        <p className="why">{event.means}</p>
        <section>
          <h3>Does it matter?</h3>
          <p>{event.matters}</p>
        </section>
      </div>
      {event.near.length > 0 && (
        <div className="side-column">
          <h3>Part of the same story</h3>
          <ol className="evidence">
            {event.near.map((e) => (
              <li key={`${e.at}${e.what}`}>
                <time className={e.role}>
                  {day(e.at, now) !== day(event.last_at, now) && <span>{day(e.at, now)}</span>} {clock(e.at)}
                </time>
                <span className="what">{e.what}</span>
              </li>
            ))}
          </ol>
        </div>
      )}
    </>
  );
}

function Original({ event: { original } }: { event: EventLine }) {
  const facts: [string, string][] = [
    ["Source", original.source],
    ["Event ID", String(original.code)],
    ["Level", original.level],
    ["Time", new Date(original.at).toISOString()],
    ...(original.channel ? [["Log", original.channel] as [string, string]] : []),
    ...(original.message ? [["Message", original.message] as [string, string]] : []),
    ...Object.entries(original.fields ?? {}),
  ];
  return (
    <dl className="facts wide">
      {facts.map(([name, value]) => (
        <div key={name}>
          <dt>{name}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}
