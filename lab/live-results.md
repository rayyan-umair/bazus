# Live results

*Rayyan*

What happened when the faults were caused for real, on a test machine. Filled in by hand after each run,
including the embarrassing ones.

Every run so far was on GitHub's fresh Windows machines (`windows-latest`), each minutes old, through the
[live workflow](../.github/workflows/live.yml).

**First run, 2026-12-19:** seven right, two missed (09 and 11), nothing blamed wrongly. Two flaws were found and
fixed: disk use was averaged over all disks, and small growing apps were recorded too late.

**Second run, 2026-12-31:** 09 and 11 missed again, so those flaws were not the reason. Changed for the third
run: short dips no longer end a busy stretch, and leaks are judged by all the memory an app has asked for.

**Third run, 2026-12-31:** five right, one missed (09), three with the wrong confidence, nothing blamed wrongly.

- **11** was found. The leak had been hidden because Bazus only looked at memory kept in RAM.
- **09** was missed for a reason nobody had guessed, and the recording showed it: the disk took writes in
  bursts and then stalled at 100% for up to 36 seconds, again and again. Bazus wanted a disk that never rests.
  A disk now counts as busy when it is busy three quarters of the time. That very recording is now a test, and
  gives the right answer. A new live run has yet to confirm it.
- **01, 03 and 20** named the right cause and said *possible*, because there was not enough history from before
  the change. Bazus was right and the marking was wrong: *likely* needs a quiet day first, and these machines
  were minutes old. The lab now expects *possible* there, and would mark *likely* as wrong.

Every run keeps its recordings (`recording.bazuscase` in each fault's artifact). The ones that taught something
are in [recordings](recordings/) and are judged again with every change.

| | Fault | Windows version | Date | Mark |
| --- | --- | --- | --- | --- |
| 01 | A printer driver breaks printing | GitHub windows-latest | 2026-12-31 | right cause, *possible* on a new PC |
| 02 | A service crashes over and over | | | |
| 03 | An app update makes the app crash | GitHub windows-latest | 2026-12-31 | right cause, *possible* on a new PC |
| 09 | A backup and a scan share one disk | GitHub windows-latest | 2026-12-31 | missed three times, fixed against the recording, waiting for a run |
| 10 | One process takes the whole processor | GitHub windows-latest | 2026-12-31 | right |
| 11 | An app leaks memory | GitHub windows-latest | 2026-12-31 | right (missed twice before) |
| 12 | The PC runs out of memory | | | |
| 13 | A process never closes what it opens | GitHub windows-latest | 2026-12-31 | right |
| 16 | A drive fills up | | | |
| 17 | A disk starts to die | GitHub windows-latest | 2026-12-31 | right |
| 20 | A setting stops a service from starting | GitHub windows-latest | 2026-12-31 | right cause, *possible* on a new PC |
| 21 | A scheduled job keeps failing | GitHub windows-latest | 2026-12-31 | right |
| 24 | A wrong DNS server | | | |

Faults 02, 12, 16 and 24 are run by hand in a virtual machine, because they would starve or cut off the
machine that runs the workflow.

## The recorder itself

| Measured | Goal | Result |
| --- | --- | --- |
| Average processor use over a working day | 1% or less | |
| Size of the history after two weeks | 256 MB or less | |
| Two weeks on five real PCs without causing trouble | yes | |
