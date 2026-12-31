<!--
  bazus - Documentation
  README.md - Project overview

  Author  : Rayyan Umair
  Date    : 2026-12-14
  Purpose : What Bazus is, how it is built, and how to run it.
  Updated : 2026-12-14 - Screenshots of every screen and of the setup window.
  Updated : 2026-12-13 - The setup window; AI providers; office from the desktop app.
  Contact : rayyanxumair@gmail.com
  GitHub  : github.com/rayyan-umair/bazus

  --- Part of Bazus, free and open source. ---
-->

<img src="apps/interface/public/logo.svg" width="72" alt="Bazus logo: a pulse line with a saffron dot at its peak">

# Bazus

**Finds what slowed, crashed or broke your Windows PC, and shows the proof.**

Task Manager tells you *what is running*. Event Viewer tells you *what was logged*. Neither tells you what you
actually want to know: *what happened, and what caused it?*

Bazus records quietly in the background: processor, memory and disk, every app, every Windows log that matters,
and every driver, update, app, service and setting that changes. When something goes wrong, it puts all of it on
one clock and names the likely cause, with the evidence in order. When the evidence is not there, it says
*not enough evidence* instead of guessing.

It is free, open source, and made for people and small businesses: one PC at home, or a small office where one
page shows what the broken PCs have in common.

![A one-minute tour: the week at a glance, a printing problem traced to a new driver, the timeline, processes, events, changes, and the driver that four office PCs share](docs/pictures/demo.gif)

---

## What it does

| Area | What you get |
|---|---|
| **Problems** | The likely cause in one sentence, the evidence in order, and what to try. Every conclusion is *likely*, *possible* or *not enough evidence*, never more sure than the evidence. |
| **Timeline** | Processor, memory and disk graphs, apps, crashes and changes on one time axis. Point at any moment to read exact values; drag across to zoom. |
| **Processes** | Task Manager's list, with every process introduced in plain words and the ones worth a look marked. End task asks twice and refuses what Windows needs. |
| **Events** | Event Viewer's logs, explained. Repeats are folded, and each entry says whether it matters. The original text is one click away. |
| **Changes** | Every driver, Windows update, app, service, startup item and key setting, before and after, linked to the problem it caused, if any. Installs from the week before Bazus arrived are picked up from Windows' own install dates. |
| **The week at a glance** | Seven days drawn by how hard the PC worked. Hours when nothing was recorded stay empty, because unknown is not the same as fine. |
| **Flight recorder** | The last three minutes in full detail, kept when trouble starts. |
| **Fix checking** | Tell it what you changed. A week later it tells you whether that helped. |
| **Case files** | One problem saved to one file, with user names, addresses and network names hidden. Somebody else opens it and sees every screen. **Compare** shows only what differs from a PC that works. |
| **Office** | A self-hosted HTTPS page for a handful to a few dozen PCs. It finds what the broken PCs have and the healthy ones lack. PCs send conclusions, never process lists or files. |
| **Setup window** | Every choice in named fields: this PC alone, joining an office with its join file, or running the office (certificates, sign-in, join files for each PC). A review page before anything is saved, and a progress list as it is applied. |
| **AI answers** | Optional and off by default. Ollama or LM Studio on the PC, or your own key for OpenAI, Anthropic, Mistral, OpenRouter, Groq or a company gateway. Keys go to Windows Credential Manager. Answers that do not cite the evidence are thrown away. |
| **Self-check** | `bazus doctor` shows what Bazus can see on this PC, and Settings shows what Bazus itself costs the PC, right now. |

---

## The interface

The design language is *a calm instrument*.

- **Dark and warm.** A warm black background and bone-coloured text, for a tool that may stay open all day.
- **One colour means "look here".** Saffron marks the cause and anything worth a look. Coral is what broke, indigo is information, moss is fine. Colour is never decoration.
- **Dense, like the tools it replaces.** Sortable tables with 40-pixel rows and a detail pane beside them, a sidebar with live graphs, and a status bar that says how much history there is.
- **Keyboard first.** `/` or `Ctrl+F` searches, the arrow keys move through any list, the number keys jump to a
  screen and `Ctrl+Tab` steps through them. Bazus opens where you left it.
- **Plain words.** Every process, log entry and change is explained in a sentence, and every button says exactly what it does.
- **Type.** Readex Pro sets everything; Reem Kufi sets only the logo. Both are bundled, so nothing is fetched from the internet.

![Problems: a printing problem traced to a printer driver that updated itself, with the evidence in order](docs/pictures/problems.png)

| | |
|---|---|
| ![The timeline: graphs on top, apps, crashes and changes below, one clock](docs/pictures/timeline.png) | ![Processes, with the ones worth a look marked and explained](docs/pictures/processes.png) |
| ![Events, with a crash explained in plain words](docs/pictures/events.png) | ![Changes: a printer driver from 3.2.0 to 3.3.1, linked to the printing problem](docs/pictures/changes.png) |

![The office page: four PCs with a problem share one driver that nine healthy PCs lack](docs/pictures/office.png)

| | |
|---|---|
| ![The setup window: creating an office, with its names, port, sign-in and password](docs/pictures/setup-office.png) | ![The setup window: choosing an AI provider, from Off to a company gateway](docs/pictures/setup.png) |

**Try it with nothing installed.** The demo runs the real engine's output on a made-up bad day, and the setup
window works there too without saving anything: [rayyan-umair.github.io/bazus](https://rayyan-umair.github.io/bazus/).
Or run it yourself:

```
cd apps/interface
npm ci
npm run dev
```

---

## Architecture at a glance

```
  ┌──────────────────────── one Windows PC, running as you, no admin rights ────────────────────────┐
  │                                                                                                  │
  │  recorder ── performance counters, processes, event logs, registry, drive and battery health    │
  │     │        (the only part that touches Windows, all in crates/recorder/src/windows)            │
  │     ▼                                                                                            │
  │  store ───── one SQLite file, at most 256 MB: a day in full detail, two weeks of minutes         │
  │     │                                                                                            │
  │     ▼                                                                                            │
  │  engine ──── 25 rules, one file each, and five questions before anything is called "likely"      │
  │     │                                                                                            │
  │     ▼                                                                                            │
  │  view ────── findings turned into what a screen shows ──▶ desktop app (Tauri: window and tray)  │
  │                                                                                                  │
  │  casefile ── one problem in one file, names hidden          ask ── optional, evidence only       │
  └───────────────────────────────┬──────────────────────────────────────────────────────────────────┘
                                  │ HTTPS, conclusions only, every 5 minutes
                                  ▼
  ┌──────────────── office server (any PC in the office, port 8443) ────────────────┐
  │ its own certificate authority, Argon2 passwords, one token per PC, audit log     │
  │ the office page in a browser: what the broken PCs share and the healthy lack     │
  └──────────────────────────────────────────────────────────────────────────────────┘
```

The backend is Rust; the screens are TypeScript and React, and the same screens run in the desktop app, on the
office page and in the demo. Every `unsafe` block lives in one folder and says why it is sound. See
[docs/architecture.md](docs/architecture.md).

---

## Running it

**Requirements:** Windows 10 or 11. Nothing else: no administrator rights, no service, no account.

**Install a release.** Download `Bazus_…_x64-setup.exe` from [Releases](https://github.com/rayyan-umair/bazus/releases)
and run it. It installs for your Windows account only. The installer is not code-signed yet, so Windows SmartScreen
will warn: choose **More info → Run anyway**. The first start opens the setup window. Uninstalling keeps your
history; delete `%LOCALAPPDATA%\Bazus` to remove it too. Check the download against
`fingerprints.txt` on the same page:

```
Get-FileHash .\Bazus_1.0.0_x64-setup.exe
```

**The command line and the office server** come in `bazus-command-line-and-office.zip` on the same page:

```
bazus doctor        # what Bazus can see on this PC
bazus record        # records, if the desktop app is not already doing it
bazus problems      # what went wrong, in plain words
bazus office serve  # runs an office on a PC without a screen
```

To set up an office, see [docs/office.md](docs/office.md). The setup window does all of it for you on a PC with a
screen.

**Build it yourself.** You need [Rust](https://rustup.rs) 1.89 or newer, [Node.js](https://nodejs.org) 22 or newer,
and the C++ build tools the Rust installer offers.

```
npm ci --prefix apps/interface
cd apps/desktop
npm ci
npm run build
```

The installer appears in `apps/desktop/src-tauri/target/release/bundle/nsis`. More in
[docs/building.md](docs/building.md).

### Tests

No Windows needed:

```
cargo test --workspace                  # engine, store, case files, office, AI, recorder logic
cargo run --bin bazus -- lab score      # the fault lab: 25 faults and 11 decoys
cd apps/interface && npm test && npm run check && npm run build
node tools/check-banners.mjs            # every source file introduces itself
```

- **The fault lab** replays 25 known faults and 11 **decoys** that look guilty and are not. Blaming an innocent
  counts as worse than missing a fault, and a change that breaks either does not get in.
- **The live workflow** (`.github/workflows/live.yml`) causes nine of the faults for real on fresh Windows machines,
  with every push, and writes the results as a table.
- **`bazus doctor`** checks a real PC: counters, logs, installed programs, install dates, free space, drive health
  and Bazus's own cost. It exits with an error when anything it needs is broken.

CI (`.github/workflows/check.yml`) runs the tests, lint and formatting checks on Linux and Windows, and builds the
desktop app, the office page and the demo.

### Releases

A tag `vX.Y.Z` runs `.github/workflows/release.yml`. It runs every test again, builds the installer and the
command-line zip, writes their SHA-256 fingerprints, and prepares a **draft** release with notes from
[CHANGELOG.md](CHANGELOG.md). Nothing is public until the draft is published by hand.

### Is it finished?

The code is complete. Its proof on real PCs is not, and that difference matters here of all places.

| | |
|---|---|
| Engine, storage, case files, office server, setup | Covered by automated tests |
| Fault lab | 25 of 25 faults and 11 of 11 decoys, **as replays written together with the rules** |
| Windows recorder | Runs on real Windows: processes, processor, memory, event logs, services, scheduled tasks and installed apps took part in the live run |
| Per-disk reading, drive and battery health | Need real hardware. **Not verified yet** |
| Fault scripts on real Windows | Three runs on GitHub's Windows machines. The memory leak missed at first is now found. The busy disk was missed three times; its fix gives the right answer on the recording of the last run and is **waiting for the next one**. See [live-results.md](lab/live-results.md) |
| Processor use of the recorder | Goal: 1% or less on average. **Not measured on a real PC yet**; judging two weeks of history takes about 0.2 seconds |

---

## Documentation

| Document | Covers |
|---|---|
| [case-study.md](docs/case-study.md) | Why Bazus exists, the decisions behind it, and what the first real test taught ([as a PDF](docs/case-study.pdf)) |
| [architecture.md](docs/architecture.md) | The parts, how data flows, what is kept where and for how long |
| [how-it-decides.md](docs/how-it-decides.md) | The five questions behind *likely*, and Bazus's blind spots |
| [privacy.md](docs/privacy.md) | Every source it reads, what it never reads, and what can ever leave the PC |
| [office.md](docs/office.md) | Running an office: the setup window, or by hand on a server |
| [building.md](docs/building.md) | Building, signing and checking a PC with `bazus doctor` |
| [adding-a-rule.md](docs/adding-a-rule.md) | A new rule, with its fault and its decoy |
| [lab/README.md](lab/README.md) | The fault lab, the decoys and the live workflow |
| [CONTRIBUTING.md](CONTRIBUTING.md) · [SECURITY.md](SECURITY.md) | How to help, and how to report a vulnerability privately |

---

## Privacy, in four lines

- It runs as you, without administrator rights, and never opens the Security log.
- Everything stays in one folder on your PC, `%LOCALAPPDATA%\Bazus`, with a size limit.
- Nothing is sent anywhere unless you save a case, join an office, or set up an outside AI service.
- It changes nothing. The one exception is End task, which asks twice.

## What it will not do

No malware verdicts, no remote control, no automatic repairs, no "PC booster". Finding the cause is the whole
product, and leaving the rest out is what keeps it small enough to trust.

## The name

Around the year 494, a stray camel wandered onto somebody else's land and was shot. Its owner, a poet named
**al-Basus**, answered with a poem, and the war that followed lasted forty years. Your PC has days like that: a
driver updates itself at 13:52, printing stops at 14:06, and by 14:41 nobody is looking at 13:52 any more. Bazus
is. (Say *ba-ZOOS*.)

---

## Licence

MIT. © 2026 Rayyan Umair. See [LICENSE](LICENSE).

The interface is set in Reem Kufi and Readex Pro, both under the SIL Open Font License.

*Rayyan Umair · rayyanxumair@gmail.com · github.com/rayyan-umair/bazus*
