// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / source.d
//  Tells TypeScript what hides behind #source.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

declare module "#source" {
  export const source: import("./api/source").Source;
}
