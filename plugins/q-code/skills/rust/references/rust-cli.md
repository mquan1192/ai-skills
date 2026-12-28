# Rust: command-line programs

What goes wrong in small tools. The behaviour was run with Rust 1.100.1 on Linux; the example was also run with a closed pipe.

## Contents

- Rules of thumb
- Example

## Rules of thumb

- **Exit through `main`.** `std::process::exit` runs no destructor: a `BufWriter` that is still open loses its data, a temporary folder stays. Return `ExitCode`.
- **Output goes through one locked `BufWriter`** with `writeln!`, and is flushed at the end. `println!` takes the lock and flushes for each line, and panics when the reader closes the pipe (`tool | head -1`). Treat `ErrorKind::BrokenPipe` on stdout as a quiet end; on Windows `std` maps both of its closed-pipe codes to the same kind.
- **Messages for people go to stderr**, data to stdout. `fn main() -> Result<(), E>` prints the `Debug` form of the error: handle the error in `main` and print `Display`, then each `source()`.
- **An `io::Error` does not name the file.** Add the path where the call is made.
- **`std::env::args()` panics on an argument that is not Unicode.** Read paths with `args_os()`.
- **Input is hostile until checked.** `lines()` and `read_line` hold a whole line in memory: a file without a line end fills it. Limit the reader (`take`) where files come from others. In an error, quote a short, escaped part of the bad text (`{:?}`), not all of it.
- **Decide what a partial failure prints.** Results on stdout followed by an error are easy to mistake for a complete run.
- **One order for settings**: a command-line option wins over an environment variable, which wins over the configuration file, which wins over the default. The help text says so.
- Exit codes: 0 success, 1 the work failed, 2 wrong usage, unless the project has its own. Wrong or missing arguments never exit with 0.

## Example

```rust
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, ErrorKind, Read, Write};
use std::process::ExitCode;

const MAX_LINE: u64 = 64 * 1024;

fn copy_lines(path: &OsString, out: &mut impl Write) -> io::Result<()> {
    let mut input = BufReader::new(File::open(path)?);
    let mut line = Vec::new();
    loop {
        line.clear();
        let n = input
            .by_ref()
            .take(MAX_LINE + 1)
            .read_until(b'\n', &mut line)?;
        if n == 0 {
            return out.flush(); // a write error at drop would be lost
        }
        if n as u64 > MAX_LINE {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "line longer than 64 KiB",
            ));
        }
        out.write_all(&line)?;
    }
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let [path] = args.as_slice() else {
        eprintln!("usage: tool <file>");
        return ExitCode::from(2);
    };
    let mut out = BufWriter::new(io::stdout().lock());
    match copy_lines(path, &mut out) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.kind() == ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tool: {}: {e}", path.display());
            ExitCode::FAILURE
        }
    }
}
```
