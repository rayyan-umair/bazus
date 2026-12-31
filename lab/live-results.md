# Live results

*Rayyan*

What happened when the faults were caused for real, on a test machine. Filled in by hand after each run,
including the embarrassing ones.

Both runs so far were on GitHub's fresh Windows machines (`windows-latest`), each minutes old, through the
[live workflow](../.github/workflows/live.yml).

**First run, 2026-12-19:** seven right, two missed (09 and 11), nothing blamed wrongly. Two flaws were found and
fixed: disk use was averaged over all disks, and small growing apps were recorded too late.

**Second run, 2026-12-31:** 09 and 11 missed again, so those flaws were not the reason, or not all of it. Bazus
said nothing at all in both. Changed since, and waiting for the third run:

- **09** needed two minutes without a single reading under 95%. One dip between two files started the count
  again. Dips of up to ten seconds no longer do, and the line is now 90%.
- **11** looked only at memory kept in RAM, which Windows can merge or set aside when nobody touches it. Bazus
  now goes by everything the app has asked for. This one is the best explanation, not a proven one.

Every run now keeps its recordings (`recording.bazuscase` in each fault's artifact), so the next miss can be
replayed.

| | Fault | Windows version | Date | Mark |
| --- | --- | --- | --- | --- |
| 01 | A printer driver breaks printing | GitHub windows-latest | 2026-12-19 | right |
| 02 | A service crashes over and over | | | |
| 03 | An app update makes the app crash | GitHub windows-latest | 2026-12-19 | right |
| 09 | A backup and a scan share one disk | GitHub windows-latest | 2026-12-31 | missed twice, new fix waiting for a run |
| 10 | One process takes the whole processor | GitHub windows-latest | 2026-12-31 | right |
| 11 | An app leaks memory | GitHub windows-latest | 2026-12-31 | missed twice, new fix waiting for a run |
| 12 | The PC runs out of memory | | | |
| 13 | A process never closes what it opens | GitHub windows-latest | 2026-12-19 | right |
| 16 | A drive fills up | | | |
| 17 | A disk starts to die | GitHub windows-latest | 2026-12-19 | right |
| 20 | A setting stops a service from starting | GitHub windows-latest | 2026-12-19 | right |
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
