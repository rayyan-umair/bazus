<!--
  bazus - Documentation
  case-study.md - Why Bazus exists, how it was built, and what testing it taught

  Author  : Rayyan Umair
  Date    : 2026-12-31
  Purpose : The story of the project, for GitHub and for LinkedIn.
  Contact : rayyanxumair@gmail.com
  GitHub  : github.com/rayyan-umair/bazus

  --- Part of Bazus, free and open source. ---
-->

# Case study: Bazus

**Finds what slowed, crashed or broke a Windows PC, and shows the proof.**

Rayyan Umair · December 2026 · [Code](https://github.com/rayyan-umair/bazus) ·
[Live demo](https://rayyan-umair.github.io/bazus/)

![Problems: a printing problem traced to a printer driver that updated itself, with the evidence in order](pictures/problems.png)

## The problem

When a Windows PC misbehaves, the evidence exists. It is just in the wrong places.

Task Manager shows what is running *now*. Event Viewer holds thousands of entries written for engineers, most
of them harmless. Driver and app updates arrive silently in the background. So when printing stops at 14:06,
nobody connects it to the driver Windows installed at 13:52, and by 14:41 nobody is looking at 13:52 any more.

Big companies pay for monitoring platforms that do this joining-up. Homes and small offices do not have
those, and they are exactly the people who need it most: there is no IT department to ask.

## The goal

A free tool for one PC or a small office that:

1. **Records quietly** in the background: processor, memory, disk, every app, the Windows logs that matter,
   and every driver, update, app, service and setting that changes.
2. **Names the likely cause** of a problem in one plain sentence, with the evidence in order.
3. **Never pretends.** When the evidence is not there, it says *not enough evidence*. A wrong accusation is
   worse than no answer, because people act on it.
4. **Asks for nothing:** no administrator rights, no account, no cloud. Everything stays on the PC unless the
   person chooses otherwise.

## What I built

| Part | What it does |
| --- | --- |
| **Recorder** | Samples the PC every two seconds with one system call for all processes, keeps the last three minutes in memory, and writes them to disk only when trouble starts. Calm times are stored every ten seconds. History is capped at 256 MB and two weeks. |
| **Cause engine** | 25 rules, one file each. Every problem gets suspects (changes in the three days before), a check that they are actually related, and five questions before it may be called *likely*. |
| **Desktop app** | Problems, Timeline, Processes, Events, Changes and Settings: Task Manager and Event Viewer in one, explained in plain words. Keyboard first, with a tray icon and notifications. |
| **Case files** | One problem saved to one file with user names and network names hidden, so somebody else can look at it, or compare it with a PC that works. |
| **Office server** | A self-hosted HTTPS page for a handful to a few dozen PCs. It finds what the broken PCs share and the healthy ones lack. PCs send conclusions, never process lists or files. |
| **Setup window** | Every choice in named fields, including running the office server and connecting an AI service, with a review page before anything is saved. |
| **AI answers** | Optional and off by default. A local model, or the person's own key. The model sees one problem's evidence, must cite it, and answers that do not are thrown away. |

About 12,000 lines of Rust and 5,000 of TypeScript, in ten crates and one interface that runs in three
places: the desktop app, the office page and the [browser demo](https://rayyan-umair.github.io/bazus/).

| | |
| --- | --- |
| ![The timeline: graphs on top, apps, crashes and changes below, one clock](pictures/timeline.png) | ![The office page: four PCs with a problem share one driver that nine healthy PCs lack](pictures/office.png) |

## Decisions that shaped it

**No administrator rights.** The obvious design is a Windows service running as SYSTEM. It would see a little
more, and any mistake in it would be a hole in somebody's PC. Bazus runs as the person signed in. It never
reads the Security log, because sign-in history is nobody's business here.

**Three words, not a percentage.** "87% sure" claims that somebody counted. *Likely*, *possible* and *not
enough evidence* each have a definition that can be checked:

| Question | If the answer is no |
| --- | --- |
| Are the change and the problem related? | At most *possible* |
| Was the day before the change quiet? | *Possible* |
| Has it happened at least twice? | *Possible* |
| Is it the only related thing that changed? | *Possible* |
| Do we know the change came first? | *Possible* |

**A black box, not a firehose.** Two-second detail all day is a lot of data about nothing, and ten-second
detail misses the freeze. So the recent past lives in memory and reaches the disk only when it matters.
Reading and judging two weeks of history takes about 0.2 seconds.

**Decoys, not just faults.** A diagnosis tool is easy to make look good: blame whatever changed last. So next
to 25 faults, the test lab has 11 *decoys*: situations built to look guilty that are not. Blaming an innocent
counts as worse than missing a fault, and a change that breaks either does not get in.

**Honest about what is not proven.** The README has a table called *Is it finished?* that separates what is
tested from what is not. In a tool whose whole point is evidence, the project has to follow its own rule.

## How it was tested

1. **Unit and integration tests:** 109 of them, from the engine to an office server that is created, served
   and joined over real HTTPS inside one test.
2. **The fault lab:** each of the 25 faults and 11 decoys is replayed as a recorded story. Current score: 25 of
   25 faults found, 11 of 11 decoys left alone.
3. **The live lab:** nine of the faults are *caused for real*, on fresh Windows machines on GitHub, with every
   change. A driver breaks printing, a process leaks memory, a disk starts to die. Bazus has to find each one,
   with nobody helping.
4. **Virtual machines:** the installer, the setup window and the office between two PCs. Four faults too risky
   for GitHub (running out of memory, filling the disk, a wrong DNS server, a crash loop) have scripts to run
   there by hand; their results are not recorded yet.

## What the real runs taught

The replays were perfect. The first run on real Windows was not: **7 of 9 right, 2 missed, and nothing blamed
wrongly.** Bazus said nothing about a disk that two jobs were fighting over, and nothing about an app that was
leaking memory.

**My first fixes were guesses.** Bazus averaged disk use across all disks, and it recorded small growing apps
too late. Both were real flaws, so I fixed them and called the misses fixed. The second live run missed exactly
the same two faults. The flaws had been real, but they were not the reason.

**The second time I looked for evidence first.** Untidy versions of both faults went through the real recorder,
storage and engine, to see where they got lost:

- **One dip hid a slow disk.** The rule wanted every two-second reading above the line for two minutes. A real
  disk dips between two files, and a single dip started the count again. The replays used a perfectly flat 99%,
  so they never showed it. Short dips no longer end a busy stretch.
- **The leak may have been out of sight.** The rest of the chain found the leak whenever the memory figure grew,
  which leaves the figure itself. Bazus read only what an app keeps in RAM, and Windows can merge or set aside
  memory that nobody touches. It now also reads everything an app has asked for and not given back.

Whether that settles it is for the third live run to say. Each live run now also saves its full recording, so
the next miss can be replayed instead of guessed at.

The first run caught a wording bug too: a sentence said a service failed "0 seconds after" an app was installed,
when Windows only knew the install's *day*. It now says "on or near the day it was installed".

The replays were written together with the rules, so they shared the rules' blind spots. Two lessons to carry
into any detection work: **test against the real thing as early as possible, and do not call something fixed
until the test that failed has passed.**

## Results

| | |
| --- | --- |
| Fault lab replays | 25 of 25 faults, 11 of 11 decoys |
| First live run on real Windows | 7 of 9 right, 2 missed, nothing blamed wrongly |
| Second live run | The same 2 missed again; the first fixes were not enough |
| Third live run | Pending, with new fixes |
| Rights needed | None beyond a normal user |
| History kept | Two weeks, at most 256 MB |
| Judging two weeks of history | About 0.2 seconds |
| Known vulnerabilities in dependencies | None at release |
| Licence | MIT |

## What I would do next

- Publish the third live run, which tests the new fixes for faults 09 and 11.
- Measure the recorder's processor use over a working day on real PCs. The goal is 1% or less.
- Sign the installer, so Windows stops warning about it.
- Read drive and battery health from real hardware, which no virtual machine can fake.

## Built with

Rust (recorder, engine, storage, office server), Tauri 2 (desktop app), React and TypeScript (screens),
SQLite (history), axum and rustls (office server), Argon2 (passwords), PowerShell (fault scripts), and GitHub
Actions (tests, live lab, releases and the demo site).
