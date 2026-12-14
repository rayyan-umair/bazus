// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / use
//  Loading things, in one place.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { useCallback, useEffect, useRef, useState } from "react";

export interface Loaded<T> {
  data: T | null;
  problem: string | null;
  reload: () => void;
}

/**
 * Runs `load` now, when `key` changes, and whenever asked again.
 *
 * Answers can arrive in a different order than they were asked for. Only the
 * newest question may change the screen.
 */
export function useLoaded<T>(load: () => Promise<T>, key: string): Loaded<T> {
  const [data, setData] = useState<T | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const newest = useRef(0);
  const latestLoad = useRef(load);
  latestLoad.current = load;

  const reload = useCallback(() => {
    const mine = ++newest.current;
    latestLoad.current().then(
      (value) => {
        if (mine !== newest.current) return;
        setData(value);
        setProblem(null);
      },
      (error: Error) => {
        if (mine === newest.current) setProblem(error.message);
      },
    );
  }, []);

  useEffect(() => {
    reload();
    // Leaving the screen makes every answer still on its way an old one.
    return () => void newest.current++;
  }, [reload, key]);

  return { data, problem, reload };
}

/** Runs something every few milliseconds, but only while somebody can see it. */
export function useEvery(milliseconds: number, action: () => void, active = true) {
  const latest = useRef(action);
  latest.current = action;
  useEffect(() => {
    if (!active) return;
    const timer = setInterval(() => {
      if (!document.hidden) latest.current();
    }, milliseconds);
    return () => clearInterval(timer);
  }, [milliseconds, active]);
}
