// ═══════════════════════════════════════════════════════════════════════
//  bazus · tools / check-banners
//  Every source file introduces itself. This makes sure none forgets.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const kinds = [".rs", ".ts", ".tsx", ".css", ".mjs", ".ps1", ".sql"];
const skip = new Set([".git", "node_modules", "target", "dist", "gen"]);

// Git knows which files are ours. Without git (an unzipped copy), walk the folder.
function walk(folder) {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name);
    if (entry.isDirectory()) return skip.has(entry.name) ? [] : walk(path);
    return kinds.some((kind) => entry.name.endsWith(kind)) ? [path] : [];
  });
}

let files;
try {
  files = execFileSync("git", ["ls-files", "-z", ...kinds.map((kind) => `*${kind}`)], { stdio: ["ignore", "pipe", "ignore"] })
    .toString()
    .split("\0")
    .filter(Boolean);
} catch {
  files = walk(".");
}

// A line of ═, then "bazus · where", and a name before the next line of ═.
const banner = /^.{0,8}═{60,}\n.{0,4} *bazus · .+\n[\s\S]{1,400}?═{60,}/m;
const without = files.filter((file) => !banner.test(readFileSync(file, "utf8").replaceAll("\r", "").slice(0, 1200)));

if (without.length > 0) {
  console.error(`No banner in:\n  ${without.join("\n  ")}`);
  process.exit(1);
}
console.log(`${files.length} files, all introduced.`);
