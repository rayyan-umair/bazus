# Changelog

## 1.0.0, 31 December 2026

The first version, with everything in it:

- Desktop app with Problems, Timeline, Processes, Events, Changes and Settings, a tray icon and a hotkey panel
- Sortable tables, search on every screen, and keyboard shortcuts: `/` to search, arrow keys to move, the number keys for screens
- A timeline to point at and pull apart: exact readings under the pointer, drag to zoom, crashes and changes drawn through every graph
- Recorder with flight recording and change tracking, without administrator rights
- Cause engine with 25 rules and three levels of confidence
- Fix checking and early warnings
- Notifications, copied reports, and dismissing a problem with a reason
- Case files with names replaced, and comparing this PC with the one a case came from
- Settings that show what Bazus itself costs
- Self-hosted Office server that compares PCs
- Optional questions to a language model, with evidence required
- Fault lab with 25 faults, 11 decoys and 13 scripts
- Live fault lab: nine of the scripts run on fresh Windows machines on GitHub with every change
- A case study of the project in `docs/case-study.md`, and as a PDF in `docs/case-study.pdf`
- Live runs on GitHub's Windows machines recorded in `lab/live-results.md`, misses included; the
  fourth got 9 of 9 right
- The checks run on a pinned Rust version (1.97.0), so a new compiler cannot break a release by itself
- The recorder sleeps until its next job instead of waking four times a second; one unused dependency is gone
- Navigation: `Ctrl+F` searches, `Ctrl+Tab` steps through the screens, a screen opens with its list ready for
  the arrow keys, and Bazus reopens on the screen it was closed on
- Settings: cards in an even grid, dismissed problems as rows, and the AI providers in two even rows
- Narrow windows: the process list drops what its side pane repeats instead of cutting columns off; on a
  phone the page scrolls as a whole and nothing slides under the status bar
- Empty screens say what is going on: nothing has gone wrong yet, or nothing has changed yet
- Opening a case or a join file also offers "All files", for files renamed on their way
- Disk use is read per disk and the busiest one counts; the average over all disks hid a full disk
  beside an idle one (found while looking into fault 09)
- The flight recorder keeps apps that keep growing from their first megabytes, so a leak is seen from
  its start, not only once it is among the largest apps (found while looking into fault 11)
- When a change is only known by its install day, Bazus no longer says a problem began "0 seconds
  after" it; it says the problem began on or near that day
- Security: zip 9 for case files (several extraction fixes) and the SQLite inside rusqlite 0.44 (CVE fix);
  the office server moved to axum-server 0.9, and the command line from chrono to jiff 1;
  sha2 0.11, tower-http 0.7, winreg 0.56, windows-sys 0.101, base64 0.23 and getrandom 0.4
- README rewritten, with pictures of every screen and of the setup window
- A setup window for people who would rather not use a command line: how the PC is used, start and
  notification settings, joining an office with its file, creating an office with its certificates, people and
  join files, and an AI service with a connection test. The same office and AI controls live in Settings
- AI keys are kept in Windows Credential Manager; `BAZUS_AI_KEY` still works for the command line
- Prettier keeps the interface code formatted, and the checks fail when it is not
- `bazus doctor`, which shows what Bazus can and cannot see on a PC
- The first look remembers apps installed in the week before Bazus was, from the dates Windows keeps
- Setup can be left at any step with Cancel or `Esc` when that is safe: on a second run, and always in the
  demo, where a visitor who opened it had no way back. The first run on a PC still ends with Apply
- The flight recorder works out each process measure once per sample and keys growth by process id, instead
  of copying names thousands of times every two seconds
- Checks: the recorder's Windows-only code is now linted on Windows too, and a release refuses a tag that does
  not match the version in every manifest
- Dependabot opens pull requests for security fixes only; version updates are made by hand and tested together
- The banner check also works in a copy without git, such as an unzipped download
- Linux libraries under the desktop app (zbus, zvariant) updated for three advisories from late December
- A disk, processor or memory counts as busy when it is over the line three quarters of the time, and a disk
  from 90%. Every reading used to have to be, so a disk that stalled again and again was missed (fault 09)
- Memory leaks are judged by everything an app has asked for, not only by what Windows keeps in RAM
- Two end-to-end tests run untidy versions of faults 09 and 11 through recorder, storage and engine
- Live runs keep the full recording of every fault, print the marks in the log and warn about each miss
- The recording of a missed live fault is kept in `lab/recordings` and judged with every change
- The live lab expects *possible* about a change on a PC with less than a day of history, as the rules intend
- Office: removing a person or changing their password ends their open sessions at once
- Office: a name that is not allowed no longer leaves a half made office that cannot be created again
- Privacy: findings no longer quote the names of Wi-Fi networks and websites, which could reach an office server
  or an outside AI service
- Privacy: an AI address like `http://127.0.0.1:80@example.com` is no longer mistaken for this PC
- Case files hold two weeks, as much as the Problems screen is made from, instead of three days
- The recorder keeps going when the clock is set back, and when Windows does not answer about drive health
- The status bar says "Not recording" when nothing has been recorded for more than an hour
