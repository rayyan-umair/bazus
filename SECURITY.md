# Security

Bazus reads system logs, opens files from other people and has a server. Mistakes in those places matter.

## Reporting

Please do not open a public issue. Use **Security, Report a vulnerability** on this repository's GitHub page.
Say what you found and how to see it. You will get an answer, and credit if you want it.

## Where to look

| Place | What must hold |
| --- | --- |
| [`crates/casefile`](crates/casefile/src/lib.rs) | A hostile case file can be refused, but cannot crash, fill the memory or run anything |
| [`crates/casefile/src/redact.rs`](crates/casefile/src/redact.rs) | Names do not leave in the forms it claims to catch |
| [`crates/office`](crates/office/src/server.rs) | Nothing is visible without signing in, and a PC can only report as itself |
| [`crates/ask`](crates/ask/src/lib.rs) | Text from a log can influence a sentence at most, never an action |
| [`commands.rs`](apps/desktop/src-tauri/src/commands.rs) | The page can do what is on that list, and nothing else |
| [`crates/recorder/src/windows`](crates/recorder/src/windows) | Every `unsafe` block is sound |

## Known limits

- The installer is not signed yet.
- Anybody who can act as you on your PC can read your history.
- The fingerprint in a case file catches damage, not forgery.
- Redaction is a filter, not a guarantee.
