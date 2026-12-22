# Rust: Windows and Linux

For code that must work on both. Each line says where it comes from: **run** (compiled or run here with Rust 1.100.1), **std** (from the documentation or source of the standard library, not run on Windows), **general** (common knowledge, not checked). Report a line that is not **run** as unproven until it has run on the real system.

## Contents

- Checking the other side
- Files and paths
- Processes
- Text and pipes

## Checking the other side

- Code behind `#[cfg(windows)]` is not compiled on Linux, and the reverse. With the target installed (`rustup target list --installed`): `cargo check --offline --workspace --target x86_64-pc-windows-gnu`. `check` needs no linker. (run)
- `can't find crate for 'std'` means that the target is not installed: say that this side was not compiled. (run)
- `x86_64-pc-windows-msvc` is the usual target on Windows and links with the Visual Studio Build Tools; `x86_64-pc-windows-gnu` links with MinGW. A crate that builds C code behaves differently on the two. Do not switch a project from one to the other. (general)
- A `check` proves types, not behaviour. Tests of paths, processes and file locks need the real system: name them as not run.

## Files and paths

- `fs::canonicalize` on Windows returns an extended path that starts with `\\?\`. Some programs refuse it, and only parts with a backslash can be joined to it. To show or compare a path, use `std::path::absolute` (1.79); it does not follow links. (std)
- `fs::rename` replaces an existing file on both systems, and fails between two file systems. (std) On Windows it can also fail while another program holds the target open: retry a few times, then report. (general)
- Write a file that must not be half-written to a temporary name in the **same folder**, `sync_all`, then rename.
- File names that differ only in case are one file on a usual Windows or macOS disk, and two on Linux. A test on Linux does not find the clash. (general)
- `PathBuf` and `OsStr` hold names that are not Unicode. `to_string_lossy` is for messages only, never for opening a file.

## Processes

- On Windows the arguments of a process are one string that the child splits itself. `Command::arg` quotes for the usual C rules; a program with rules of its own can see something else. (std)
- `Command::new` with a `.bat` file goes through `cmd.exe`. `std` escapes the arguments, and returns an error for what it cannot escape. Do not rely on it, and never pass untrusted text to a batch file. (std)
- Tools installed as `.cmd` (many from npm) are not found by their bare name, because only `.exe` is added. Name the full file. (general)
- A child that writes a lot to a pipe that nobody reads stops. Use `output()`, or read stdout and stderr in two threads. (std)

## Text and pipes

- A closed pipe is `ErrorKind::BrokenPipe` on both: `std` maps two Windows codes to it. (std)
- `lines()` accepts `\n` and `\r\n`. Code that compares or hashes whole files sees the difference: `* text=auto eol=lf` or `-text` in `.gitattributes`. (run for `lines()`)
- `c_long` is 32 bits on Windows and 64 on Linux x64. In FFI use the `std::ffi::c_*` types, never `i64` for a C `long`. (run)
