// ═══════════════════════════════════════════════════════════════════════
//  bazus · tools / check-banners
//  Every source file introduces itself. This makes sure none forgets.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const files = execFileSync("git", ["ls-files", "-z", "*.rs", "*.ts", "*.tsx", "*.css", "*.mjs", "*.ps1", "*.sql"])
  .toString()
  .split("\0")
  .filter(Boolean);

// A line of ═, then "bazus · where", and a name before the next line of ═.
const banner = /^.{0,8}═{60,}\n.{0,4} *bazus · .+\n[\s\S]{1,400}?═{60,}/m;
const without = files.filter((file) => !banner.test(readFileSync(file, "utf8").replaceAll("\r", "").slice(0, 1200)));

if (without.length > 0) {
  console.error(`No banner in:\n  ${without.join("\n  ")}`);
  process.exit(1);
}
console.log(`${files.length} files, all introduced.`);
