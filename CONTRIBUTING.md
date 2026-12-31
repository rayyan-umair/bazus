# Contributing

Thank you for looking. The most valuable thing you can send is **a problem that Bazus got wrong**.

## It blamed the wrong thing, or nothing

Open an issue with the "Bazus got it wrong" form. Say what it said, and what the cause turned out to be. Copy
the text from the Problems screen, or the output of `bazus problems`, after reading it for anything private.
Please do not attach a case file to a public issue: names are replaced, but no filter is perfect.

## Code

1. For anything larger than a fix, open an issue first, so nobody works for nothing.
2. A new rule needs a fault and a decoy. [docs/adding-a-rule.md](docs/adding-a-rule.md) walks through it.
3. Run `cargo fmt --all`, `cargo clippy --workspace --all-targets`, `cargo test --workspace`, and in
   `apps/interface`, `npm run format`, `npm run check` and `npm test`. Then `node tools/check-banners.mjs`,
   and `cargo run --bin bazus -- lab score --write lab/replay-results.md` if you touched a rule: the score
   is committed, and the checks fail when it is out of date.

## How the code reads

- **Comments say why.** The code already says what.
- **Every file opens with the same banner**: where you are, one line on what it is for, and who started it. The
  build checks this.
- **Plain names.** `suspects`, `weigh` and `settle` say more than `CorrelationManager`.
- **Text that people see is written for people.** No error codes without a sentence, no "please", no blame.
- **`unsafe` stays in `crates/recorder/src/windows`**, one Windows call at a time, with a reason.

## What will be turned down

Malware verdicts, automatic repairs, remote control and telemetry. They may be fine ideas for another program.
