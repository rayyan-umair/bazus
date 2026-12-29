# Live results

*Rayyan*

What happened when the faults were caused for real, on a test machine. Filled in by hand after each run,
including the embarrassing ones.

The first run was on GitHub's fresh Windows machines (`windows-latest`), each about an hour old, through the
[live workflow](../.github/workflows/live.yml). Seven right, two missed, nothing blamed wrongly. Both misses
were real flaws, not bad luck, and both are fixed:

- **09** read disk use as the average of all disks. GitHub's machines have two, so a full C: read as half
  busy. Bazus now goes by the busiest disk.
- **11** kept only the four largest apps in quiet times, so the leak was recorded too late to prove. Bazus
  now also keeps the apps that keep growing.

The next run of the workflow tests both fixes. Its marks replace these.

| | Fault | Windows version | Date | Mark |
| --- | --- | --- | --- | --- |
| 01 | A printer driver breaks printing | GitHub windows-latest | 2026-12-19 | right |
| 02 | A service crashes over and over | | | |
| 03 | An app update makes the app crash | GitHub windows-latest | 2026-12-19 | right |
| 09 | A backup and a scan share one disk | GitHub windows-latest | 2026-12-19 | missed, fixed since |
| 10 | One process takes the whole processor | GitHub windows-latest | 2026-12-19 | right |
| 11 | An app leaks memory | GitHub windows-latest | 2026-12-19 | missed, fixed since |
| 12 | The PC runs out of memory | | | |
| 13 | A process never closes what it opens | GitHub windows-latest | 2026-12-19 | right |
| 16 | A drive fills up | | | |
| 17 | A disk starts to die | GitHub windows-latest | 2026-12-19 | right |
| 20 | A setting stops a service from starting | GitHub windows-latest | 2026-12-19 | right |
| 21 | A scheduled job keeps failing | GitHub windows-latest | 2026-12-19 | right |
| 24 | A wrong DNS server | | | |

Faults 02, 12, 16 and 24 are run by hand in a virtual machine, because they would starve or cut off the
machine that runs the workflow.

## The recorder itself

| Measured | Goal | Result |
| --- | --- | --- |
| Average processor use over a working day | 1% or less | |
| Size of the history after two weeks | 256 MB or less | |
| Two weeks on five real PCs without causing trouble | yes | |
