# Adding a rule

*Rayyan*

A rule recognises one kind of trouble. Most are under 80 lines. The hard part is knowing when *not* to speak.

## 1. Write the story first

Make a folder like `lab/faults/26-your-fault` with a `fault.json`. Describe a week on a PC where this goes
wrong, and write down what Bazus should say:

```json
{
  "number": 26,
  "title": "The clock is wrong",
  "what_happens": "One sentence a person would use.",
  "method": "replay",
  "length": "8d",
  "expect": { "rule": "wrong-clock", "confidence": "likely", "culprit": "Time service" },
  "story": [
    { "at": "7d 10:00", "event": { "source": "Time-Service", "code": 36, "level": "warning" }, "every": "1h", "times": 4 }
  ]
}
```

`at` is a day and a time. A load can climb, as in `"memory": [40, 85]`. The format is explained at the top of
[`story.rs`](../crates/lab/src/story.rs).

## 2. Write the innocent version

Add a decoy in `lab/decoys`: the same log entries with a harmless explanation. Leave out `expect`. If you cannot
think of one, the rule is probably not ready.

## 3. Write the rule

Copy the closest file in [`crates/engine/src/rules`](../crates/engine/src/rules). Give it the next number, then
add it to both lists in `mod.rs` and raise the length of the array.

- Use `suspects::find` when a change could be the cause. It handles timing, names and doubt for you.
- Use `Draft` to write the result. `why` is for the reasoning and `next` for one thing a person can do.
- A finding without evidence stops the tests. That is on purpose.

If your rule needs an event that is not an error, add it to `USEFUL` in
[`sift.rs`](../crates/recorder/src/sift.rs), or it will never be stored. If it should read well on the Events
screen, give it a sentence in [`phrasebook.rs`](../crates/view/src/phrasebook.rs).

## 4. See what happens

```
cargo test --workspace
cargo run --bin bazus -- lab score --write lab/replay-results.md
```

The tests also cut every story short at seven different points. Bazus may know less halfway through, but it
must never be sure of something wrong.

## Before you send it

- Would you say this sentence to a person standing next to their broken PC?
- What happens on a PC that was installed an hour ago?
- What else could cause the same log entries?
