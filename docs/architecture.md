# How it is built

*Rayyan*

Bazus answers one question, "what happened, and what caused it?", and each part exists to protect that
answer. This page says what the parts are and, more usefully, why they are not something else.

```mermaid
flowchart LR
    W[Windows] --> R[recorder]
    R --> S[(store)]
    S --> E[engine]
    E --> V[view]
    V --> D[desktop app]
    S --> C[case file]
    C --> E
    E -. every 5 minutes .-> O[office server]
    O --> B[browser]
    L[fault lab] --> E
```

## The decisions that shaped it

### The engine is a pure function

`investigate(records) -> findings`. No clock, no disk, no network, no global state. The same records always
give the same findings. That one restriction is why these all work without extra code:

- The **fault lab** replays a week in a few milliseconds.
- A **case file** holds only records. Whoever opens it reasons about them again, with their own version.
- The **browser demo** shows the engine's real output, not a mock-up.

### Rules, not a model

A language model could write a convincing cause for anything, including things that never happened. Rules can
be read, tested and argued with. A model is available for questions *about* a finding. It cannot create one,
it has no tools, and an answer that cites no evidence is discarded. See [`crates/ask`](../crates/ask/src/lib.rs).

### No administrator rights

The obvious design is a Windows service running as SYSTEM. It would see a little more, and a mistake in it
would be a hole in somebody's PC. Bazus runs as the person who is signed in. What that costs:

| Lost | What happens instead |
| --- | --- |
| The Security log | Never read. Sign-in history is nobody's business here |
| Performance history while nobody is signed in | Event logs are read afterwards, so crashes at night still show |
| Windows' own startup timing, on some PCs | The slow startup rule stays silent there |

### One call for all processes

Opening 200 processes every two seconds would be about a thousand system calls, and Windows refuses most of
the interesting ones. `NtQuerySystemInformation` returns everything in a single block. The layout is written
out in [`processes.rs`](../crates/recorder/src/windows/processes.rs), and checks at compile time stop the
build if it is ever wrong.

### A black box instead of a firehose

Two seconds of detail all day is a lot of data about nothing. Ten seconds of detail misses the freeze. So the
last three minutes live in memory, and reach the disk only when trouble starts.
See [`flight.rs`](../crates/recorder/src/flight.rs).

### Thinking costs a fraction of a second

Every five minutes, and whenever the window refreshes, Bazus reads two weeks of history and judges it again.
Two weeks is about 27,000 samples, one day in full detail and the rest one a minute. On a test machine,
reading them takes about 0.15 seconds and judging them about 0.03, so the background check costs well under a
tenth of a percent of one processor. Between jobs the recorder sleeps until the next one is due.

### A change has two times

Bazus looks for changes every two minutes. If it was off all night, a driver that is different in the morning
changed *some time in between*. Each change records both ends of that gap, and a wide one costs the word
*likely*. Pretending to know the minute would be the easiest way to blame the wrong thing.

### Windows are destroyed, not hidden

The interface is a web page, and web pages need memory. When you close the window, the page is gone and a
small Rust program with a tray icon remains.

### PCs call out, never in

The Office server cannot connect to a PC. There is nothing on the PC that listens. If the server is taken
over, the attacker can read reports, and that is all.

## Where things are kept

| What | Where |
| --- | --- |
| History | `%LOCALAPPDATA%\Bazus\history.db`, at most 256 MB |
| AI settings, without the key | `%LOCALAPPDATA%\Bazus\ai.json` |
| The AI key | Windows Credential Manager, as `Bazus` |
| Connection to an office, with its secret | `%LOCALAPPDATA%\Bazus\office.json` |
| The office this PC runs, if any | `%LOCALAPPDATA%\Bazus\office-server\` |
| That setup was finished | `%LOCALAPPDATA%\Bazus\setup.json` |

Full detail is kept for a day, one sample a minute for two weeks, and everything else for 90 days. Set
`BAZUS_HOME` to use another folder.

## Languages

**Rust** for everything that runs all day or reads files from strangers. **TypeScript and React** for the
screens, because the same ones run in the desktop app, on the office page and in the demo. Every `unsafe`
block is in [one folder](../crates/recorder/src/windows), and each says why it is sound.

## What I would do next

- Run the fault scripts on real machines, publish the result, and fix what they find.
- Sign the installer.
- Read temperatures, so that the overheating rule can stop guessing.
