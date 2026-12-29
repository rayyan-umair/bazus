// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / screens / Changes
//  It worked until something changed. What was it?
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { useState } from "react";
import type { Change, ChangeKind, ChangeLine, Moment, Snapshot } from "../api/types";
import { count, midSentence, moment, when } from "../format";
import { Choice } from "../parts/Choice";
import { Message } from "../parts/Message";
import { Table, type Column } from "../parts/Table";
import { matches, Search, Toolbar } from "../parts/Toolbar";

const KIND: Record<ChangeKind, string> = {
  driver: "Driver",
  windows_update: "Windows update",
  app: "App",
  service: "Service",
  startup: "Startup",
  setting: "Setting",
};
const idOf = (c: Change) => `${c.at} ${c.kind} ${c.subject}`;

export function changeTitle({ subject, before, after }: Change): string {
  if (before === undefined) return `${subject} was added`;
  return after === undefined ? `${subject} was removed` : `${subject} changed`;
}

type Show = "all" | "linked" | ChangeKind;

export function Changes({ shown }: { shown: Snapshot }) {
  const [chosen, setChosen] = useState<string>();
  const [search, setSearch] = useState("");
  const [show, setShow] = useState<Show>("all");
  const { changes, taken_at: now } = shown;

  if (changes.length === 0) {
    return (
      <Message
        title="Nothing has changed"
        text="Bazus compares drivers, updates, apps, services, startup items and key settings every two minutes."
      />
    );
  }
  const rows = changes.filter(
    (c) =>
      (show === "all" || (show === "linked" ? Boolean(c.blamed_for) : c.kind === show)) &&
      matches(search, c.subject, c.before, c.after, c.blamed_for),
  );
  const change = rows.find((c) => idOf(c) === chosen) ?? rows.find((c) => c.blamed_for) ?? rows[0];
  const blamed = changes.filter((c) => c.blamed_for).length;

  const columns: Column<ChangeLine>[] = [
    {
      key: "lamp",
      label: "",
      className: "lamp-cell",
      cell: (c) => <span className={c.blamed_for ? "lamp likely" : "lamp quiet"} />,
    },
    { key: "what", label: "What changed", className: "strong", sort: (c) => c.subject, cell: changeTitle },
    {
      key: "kind",
      label: "Type",
      className: "soft nowrap wide-only",
      sort: (c) => KIND[c.kind],
      cell: (c) => KIND[c.kind],
    },
    { key: "before", label: "Before", className: "soft wide-only", cell: (c) => c.before ?? "Not there" },
    {
      key: "after",
      label: "After",
      // A startup command can be very long; the pane shows it whole.
      className: "clip",
      cell: (c) => <span title={c.after ?? undefined}>{c.after ?? "Gone"}</span>,
    },
    {
      key: "when",
      label: "When",
      className: "num nowrap",
      sort: (c) => c.at,
      cell: (c) => (
        <>
          {c.not_before && <span className="soft">by </span>}
          {when(c.at, now)}
        </>
      ),
    },
    {
      key: "linked",
      label: "Linked to",
      className: "fill soft wide-only",
      sort: (c) => c.blamed_for ?? "",
      cell: (c) => c.blamed_for ?? "",
    },
  ];

  return (
    <div className="screen stacked">
      <Toolbar
        title="Changes"
        sum={`${count(changes.length, "change")}, ${blamed === 0 ? "none" : blamed} linked to a problem`}
      >
        <Search label="Find a change" value={search} set={setSearch} />
        <Choice
          label="Show"
          options={[
            ["all", "All"],
            ["linked", "Linked"],
            ["driver", "Drivers"],
            ["app", "Apps"],
            ["windows_update", "Updates"],
            ["service", "Services"],
          ]}
          chosen={show}
          choose={setShow}
        />
      </Toolbar>
      <Table
        label="Changes"
        rows={rows}
        columns={columns}
        idOf={idOf}
        chosen={change && idOf(change)}
        choose={setChosen}
        order={{ key: "when", down: true }}
        empty={
          changes.length === 0
            ? "Nothing has changed since Bazus started: no driver, update, app, service or setting."
            : "No change matches. Clear the search, or show all."
        }
      />
      {change && <ChangeDetail change={change} now={now} />}
    </div>
  );
}

function ChangeDetail({ change, now }: { change: ChangeLine; now: Moment }) {
  return (
    <article className="pane" aria-label={changeTitle(change)}>
      <header className="pane-head">
        <div>
          <p className={change.blamed_for ? "sure likely" : "sure unknown"}>
            {KIND[change.kind]}, {change.blamed_for ? "linked to a problem" : "no problem linked"}
          </p>
          <h2>{changeTitle(change)}</h2>
        </div>
      </header>
      <div className="pane-body">
        <div className="main-column">
          <div className={change.blamed_for ? "compare blamed" : "compare"}>
            <div>
              <h3>Before</h3>
              <p>{change.before || "It was not there"}</p>
            </div>
            <div>
              <h3>After</h3>
              <p>{change.after === undefined ? "It is gone" : change.after || "Added"}</p>
            </div>
          </div>
        </div>
        <div className="side-column">
          <section>
            <h3>When</h3>
            <p>
              {change.not_before
                ? `Some time between ${midSentence(moment(change.not_before, now))} and ${midSentence(moment(change.at, now))}. Bazus was not running in between.`
                : moment(change.at, now)}
            </p>
          </section>
          <section>
            <h3>What followed</h3>
            <p>
              {change.blamed_for
                ? `${change.blamed_for}. Open Problems to see the evidence and how to undo this.`
                : "Nothing went wrong afterwards that Bazus can connect to it. There is no reason to undo it."}
            </p>
          </section>
        </div>
      </div>
    </article>
  );
}
