# Replay results

Written by `bazus lab score`. Do not edit by hand.

These are replays: short stories, written together with the rules, that play back what a PC
would have recorded. They show that the engine reasons as intended and keeps doing so after
every change. They do not show how often Bazus is right on real PCs. For that, run the
scripts on a test machine and fill in `live-results.md`.

| | Right | False blame |
| --- | --- | --- |
| Faults | 25 of 25 | 0 |
| Decoys | 11 of 11 | 0 |

## Faults

| | What happens | Can be caused for real | Result |
| --- | --- | --- | --- |
| 01 | A printer driver breaks printing | yes | right |
| 02 | A service crashes over and over | yes | right |
| 03 | An app update makes the app crash | yes | right |
| 04 | An add-in crashes its host | no | right |
| 05 | An app freezes while the disk is busy | no | right |
| 06 | A graphics driver causes blue screens | no | right |
| 07 | The power goes out | no | right |
| 08 | The screen goes black for a moment | no | right |
| 09 | A backup and a scan share one disk | yes | right |
| 10 | One process takes the whole processor | yes | right |
| 11 | An app leaks memory | yes | right |
| 12 | The PC runs out of memory | yes | right |
| 13 | A process never closes what it opens | yes | right |
| 14 | A new startup app slows the morning | no | right |
| 15 | A laptop overheats | no | right |
| 16 | A drive fills up | yes | right |
| 17 | A disk starts to die | log entries only | right |
| 18 | Losing power damages the file system | no | right |
| 19 | An update fails because the disk is full | no | right |
| 20 | A setting stops a service from starting | yes | right |
| 21 | A scheduled job keeps failing | yes | right |
| 22 | Backups stop without an error | no | right |
| 23 | A Wi-Fi driver drops the connection | no | right |
| 24 | A wrong DNS server | yes | right |
| 25 | A worn-out battery | no | right |

## Decoys

| | What happens | Can be caused for real | Result |
| --- | --- | --- | --- |
| 01 | A crash after an unrelated update | no | right |
| 02 | One crash, once | no | right |
| 03 | It was broken before the update | no | right |
| 04 | Two related changes at once | no | right |
| 05 | No history from before | no | right |
| 06 | The change was noticed late | no | right |
| 07 | An app that grows and shrinks | no | right |
| 08 | A big download | no | right |
| 09 | Taking the laptop home | no | right |
| 10 | A short burst of disk activity | no | right |
| 11 | A browser fills up over the morning | no | right |
