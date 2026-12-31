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
| **Recorder** | Samples the PC every two seconds with one system call for all processes, keeps the last three minutes in memory, and writes them to disk only when trouble starts. Calm times are stored every ten seconds. Performance is kept for two weeks, everything else for 90 days, in at most 256 MB. |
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

1. **Unit and integration tests:** 115 of them, from the engine to an office server that is created, served
   and joined over real HTTPS inside one test.
2. **The fault lab:** each of the 25 faults and 11 decoys is replayed as a recorded story. Current score: 25 of
   25 faults found, 11 of 11 decoys left alone.
3. **The live lab:** nine of the faults are *caused for real*, on fresh Windows machines on GitHub,
   whenever the recorder, the engine or the lab changes. A driver breaks printing, a process leaks memory, a disk starts to die. Bazus has to find each one,
   with nobody helping.
4. **By hand:** the installer, the setup window and the office between two PCs, in virtual machines, and the
   final version once more before release. Four faults too risky for GitHub (running out of memory, filling the disk, a wrong DNS server, a crash loop) have scripts to run
   there by hand; their results are not recorded yet.

## What the real runs taught

The replays were perfect. The first run on real Windows was not: **7 of 9 right, 2 missed.** Bazus said nothing
about a disk that two jobs were fighting over, and nothing about an app that was leaking memory.

**First, I guessed.** Bazus averaged disk use across all disks, and it recorded small growing apps too late.
Both were real flaws, so I fixed them and called the misses fixed. The second run missed the same two faults.

**Then I traced it.** Untidy versions of both faults went through the real recorder, storage and engine. The
chain found the leak whenever the memory figure grew, so the figure itself was the suspect. Bazus read only what
an app keeps in RAM, and Windows can set aside memory that nobody touches. It now reads everything an app has
asked for, and the third run found the leak.

**Then I recorded it.** The disk was still missed, but by now every live run saved its full recording. It showed
something nobody had guessed: the disk took writes in fast bursts, then stalled at 100% for up to 36 seconds,
again and again. The rule wanted a disk that never rests. Now a disk counts as busy when it is busy three
quarters of the time. The recording of the miss became a permanent test, and
the fourth run found the fault live.

**And once, the test was wrong.** In the third run, three faults came back as *wrong confidence*. Bazus had
named the right cause and said *possible*, because there was not enough history from before the change. On a
machine that is minutes old, that is the right answer. The marking was changed, not the engine, and it would now
mark *likely* as wrong there.

**The fourth run: 9 of 9 right.**

The replays were written together with the rules, so they shared the rules' blind spots. Three lessons to carry
into any detection work:

1. **Test against the real thing as early as possible.**
2. **Do not call something fixed until the test that failed has passed.**
3. **Record the evidence of every failure.** One recording explained in a minute what two rounds of reasoning
   had not.

## Results

| | |
| --- | --- |
| Fault lab replays | 25 of 25 faults, 11 of 11 decoys |
| First live run on real Windows | 7 of 9 right, 2 missed |
| Latest live run (the fourth) | **9 of 9 right** |
| Rights needed | None beyond a normal user |
| History kept | Two weeks of performance, 90 days of the rest, at most 256 MB |
| Judging two weeks of history | About 0.2 seconds |
| Known vulnerabilities in dependencies | None at release |
| Licence | MIT |

## What I would do next

- Run the four faults that need a virtual machine, and record their results.
- Measure the recorder's processor use over a working day on real PCs. The goal is 1% or less.
- Sign the installer, so Windows stops warning about it.
- Read drive and battery health from real hardware, which no virtual machine can fake.

## Built with

Rust (recorder, engine, storage, office server), Tauri 2 (desktop app), React and TypeScript (screens),
SQLite (history), axum and rustls (office server), Argon2 (passwords), PowerShell (fault scripts), and GitHub
Actions (tests, live lab, releases and the demo site).
