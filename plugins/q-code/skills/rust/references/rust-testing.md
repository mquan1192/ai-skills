# Rust: tests (`RUST-TEST`)

Rule lines are copies of `shared/rules/rust.rules.tsv`; the pack wins. A project rule wins over a pack rule. The example and the commands were run with cargo 1.100.1. The rules `RUST-PROJ-10` to `-13` in `rust-project.md` belong here too.

## Contents

- Rules
- What a test checks
- Tests run at the same time
- Commands
- Example: pin the output of a program

## Rules

- RUST-TEST-01 [high] A test asserts behaviour that a caller can see; it does not repeat the constants or the branches of the code.
- RUST-TEST-02 [high] Tests share no state: no fixed file name in a shared folder, no `set_var`, no change of the current directory; each test has its own temp path.
- RUST-TEST-03 [medium] A fixture path starts at `CARGO_MANIFEST_DIR`, never at the current directory.
- RUST-TEST-04 [medium] `#[should_panic]` names the message (`expected = "…"`); `#[ignore]` gives its reason.
- RUST-TEST-05 [medium] A test runs the built binary (`CARGO_BIN_EXE_<name>`) on files under `tests/data` and compares exit code, stdout and stderr: this pins the output format.
- RUST-TEST-06 [medium, beta] Property or snapshot tests use the crate the project already has; without one, a table of cases in a loop with the case named in the assert message.

## What a test checks

- **The bug first**: the new test fails on the old code, with the failure the user described. Run it there once.
- **Input that hurts**: empty, one, the largest value, non-ASCII text, a line without a line end, input split in the middle, an error half-way.
- A case of a table is named in the message: `assert_eq!(parse(text), want, "input {text:?}")`.
- `use super::*` in `#[cfg(test)] mod tests` reaches private items. `tests/` sees the public interface only: use it for what users rely on.

## Tests run at the same time

The tests of one binary run in parallel threads of one process.

- Temporary files go under `env!("CARGO_TARGET_TMPDIR")` (in `tests/` and `benches/` only), with the test's own name in the path.
- `sleep` is not synchronisation. Wait on a channel, a barrier or a join, and give the wait a limit.

## Commands

| Need | Command |
|---|---|
| One test, with its output | `cargo test --offline <name> -- --exact --nocapture` |
| Compile the tests only | `cargo test --offline --no-run` |
| Doc tests (not part of `--all-targets`) | `cargo test --offline --doc` |
| Is state shared between tests? | `-- --test-threads=1`: a diagnosis, not a fix |

`--exact` needs the full path of the test, `module::tests::name`. A filter that matches nothing still passes with "0 passed": read the count.

## Example: pin the output of a program

`tests/golden.rs`, for a program named `tool`. Cargo builds it first and sets `CARGO_BIN_EXE_tool`.

```rust,ignore
use std::{error::Error, fs, path::Path, process::Command};

#[test]
fn golden_files_match() -> Result<(), Box<dyn Error>> {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let mut cases = 0;
    for entry in fs::read_dir(&data)? {
        let input = entry?.path();
        if input.extension().is_none_or(|e| e != "in") {
            continue;
        }
        let out = Command::new(env!("CARGO_BIN_EXE_tool")).arg(&input).output()?;
        let want = fs::read(input.with_extension("out"))?;
        assert!(out.status.success(), "{input:?}: {}", String::from_utf8_lossy(&out.stderr));
        assert!(out.stdout == want, "{input:?}: got {}", String::from_utf8_lossy(&out.stdout));
        cases += 1;
    }
    assert!(cases > 0, "no case found in {data:?}");
    Ok(())
}
```

It compares bytes, not text, and fails when the folder is empty. On Windows, stop git from changing the line ends of the data: `tests/data/** -text` in `.gitattributes`.
