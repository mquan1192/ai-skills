# Profilers by language

Use what the project already has. Install nothing without asking the user. Profile a release-like build (optimizations on), with the same input as the baseline.

## Contents
- Quick pick
- Python, Rust, Go, C / C++, JavaScript
- Memory
- Reading a result

## Quick pick

| Language | Time | Memory |
|---|---|---|
| Python | `python -m cProfile -o out.prof script.py`, then `python -m pstats out.prof` (sort by cumulative) | `tracemalloc` (standard library) |
| Rust | `cargo bench` or a timing loop; a sampling profiler if installed (perf, Instruments, Windows Performance Recorder) | counting allocator in a test, heap profiler if installed |
| Go | `go test -bench . -cpuprofile cpu.out`, then `go tool pprof -top cpu.out` | `-memprofile mem.out`, `go tool pprof -sample_index=alloc_space` |
| C / C++ | `perf record` (Linux), Instruments (macOS), Visual Studio profiler (Windows), `gprof` | Valgrind massif, address sanitizer for leaks |
| JavaScript | `node --prof` or `node --cpu-prof`, browser Performance panel | `--heap-prof`, browser Memory panel |

## Python

- `cProfile` shows calls and cumulative time; start with the top 10 lines by `cumulative`.
- Time a small piece with `timeit` (`python -m timeit -s "setup" "stmt"`); it repeats and takes the best.
- Typical wins: a loop that repeats a lookup, string `+=` in a loop (use `join`), a list searched with `in` (use a set or dict), reading a file line by line when it fits in memory, repeated parsing of the same text.

## Rust

- Build with `--release`; a debug build can be 10 to 100 times slower and points at the wrong spots.
- Typical wins: needless `clone()`, `Vec` without `with_capacity`, `String` building in a loop, locking in a hot path, bounds checks in an inner loop (iterators first).

## Go

- Benchmarks are `func BenchmarkX(b *testing.B)`; use `-benchmem` for allocations per operation.
- Typical wins: allocations in a hot loop (reuse buffers, `strings.Builder`), `fmt.Sprintf` in a hot path, map growth without a size hint, unneeded goroutines or channel hops.

## Memory

Separate three questions: how much is used at the peak, what keeps it alive, how many allocations happen. Measure the peak with the same input; compare the peak, not the average.

## Reading a result

- The top entry is a candidate, not a verdict: check it is on the path of the goal's scenario.
- A flat profile (no entry above 10 percent) means the design, not a line, is the cost: change the algorithm, batch the work or cache a result.
- If the gain is inside the min-max spread of the baseline, it is noise: do not claim it.
- I/O waits and network waits do not show as CPU time; time the wall clock as well.
