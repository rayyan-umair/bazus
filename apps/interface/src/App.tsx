// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / App
//  The frame around every screen.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { useEffect, useRef, useState } from "react";
import { source, type Range } from "./api";
import type { Finding, Snapshot } from "./api/types";
import { Icon } from "./parts/Icon";
import { Logo } from "./parts/Logo";
import { Message } from "./parts/Message";
import { Vitals } from "./parts/Vitals";
import { Changes } from "./screens/Changes";
import { Compare } from "./screens/Compare";
import { Events } from "./screens/Events";
import { Office } from "./screens/Office";
import { Problems } from "./screens/Problems";
import { Processes } from "./screens/Processes";
import { Settings } from "./screens/Settings";
import { Setup } from "./screens/Setup";
import { Timeline } from "./screens/Timeline";
import { clock, gap, midSentence, moment } from "./format";
import { useEvery, useLoaded } from "./use";

const PC_SCREENS = ["Problems", "Timeline", "Processes", "Events", "Changes"] as const;
type Screen = (typeof PC_SCREENS)[number] | "Compare" | "Office" | "Settings" | "Setup";

const SCREENS: Screen[] = [
  ...(source.snapshot ? PC_SCREENS : []),
  ...(source.compare ? (["Compare"] as const) : []),
  ...(source.office ? (["Office"] as const) : []),
  ...(source.thisPc ? (["Settings"] as const) : []),
  // On a PC, setup opens by itself the first time and from Settings later.
  // The demo has no Settings, so it gets its own way in.
  ...(source.setup?.pretend ? (["Setup"] as const) : []),
];

/** The screen open when Bazus was last closed. Storage can be missing or full. */
const LAST = "bazus.screen";
function lastScreen(): Screen {
  try {
    const saved = localStorage.getItem(LAST) as Screen | null;
    if (saved && saved !== "Setup" && SCREENS.includes(saved)) return saved;
  } catch {
    /* No storage here: start at the top. */
  }
  return SCREENS[0]!;
}

/** Puts the keyboard in the new screen's main list, so the arrows work at once. */
function focusList() {
  requestAnimationFrame(() => document.querySelector<HTMLElement>("main .table")?.focus({ preventScroll: true }));
}

export function App() {
  const [screen, setScreenNow] = useState<Screen>(lastScreen);
  const [wizard, setWizard] = useState(Boolean(source.setup) && location.hash === "#setup");
  const wizardOpen = useRef(wizard);
  wizardOpen.current = wizard;
  const current = useRef(screen);
  current.current = screen;
  const setScreen = (name: Screen) => {
    if (name === "Setup") return setWizard(true);
    setScreenNow(name);
    try {
      localStorage.setItem(LAST, name);
    } catch {
      /* Remembering is a convenience, never a requirement. */
    }
  };

  useEffect(() => {
    const setup = source.setup;
    if (!setup || setup.pretend) return;
    setup.status().then(
      (status) => !status.done && setWizard(true),
      () => {},
    );
  }, []);
  const [range, setRange] = useState<Range>();
  const [focus, setFocus] = useState<string>();
  const load = useLoaded<Snapshot | null>(
    async () => (source.snapshot ? source.snapshot(range) : null),
    range ? `${range.from}-${range.to}` : "opening",
  );

  // The recorder says when it has news. Once a minute is the safety net.
  useEffect(() => source.thisPc?.onNews(load.reload), [load.reload]);
  useEvery(60_000, load.reload, Boolean(source.thisPc));

  // "/" or Ctrl+F finds, the number keys change screens, and Ctrl+Tab steps
  // through them, as long as nobody is typing.
  useEffect(() => {
    const find = (event: KeyboardEvent) => {
      const search = document.querySelector<HTMLInputElement>("[data-search]");
      if (!search) return;
      event.preventDefault();
      search.focus();
      search.select();
    };
    const press = (event: KeyboardEvent) => {
      if (wizardOpen.current) return;
      if (event.ctrlKey && !event.altKey && event.key.toLowerCase() === "f") return find(event);
      if (event.ctrlKey && event.key === "Tab") {
        event.preventDefault();
        const here = SCREENS.indexOf(current.current);
        const step = event.shiftKey ? SCREENS.length - 1 : 1;
        let next = SCREENS[(here + step) % SCREENS.length]!;
        if (next === "Setup") next = SCREENS[(here + 2 * step) % SCREENS.length]!;
        setScreen(next);
        return focusList();
      }
      const typing = (event.target as HTMLElement).closest("input, textarea, select, [contenteditable]");
      if (typing || event.ctrlKey || event.metaKey || event.altKey) return;
      if (event.key === "/") return find(event);
      const number = Number(event.key);
      if (number >= 1 && number <= SCREENS.length) {
        setScreen(SCREENS[number - 1]!);
        focusList();
      }
    };
    window.addEventListener("keydown", press);
    return () => window.removeEventListener("keydown", press);
  }, []);

  const showOnTimeline = (finding: Finding) => {
    setFocus(finding.id);
    setScreen("Timeline");
  };

  const shown = load.data;
  // An hour without a single sample, while this window is open: say so, instead
  // of claiming to record.
  const newest = shown?.week.at(-1)?.at;
  const silent = Boolean(source.thisPc) && shown && newest !== undefined && shown.taken_at - newest > 90 * 60_000;
  const counts: Partial<Record<Screen, number>> = shown
    ? {
        Problems: shown.problems.length,
        Processes: shown.processes.length,
        Events: shown.events.length,
        Changes: shown.changes.length,
      }
    : {};

  if (wizard && source.setup) {
    return (
      <Setup
        setup={source.setup}
        close={() => {
          setWizard(false);
          if (location.hash === "#setup") history.replaceState(null, "", location.pathname + location.search);
          load.reload();
        }}
      />
    );
  }

  return (
    <div className="window">
      <aside className="side">
        <Logo />
        <nav aria-label="Screens">
          {SCREENS.map((name, n) => (
            <button
              key={name}
              type="button"
              aria-current={name === screen ? "page" : undefined}
              aria-keyshortcuts={String(n + 1)}
              title={`${name} (${n + 1})`}
              onClick={() => setScreen(name)}
            >
              <span className="item">
                <Icon name={name} />
                {name}
              </span>
              {counts[name] !== undefined && (
                <span className={name === "Problems" && counts[name] ? "count lit" : "count"}>{counts[name]}</span>
              )}
            </button>
          ))}
        </nav>
        {shown && <Vitals points={shown.timeline.points} />}
      </aside>
      <main>
        {load.problem && <Message title="Bazus could not read its history" text={load.problem} retry={load.reload} />}
        {screen === "Compare" && <Compare />}
        {screen === "Office" && <Office />}
        {screen === "Settings" && <Settings reload={load.reload} openSetup={() => setWizard(true)} />}
        {!shown && !load.problem && (PC_SCREENS as readonly string[]).includes(screen) && (
          <p className="loading" role="status">
            Reading the history…
          </p>
        )}
        {shown && (
          <>
            {screen === "Problems" && <Problems shown={shown} showOnTimeline={showOnTimeline} reload={load.reload} />}
            {screen === "Timeline" && <Timeline shown={shown} focus={focus} setFocus={setFocus} setRange={setRange} />}
            {screen === "Processes" && <Processes shown={shown} />}
            {screen === "Events" && <Events shown={shown} />}
            {screen === "Changes" && <Changes shown={shown} />}
          </>
        )}
      </main>
      <footer className="status">
        <span className={source.label || silent ? "state" : "state on"}>
          {source.label ?? (silent ? "Not recording" : source.office ? "Office" : "Recording")}
        </span>
        {shown && (
          <>
            <span>{gap(shown.taken_at - shown.recorded_from)} of history</span>
            <span>Since {midSentence(moment(shown.recorded_from, shown.taken_at))}</span>
            <span>Last look {clock(shown.taken_at)}</span>
          </>
        )}
        <span className="keys" aria-hidden="true">
          <kbd>/</kbd> search <kbd>&uarr;</kbd>
          <kbd>&darr;</kbd> move <kbd>1</kbd>&ndash;<kbd>{SCREENS.length}</kbd> screens
        </span>
      </footer>
    </div>
  );
}
