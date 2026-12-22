# Cargo in an agent session

How to run cargo without a download, read its errors, and check the parts of a project that the default commands leave out. Run with cargo 1.100.1 and rustup 1.28.2 on 2026-12-22, except the last section.

## Contents

- Toolchain and network
- Reading errors
- Workspaces
- Features and targets
- Lock file and automatic fixes
- Library documentation
- Long builds
- Extra tools

## Toolchain and network

- Read `rust-toolchain.toml` (or `rust-toolchain`) first. When it pins a version that is not installed, **any** `cargo` or `rustup` command in that folder downloads it. `--offline` does not stop that: it is a flag of cargo, not of rustup. Set `RUSTUP_AUTO_INSTALL=0` for every command. `toolchain '…' is not installed` is then a question for the user.
- `no matching package named '…' found` under `--offline` means that the crate is not in the local cache. Stop and ask. Do not drop `--offline`, although the help line of cargo proposes it. `version … is yanked`: the same.
- With a toolchain below 1.85, `no matching package` also comes for cached crates, because older cargo reads another registry folder: report that this build could not run offline.
- No `cargo` on PATH: look in `~/.cargo/bin` (Windows: `%USERPROFILE%\.cargo\bin`). No cargo at all: say that nothing was compiled.

## Reading errors

- `--message-format=short` prints one line for each error, `file:line:col: error[E0308]: …`. Fix the **first** error, then run again: later ones often follow from it.
- `rustc --explain E0502` works offline. The `help:` line of rustc is often the right fix, but check a proposed `.clone()` or `'static` before you accept it.

## Workspaces

- In a workspace whose root is a package too, `cargo check`, `clippy` and `test` look at the root package only. A broken member still gives exit code 0. Use `--workspace` for the final run, `-p <crate>` for the quick loop.
- `cargo metadata --offline --no-deps --format-version 1` lists the packages, features and targets.
- A member gets the lints of the workspace only with `[lints] workspace = true`.
- Two crates in one build share their features: check a member alone (`-p`) as well when it must also work alone.

## Features and targets

- Only the active features are compiled. With features in the manifest: the default set, `--no-default-features`, `--all-features`. Features that exclude each other: each set that the README or the CI file names.
- Code for another system, and how to check it: `rust-platform.md`.

## Lock file and automatic fixes

- Do not run `cargo update`. A changed `Cargo.lock` is listed in the report. With `--locked` the build fails instead of changing it.
- `cargo fix` and `cargo clippy --fix` edit many files. Use them on a clean tree only, and read the diff.
- `cargo fmt --check -- -l` lists the files that differ. `rustfmt --edition <edition> <file>` also rewrites the modules that the file declares. For one file only: `rustfmt --edition <edition> < <file>`, then write the output back.

## Library documentation

A broken link in a doc comment passes check, clippy and test. For a library:

```
RUSTDOCFLAGS="-D warnings" cargo doc --offline --no-deps --workspace
```

## Long builds

- A cold build can take minutes: run it in the background, and never two cargo commands on one target folder (the second waits for the lock). Do not run `cargo clean`.
- `cargo test <name> -- --exact --nocapture` for one test. `-- --test-threads=1` helps to find state that tests share; it does not fix it.

## Extra tools

`cargo nextest`, `deny`, `audit`, `vet`, `semver-checks`: use one only when it is installed and the project uses it. Not run here.
