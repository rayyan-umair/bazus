// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / screens / Processes
//  Task Manager, if it introduced everybody.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { useState, type CSSProperties } from "react";
import { source } from "../api";
import type { ProcessLine, Snapshot } from "../api/types";
import { count, memory, speed } from "../format";
import { Table, type Column } from "../parts/Table";
import { matches, Search, Toolbar } from "../parts/Toolbar";
import { useEvery, useLoaded } from "../use";

type Measure = "cpu" | "memory_mb" | "io_mb_s";

export function Processes({ shown }: { shown: Snapshot }) {
  const pc = source.thisPc;
  // A case file shows the processes of back then. This PC shows those of now.
  const live = useLoaded<ProcessLine[]>(async () => (pc ? pc.liveProcesses() : shown.processes), shown.pc);
  useEvery(2_000, live.reload, Boolean(pc));

  const [search, setSearch] = useState("");
  const [chosen, setChosen] = useState<string>();

  const all = live.data ?? shown.processes;
  const rows = all.filter((p) => matches(search, p.title, p.name, p.what));
  const odd = all.filter((p) => p.worth_a_look);
  const process = all.find((p) => p.name === chosen) ?? odd[0] ?? rows[0];

  // Task Manager's habit, and a good one: the busier the cell, the warmer.
  const most = (of: Measure) => Math.max(...all.map((p) => p[of]), 0.001);
  const top = { cpu: Math.max(most("cpu"), 25), memory_mb: most("memory_mb"), io_mb_s: Math.max(most("io_mb_s"), 5) };
  const heat = (p: ProcessLine, of: Measure, text: string) => (
    <span className="heat" style={{ "--heat": Math.min(p[of] / top[of], 1).toFixed(2) } as CSSProperties}>
      {text}
    </span>
  );
  const total = (of: Measure) => all.reduce((sum, p) => sum + p[of], 0);

  const columns: Column<ProcessLine>[] = [
    {
      key: "name",
      label: "Name",
      className: "fill",
      sort: (p) => p.title.toLowerCase(),
      cell: (p) => (
        <span className="name-cell">
          <strong>{p.title}</strong>
          {p.worth_a_look && <mark>Worth a look</mark>}
          <span className="soft">{p.what ?? p.name}</span>
        </span>
      ),
    },
    {
      key: "count",
      label: "Processes",
      className: "num soft wide-only",
      sort: (p) => p.pids.length,
      cell: (p) => p.pids.length,
    },
    {
      key: "cpu",
      label: `Processor ${Math.round(total("cpu"))}%`,
      className: "num heat-cell",
      sort: (p) => p.cpu,
      cell: (p) => heat(p, "cpu", `${p.cpu.toFixed(1)}%`),
    },
    {
      key: "memory",
      label: `Memory ${memory(total("memory_mb"))}`,
      className: "num heat-cell",
      sort: (p) => p.memory_mb,
      cell: (p) => heat(p, "memory_mb", memory(p.memory_mb)),
    },
    {
      key: "disk",
      label: "Disk",
      className: "num heat-cell",
      sort: (p) => p.io_mb_s,
      cell: (p) => heat(p, "io_mb_s", speed(p.io_mb_s)),
    },
    {
      key: "handles",
      label: "Handles",
      className: "num soft wide-only",
      sort: (p) => p.handles,
      cell: (p) => p.handles.toLocaleString("en"),
    },
  ];

  return (
    <div className="screen beside">
      <Toolbar
        title="Processes"
        sum={
          <>
            {count(all.length, "app and service", "apps and services")} running
            {odd.length > 0 && `, ${count(odd.length, "is", "are")} worth a look`}
            {pc ? ". Updates every 2 seconds." : "."}
          </>
        }
      >
        <Search label="Find a process" value={search} set={setSearch} />
      </Toolbar>
      <Table
        label="Processes"
        rows={rows}
        columns={columns}
        idOf={(p) => p.name}
        chosen={process?.name}
        choose={setChosen}
        order={{ key: "memory", down: true }}
        rowClass={(p) => (p.worth_a_look ? "odd" : undefined)}
        empty="Nothing with that name is running. If it already closed, look in Events."
      />
      {process && <Detail key={process.name} process={process} />}
    </div>
  );
}

function Detail({ process }: { process: ProcessLine }) {
  const pc = source.thisPc;
  const main = process.pids[0]!;
  const identity = useLoaded(async () => (pc ? pc.identify(main) : null), String(main));
  const [sure, setSure] = useState(false);
  const [result, setResult] = useState<string>();

  const end = async () => {
    // Asking twice is the whole safety net. Bazus never ends anything itself.
    if (!sure) return setSure(true);
    setSure(false);
    try {
      await pc!.endTask(process.pids, process.name);
      setResult(`${process.title} was ended.`);
    } catch (error) {
      setResult((error as Error).message);
    }
  };

  return (
    <aside className="pane side-pane" aria-label={process.title}>
      <div>
        <p className={process.worth_a_look ? "sure likely" : "sure unknown"}>
          {process.worth_a_look ? "Worth a look" : "Nothing unusual found"}
        </p>
        <h2>{process.title}</h2>
        <p>{process.worth_a_look ?? process.what ?? identity.data?.description ?? "Bazus does not know this one."}</p>
      </div>
      {process.started_by.length > 0 && (
        <div>
          <h3>What started it</h3>
          <ol className="family">
            {[...process.started_by, process.title].map((name, depth) => (
              <li key={`${depth}${name}`} style={{ paddingLeft: depth * 20 }}>
                {name}
              </li>
            ))}
          </ol>
        </div>
      )}
      <dl className="facts">
        <Fact name="File" value={process.name} />
        {process.pids.length > 1 && <Fact name="Processes" value={String(process.pids.length)} />}
        <Fact name="Open handles" value={process.handles.toLocaleString("en")} />
        {identity.data && <Fact name="Location" value={identity.data.path} />}
        {identity.data?.company && <Fact name="Says it is from" value={identity.data.company} />}
      </dl>
      {pc && process.can_end && (
        <div className="actions">
          {sure && <p className="careful">Ending it now loses any unsaved work.</p>}
          {result && <p role="status">{result}</p>}
          <div className="buttons">
            <button type="button" className="button" onClick={() => void end()}>
              {sure ? "End it anyway" : "End task"}
            </button>
            {sure && (
              <button type="button" className="button" onClick={() => setSure(false)}>
                Keep it
              </button>
            )}
          </div>
        </div>
      )}
    </aside>
  );
}

function Fact({ name, value }: { name: string; value: string }) {
  return (
    <div>
      <dt>{name}</dt>
      <dd>{value}</dd>
    </div>
  );
}
