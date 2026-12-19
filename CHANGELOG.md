# Changelog

## 1.0.0, not released yet

The first version, with everything in it:

- Desktop app with Problems, Timeline, Processes, Events, Changes and Settings, a tray icon and a hotkey panel
- Sortable tables, search on every screen, and keyboard shortcuts: `/` to search, arrow keys to move, 1 to 7 for screens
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
- Disk use is read per disk and the busiest one counts; the average over all disks hid a full disk
  beside an idle one (found by the live lab, fault 09)
- The flight recorder keeps apps that keep growing from their first megabytes, so a leak is seen from
  its start, not only once it is among the largest apps (found by the live lab, fault 11)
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
