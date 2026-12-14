// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / report.test
//  What people paste in public had better be right.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { expect, test, vi } from "vitest";
import type { Finding } from "./api/types";

vi.mock("#source", () => ({ source: { label: null, canTravel: false, timeZone: "UTC" } }));
const { report } = await import("./report");

test("the cause is marked, and the reasoning is included", () => {
  const at = Date.UTC(2026, 2, 9, 13, 52);
  const finding = {
    headline: "Print Spooler keeps crashing",
    cause: "The new driver is crashing it",
    confidence: "likely",
    why: "It started 14 minutes later.",
    next_step: "Roll it back.",
    evidence: [
      { at, what: "Driver changed", source: "Change history", role: "cause" },
      { at: at + 840_000, what: "It crashed", source: "Service Control Manager 7031", role: "effect" },
    ],
  } as Finding;
  const text = report(finding, at + 3_600_000);
  expect(text).toContain("Likely cause: The new driver is crashing it\nIt started 14 minutes later.");
  expect(text).toContain("> Today, 13:52  Driver changed (Change history)");
  expect(text).toContain("- Today, 14:06  It crashed (Service Control Manager 7031)");
});
