# The fault lab

*Rayyan*

Trust is not a feature you can add. It has to be measured. This folder is where Bazus is measured.

| Folder | What is in it |
| --- | --- |
| `faults/` | 25 ways to ruin a PC's day, each with the right answer |
| `decoys/` | 11 situations that look guilty and are not |
| `demo/` | The story behind the browser demo |

## Replays

Every fault has a story: a week on a PC, written on one page. The lab turns it into the records that PC would
have produced, lets the engine think, and compares.

```
cargo run --bin bazus -- lab score
```

| Mark | Meaning |
| --- | --- |
| right | The right cause with the right confidence, or an honest "not enough evidence" |
| wrong confidence | The right cause, but too sure or not sure enough |
| wrong cause | Noticed the trouble, named somebody else |
| missed | Said nothing |
| **false blame** | **Was sure, and wrong. The worst mark there is** |

**What a replay proves, and what it does not.** The stories and the rules were written by the same person. A
perfect score means the engine reasons as intended and nothing has broken since. It does *not* mean Bazus is
right 25 times out of 25 on real PCs. Only real PCs can say that.

## The real thing

Twelve faults have a `run.ps1` that makes them happen for real. One more writes the log entries a dying disk
would cause. The other twelve have no script, because breaking a battery, a graphics card or a power supply for
a test is a bad trade.

**Use a virtual machine, and take a snapshot first.** The scripts clean up after themselves, but a script cannot
clean up after a power cut. They refuse to run until you confirm, and they ask again on a real PC.

1. Install Bazus in the virtual machine and put `bazus.exe` on its path.
2. Leave it running **for a day**. Bazus needs to know what normal looks like, and without that the best answer
   you will get is "possible".
3. In Windows PowerShell, as administrator:
   ```
   .\lab\faults\10-runaway-process\run.ps1 -OnATestMachine
   ```
4. The script ends by asking Bazus, and prints the mark. Write it in [live-results.md](live-results.md),
   whatever it says.

Faults 11 and 13 take more than an hour, because a leak is slow by nature. Fault 2 takes two visits, four days
apart.

Before you start, run `bazus doctor` on the test machine. If a log or counter it needs is broken there, the
fault will be missed for reasons that have nothing to do with the rules.

## On GitHub, with every change

The [live workflow](../.github/workflows/live.yml) borrows a fresh Windows virtual machine from GitHub for
each of nine faults, starts recording, waits five minutes, runs the script and keeps the mark. The run's
summary has the table. Those machines are an hour old, so faults that need a day of history may rightly say
"possible". Faults 2, 12, 16 and 24 stay manual: they need four days, or would starve, fill or cut off the
machine that runs the job.
