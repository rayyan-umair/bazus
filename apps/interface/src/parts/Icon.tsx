// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / parts / Icon
//  One small line drawing per screen, so the eye finds it before the word.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

const PATHS: Record<string, string> = {
  Problems: "M10 3.5 17.5 16.5H2.5ZM10 8.5v3.5M10 14.2v.1",
  Timeline: "M2.5 14.5 6.5 9l3 3 4-6.5 4 5M2.5 17.5h15",
  Processes: "M3 4.5h14v11H3ZM3 8h14M7 8v7.5",
  Events: "M5 2.5h7l3.5 3.5v11.5H5ZM12 2.5V6h3.5M7.5 10h5M7.5 13h5",
  Changes: "M4 6.5h10l-3-3M16 13.5H6l3 3",
  Compare: "M2.5 4.5h6v11h-6ZM11.5 4.5h6v11h-6Z",
  Office: "M2.5 5h7v5.5h-7ZM10.5 9.5h7V15h-7ZM6 10.5v4h4.5",
  Setup: "M3.5 10.5 8 15l8.5-9M3.5 4.5h7M3.5 7.5h4",
  Settings:
    "M10 7a3 3 0 1 0 0 6 3 3 0 0 0 0-6ZM10 2.5v2M10 15.5v2M2.5 10h2M15.5 10h2M4.7 4.7l1.4 1.4M13.9 13.9l1.4 1.4M4.7 15.3l1.4-1.4M13.9 6.1l1.4-1.4",
};

export function Icon({ name }: { name: string }) {
  const d = PATHS[name];
  if (!d) return null;
  return (
    <svg className="icon" width="18" height="18" viewBox="0 0 20 20" aria-hidden="true">
      <path d={d} fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}
