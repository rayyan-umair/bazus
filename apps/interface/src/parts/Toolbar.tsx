// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / parts / Toolbar
//  The name of the screen, how much is in it, and the ways to narrow it.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import type { ReactNode } from "react";

interface Props {
  title: string;
  /** One short line: how many, and of what. */
  sum?: ReactNode;
  children?: ReactNode;
}

export function Toolbar({ title, sum, children }: Props) {
  return (
    <div className="toolbar">
      <h1 id="title">{title}</h1>
      {sum && <p className="sum">{sum}</p>}
      {children && <div className="tools">{children}</div>}
    </div>
  );
}

interface SearchProps {
  label: string;
  value: string;
  set: (value: string) => void;
}

/** The one search box on a screen. "/" from anywhere gets you here. */
export function Search({ label, value, set }: SearchProps) {
  return (
    <label className="search">
      <span className="unseen">{label}</span>
      <input
        type="search"
        data-search
        placeholder={label}
        value={value}
        onChange={(e) => set(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape") set("");
        }}
      />
      <kbd aria-hidden="true">/</kbd>
    </label>
  );
}

/** Does any of these words appear in any of these texts? */
export function matches(search: string, ...texts: (string | null | undefined)[]): boolean {
  const wanted = search.trim().toLowerCase();
  return wanted === "" || texts.some((text) => text?.toLowerCase().includes(wanted));
}
