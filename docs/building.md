# Building it yourself

*Rayyan*

## What you need

| For | You need |
| --- | --- |
| Engine, lab, server, command line | Rust 1.89 or newer and a C compiler, on any system |
| The screens and the demo | Node.js 22 or newer |
| The desktop app | Both, on Windows 10 or 11. WebView2 is already part of Windows 11 |

## Everyday commands

```
cargo test --workspace                        # everything, including all faults
cargo run --bin bazus -- lab score            # the score, as a table
cargo run --bin bazus -- problems             # what Bazus thinks of this PC
cargo run --bin bazus -- doctor               # what Bazus can see on this PC
cargo run --bin bazus -- compare her.bazuscase  # how it differs from another one

cd apps/interface
npm ci
npm run dev                                   # the demo, in a browser
npm test

cd apps/desktop
npm ci
npm run dev                                   # the desktop app, with live reload
npm run build                                 # the installer
```

The recorder works on Windows only. On other systems everything else builds and runs, which is handy for
working on rules and screens.

## Refreshing generated files

Two files are made by the program and checked by the automated build:

```
cargo run --bin bazus -- lab score --write lab/replay-results.md
cargo run --bin bazus -- demo lab/demo/story.json apps/interface/src/api/demo-data.json
```

## Putting it on GitHub

1. Push the repository.
2. **The demo:** under *Settings, Pages*, choose *GitHub Actions* as the source. The `demo` workflow then
   publishes it with every push to `main`.
3. **A release:** push a tag like `v1.0.0`. The `release` workflow builds the installer and the command line
   tool, and prepares a draft release with their fingerprints. Read it, then publish it.

The installer is unsigned until you add a certificate, so Windows SmartScreen will warn people. The
[Tauri guide](https://v2.tauri.app/distribute/sign/windows/) explains how to add one.
