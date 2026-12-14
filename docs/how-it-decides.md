# How it decides

*Rayyan*

## From a crash to a culprit

1. **Something went wrong.** A rule recognises a pattern: a service crashed, a disk was saturated.
2. **Who are the suspects?** Every change in the three days before.
3. **Is there a connection?** [`kin.rs`](../crates/engine/src/kin.rs) compares names the way a person would.
   *Print Spooler* and *Contoso Laser 400, printer driver* are related. Two things that merely share the word
   "Microsoft" are not. A crash report that names a file counts as well.
4. **How sure may we be?** [`weigh.rs`](../crates/engine/src/weigh.rs) asks five questions.

| Question | If the answer is no |
| --- | --- |
| Are the two related? | At most *possible*, and only with one lone suspect |
| Was the day before the change quiet? | *Possible* |
| Has it happened at least twice? | *Possible* |
| Is it the only related thing that changed? | *Possible* |
| Do we know the change came first? | *Possible* |

**Before Bazus arrived.** On its very first look Bazus has nothing of its own to compare with, but Windows
writes down the day each app was installed or updated. Apps from the past week become changes with a window
instead of a moment: some time during that day, widened by fourteen hours for time zones. A crash after the
window can still be *likely*. A crash inside it stays *possible*, because nobody knows which came first.

Performance problems have no "change" to blame. They are judged by share: who did most of the work while
everything else was waiting.

## Why three words and no percentage

"87% sure" claims that somebody counted. Nobody did. *Likely*, *possible* and *not enough evidence* each have
a definition you can check, and that is worth more than two digits.

## The rules

| | Rule | Kind |
| --- | --- | --- |
| 01 | [A service crashes after something changed](../crates/engine/src/rules/service_crash_after_change.rs) | problem |
| 02 | [A service crashes again and again for no visible reason](../crates/engine/src/rules/service_crash_loop.rs) | problem |
| 03 | [An app started crashing after a change](../crates/engine/src/rules/app_crash_after_update.rs) | problem |
| 04 | [An app always crashes in the same file](../crates/engine/src/rules/app_crash_same_place.rs) | problem |
| 05 | [An app keeps freezing](../crates/engine/src/rules/app_hang.rs) | problem |
| 06 | [Windows stopped with a blue screen](../crates/engine/src/rules/blue_screen.rs) | problem |
| 07 | [The PC restarted without shutting down](../crates/engine/src/rules/sudden_restart.rs) | problem |
| 08 | [The screen goes black for a moment](../crates/engine/src/rules/display_reset.rs) | problem |
| 09 | [Everything waited for the disk](../crates/engine/src/rules/disk_contention.rs) | problem |
| 10 | [One process kept the processor busy](../crates/engine/src/rules/processor_hog.rs) | problem |
| 11 | [An app keeps taking memory](../crates/engine/src/rules/memory_leak.rs) | problem |
| 12 | [The PC ran out of memory](../crates/engine/src/rules/memory_full.rs) | problem |
| 13 | [A process keeps opening things](../crates/engine/src/rules/handle_leak.rs) | problem |
| 14 | [Startup is getting slower](../crates/engine/src/rules/slow_startup.rs) | early warning |
| 15 | [The processor is being slowed down](../crates/engine/src/rules/running_hot.rs) | problem |
| 16 | [A drive is almost full](../crates/engine/src/rules/disk_filling.rs) | early warning |
| 17 | [A drive may be failing](../crates/engine/src/rules/disk_failing.rs) | early warning |
| 18 | [Windows found damage on a drive](../crates/engine/src/rules/damaged_file_system.rs) | problem |
| 19 | [A Windows update keeps failing](../crates/engine/src/rules/update_failing.rs) | problem |
| 20 | [A service cannot start](../crates/engine/src/rules/service_wont_start.rs) | problem |
| 21 | [A scheduled job keeps failing](../crates/engine/src/rules/task_failing.rs) | problem |
| 22 | [Backups have stopped](../crates/engine/src/rules/backup_stopped.rs) | early warning |
| 23 | [Wi-Fi keeps dropping](../crates/engine/src/rules/wifi_drops.rs) | problem |
| 24 | [Websites cannot be found](../crates/engine/src/rules/names_not_found.rs) | problem |
| 25 | [The battery is worn out](../crates/engine/src/rules/battery_worn.rs) | early warning |

When two rules describe the same trouble with the same thing, only the better supported one is shown.

## Across an office

One PC can say "it broke after this changed". Thirteen PCs can say more, because the healthy ones are a control
group. [`fleet.rs`](../crates/engine/src/fleet.rs) tries every driver, app version and setting, and asks how
well it separates the broken PCs from the healthy ones. Fisher's exact test then says how often chance alone
would deal a split that lopsided.

Two limits, so that nobody reads too much into it:

- It tries many facts, and with enough tries something will look special. That is why *likely* also requires a
  perfect split, with every broken PC on one side and no healthy one.
- If two facts split the office in the same way, Bazus names both and says it cannot tell them apart.

## Known blind spots

- It links things by name. A driver from a company whose name appears nowhere near the crash goes unnoticed.
- Read and write speed per process includes some cached and network traffic, so shares of disk work are close,
  not exact.
- It does not read memory dumps. For blue screens it knows the stop code and which drivers are new.
- Two causes that arrive together look like one, or like none.
- Before its first look, it knows install days for apps only. Drivers and settings changed before that are invisible.
