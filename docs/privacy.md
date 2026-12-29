# What it reads, stores and sends

*Rayyan*

A program that watches your PC owes you this page.

## Reads

| What | How often |
| --- | --- |
| Processor, memory and disk use, and the same per process: name, processor, memory, read and write speed, open handles | Every 2 seconds |
| New entries in the System, Application, Task Scheduler, Wi-Fi, Defender, Print and startup performance logs | Every 10 seconds |
| Installed drivers, apps, services and startup items, with their versions | Every 2 minutes |
| Windows build, power plan, fast startup, page file, proxy, DNS servers, and *how many* entries the hosts file has | Every 2 minutes |
| Free space on each drive | Every hour |
| What each drive and the battery say about their own health | Twice a day |

**Never reads:** the Security log, your files, the command lines of running programs, window titles, what you
type, which websites you visit, or the network's content. One nuance: when Windows fails to look up an address,
it writes that address in its own log, and Bazus keeps that entry.

## Stores

Everything above, in `%LOCALAPPDATA%\Bazus`, at most 256 MB. Other people who use the PC cannot open that
folder unless they are administrators. An AI key you type in setup goes to Windows Credential Manager, never
into a file. Most log entries below "error" are never stored. Uninstalling does not
remove the folder, so delete it yourself when you no longer want the history, together with the **Bazus**
entry in Credential Manager if you saved an AI key.

## Sends

Nothing, unless you do one of these:

| You | What leaves | To whom |
| --- | --- | --- |
| Save a case and send it | The last three days, and the list of drivers, apps, services, startup items and settings, with names replaced | Whoever you send it to |
| Join an office, in setup or with `bazus join` | Problems, changes and the list of drivers, apps, services, startup items and settings, with names replaced, every 5 minutes | The server in the join file, and only that one |
| Set an AI service outside this PC, and ask | Your question and the one problem it is about, with names replaced | The address you entered |

There is no telemetry, no update check and no account.

## How names are replaced

User names in paths, email addresses, links, network shares, IP and hardware addresses, account numbers,
Wi-Fi names, looked-up addresses, and the name of you and your PC become `user-1`, `network-1` and so on. The
same value gets the same stand-in, so the story still makes sense.
See [`redact.rs`](../crates/casefile/src/redact.rs).

The addresses of your DNS servers are the one exception. They stay readable in cases and office reports, because a
wrong one is exactly what a comparison should find.

**This is a careful filter, not a guarantee.** An app can write anything into a log, in any form. Treat a case
file like a screenshot of your desktop.

## Changes

Nothing. The one exception is **End task**. You have to press it twice, and it refuses processes that Windows
needs.
