// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / screens / Compare
//  "It works on her PC, but not on mine."
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { useState } from "react";
import { source } from "../api";
import type { ChangeKind, Comparison, Difference } from "../api/types";
import { count } from "../format";
import { Choice } from "../parts/Choice";

type Filter = "all" | "driver" | "app" | "service" | "setting";
/** Startup items and Windows itself sit with what people would look for. */
const GROUP: Record<ChangeKind, Filter> = {
  driver: "driver",
  windows_update: "setting",
  app: "app",
  service: "service",
  startup: "app",
  setting: "setting",
};
const KIND: Record<ChangeKind, string> = {
  driver: "Driver",
  windows_update: "Windows",
  app: "App",
  service: "Service",
  startup: "Startup item",
  setting: "Setting",
};

export function Compare() {
  const [comparison, setComparison] = useState<Comparison>();
  const [filter, setFilter] = useState<Filter>("all");
  const [problem, setProblem] = useState<string>();

  const choose = async () => {
    try {
      setProblem(undefined);
      setComparison((await source.compare!()) ?? comparison);
    } catch (error) {
      setProblem((error as Error).message);
    }
  };

  if (!comparison) {
    return (
      <div className="message">
        <h1>It works on another PC. Why not here?</h1>
        <p>
          On the PC that works, open Bazus and save a case file. Choose that file here, and you see only what is
          different: drivers, apps, services and settings.
        </p>
        {problem && <p role="alert">{problem}</p>}
        <button type="button" className="button main" onClick={() => void choose()}>
          {source.label ? "Compare with the PC next to it" : "Choose a case file"}
        </button>
      </div>
    );
  }

  const { here, there, differences } = comparison;
  const suspects = differences.filter((d) => d.suspected_of);
  const rows = differences.filter((d) => filter === "all" || GROUP[d.kind] === filter);
  return (
    <div className="office">
      <div className="intro row-of-two">
        <div>
          <h1>{differences.length === 0 ? "No differences" : count(differences.length, "difference")}</h1>
          <p>
            {suspects.length > 0
              ? `${count(suspects.length, "of them is", "of them are")} already suspected of a problem on this PC.`
              : differences.length === 0
                ? "Both PCs have the same drivers, apps, services and settings. The cause is somewhere else."
                : "None of them is linked to a problem yet. Start with drivers."}
          </p>
        </div>
        <button type="button" className="button" onClick={() => void choose()}>
          Choose another case
        </button>
      </div>
      {problem && <p role="alert">{problem}</p>}
      <Choice
        label="Show"
        options={[
          ["all", "Everything"],
          ["driver", "Drivers"],
          ["app", "Apps"],
          ["service", "Services"],
          ["setting", "Settings"],
        ]}
        chosen={filter}
        choose={setFilter}
      />
      <div className="scroll">
        <table className="differences">
          <thead>
            <tr>
              <th scope="col">What</th>
              <th scope="col">{here}</th>
              <th scope="col">{there}</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((d) => (
              <tr key={`${d.kind}${d.subject}`} className={d.suspected_of ? "suspect" : undefined}>
                <th scope="row">
                  {d.subject}
                  <span>{d.suspected_of ?? KIND[d.kind]}</span>
                </th>
                <Value of={d} side="here" />
                <Value of={d} side="there" />
              </tr>
            ))}
          </tbody>
        </table>
        {rows.length === 0 && <p>Nothing of this kind is different.</p>}
      </div>
    </div>
  );
}

function Value({ of, side }: { of: Difference; side: "here" | "there" }) {
  const value = of[side];
  return <td className={value === null ? "missing" : undefined}>{value ?? "Not there"}</td>;
}
