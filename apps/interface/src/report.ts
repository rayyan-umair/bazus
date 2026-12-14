// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / report
//  A problem as plain text, for a forum, a ticket or a friend.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import type { Finding } from "./api/types";
import { moment, sureness } from "./format";

/**
 * Plain text survives every place it might be pasted into. The last line is
 * the only advertisement Bazus has.
 */
export function report(finding: Finding, now: number): string {
  const evidence = finding.evidence.map(
    (e) => `${e.role === "cause" ? ">" : "-"} ${moment(e.at, now)}  ${e.what} (${e.source})`,
  );
  return [
    finding.headline,
    "",
    `${sureness[finding.confidence]}: ${finding.cause}`,
    finding.why,
    "",
    "Evidence:",
    ...evidence,
    "",
    `To try: ${finding.next_step}`,
    "",
    "Found by Bazus",
  ].join("\n");
}
