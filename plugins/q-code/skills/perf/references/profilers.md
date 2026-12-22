# Profilers by language

Use what the project already has. Install nothing without asking the user. Profile a release-like build (optimizations on), with the same input as the baseline.

## Contents
- Quick pick
- Python, Rust, Go, C / C++, JavaScript
- Time that is not CPU time
- Memory
- Reading a result

## Quick pick

| Language | Time | Memory |
|---|---|---|
| Python | 3.15 and later: `python -m profiling.sampling run --pstats script.py` (samples, little overhead); before: `python -m cProfile -o out.prof script.py`, then `python -m pstats out.prof` (sort by cumulative) | `tracemalloc` (standard library) |
| Rust | `cargo bench` or a timing loop; a sampling profiler if installed (perf, Instruments, Windows Performance Recorder) | counting allocator in a test, heap profiler if installed |
| Go | `go test -bench . -cpuprofile cpu.out`, then `go tool pprof -top cpu.out` | `-memprofile mem.out`, `go tool pprof -sample_index=alloc_space` |
| C / C++ | `perf record` (Linux), Instruments (macOS), Visual Studio profiler (Windows), `gprof` | Valgrind massif; address sanitizer finds leaks, it does not measure use |
| JavaScript | `node --prof app.js`, then `node --prof-process <log>` for a text table; or `node --cpu-prof` and open the file in the browser Performance panel | `node --heap-prof`, browser Memory panel |

## Python

- `cProfile` counts every call and slows small functions down; start with the top 10 lines by `cumulative`.
- `profiling.sampling` (3.15) measures wall time by default; `--mode=cpu` leaves waiting out, and comparing the two shows how much the program waits. `attach <pid>` reads a running process of the same minor version and may need extra rights. For a run too short to sample, or exact call counts, use a tracing profiler (`cProfile`). Not verified here: no Python 3.15 was at hand, the options are from its documentation.
- Time a small piece with `timeit` (`python -m timeit -s "setup" "stmt"`); it repeats and takes the best.
- Typical wins: a loop that repeats a lookup, string `+=` in a loop (use `join`), a list searched with `in` (use a set or dict), reading a file line by line when it fits in memory, repeated parsing of the same text.

## Rust

- Build with `--release`; a debug build can be 10 to 100 times slower and points at the wrong spots.
- Typical wins: needless `clone()`, `Vec` without `with_capacity`, `String` building in a loop, locking in a hot path, bounds checks in an inner loop (iterators first).

## Go

- Benchmarks are `func BenchmarkX(b *testing.B)`; use `-benchmem` for allocations per operation.
- Two profiles of the same benchmark: `go tool pprof -top -diff_base old.out new.out`; a negative number is time saved.
- Several runs (`-count 10`) of old and new: `benchstat old.txt new.txt`, only when it is already installed.
- Typical wins: allocations in a hot loop (reuse buffers, `strings.Builder`), `fmt.Sprintf` in a hot path, map growth without a size hint, unneeded goroutines or channel hops.

## Time that is not CPU time

Take the wall time first and compare it with the CPU time (`time <command>`: `real` against `user` + `sys`). When the CPU time is much lower, the program waits for I/O, a lock, the network or a timer, and a CPU profiler points at the wrong place.

- Go: `go test -bench . -blockprofile block.out` (waiting on channels and locks) and `-mutexprofile mutex.out` (who holds the lock others wait for), both read with `go tool pprof -top`. CPU idle and still slow: `go test -bench . -trace trace.out`, then `go tool trace trace.out` opens a page in the browser; `go tool trace -pprof=sync trace.out > sync.pprof` gives a text profile without one.
- Go, memory or goroutines that only grow: the profile `goroutineleak` (Go 1.27), `pprof.Lookup("goroutineleak").WriteTo(os.Stdout, 1)` from `runtime/pprof`.
- Python: `--mode=wall` against `--mode=cpu` (3.15); before: log the time around each call to a file, database or service.
- Any language: time each outside call separately, count the calls (one query per row is the usual finding), and look at the longest gap in the log.
- Typical wins: batch the calls, run independent waits at the same time, hold a lock for less code, keep connections open. A faster loop changes nothing here.

## Memory

Separate three questions: how much is used at the peak, what keeps it alive, how many allocations happen. Measure the peak with the same input; compare the peak, not the average.

## Reading a result

- The top entry is a candidate, not a verdict: check it is on the path of the goal's scenario.
- A flat profile (no entry above 10 percent) means the design, not a line, is the cost: change the algorithm, batch the work or cache a result.
- If the gain is inside the min-max spread of the baseline, it is noise: do not claim it.
- I/O waits and network waits do not show as CPU time: see "Time that is not CPU time".
