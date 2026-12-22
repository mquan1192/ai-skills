beta: no command checks the points of this file; a reader does.

# Low-level speed: memory, allocation, branches, threads

Reference for the perf skill. Read it only when the profiler has named a hot spot (rule 3) and the cheaper changes of step 4 (algorithm, data structure, caching, batching) are used up. Every change here still follows rules 4 to 6: one at a time, measured, same behaviour. Rules for one language: `q code rules <lang> --group PERF` (`rust`, `go`, `cpp`).

## Contents
- From the profile to a section
- Measured on one machine
- Memory layout
- Allocation
- Branches and vector code
- Threads
- Build settings
- Do not

## From the profile to a section

| Sign in the profile | Likely cost | Section |
|---|---|---|
| A loop over a large array, list or map is hot, and each step does little work | Cache misses | Memory layout |
| The allocator, the garbage collector or `memcpy` is near the top | Allocation and copies | Allocation |
| A hot loop holds an `if` on the data, or plain arithmetic over an array | Branch misses, scalar code | Branches and vector code |
| More threads give no gain; lock functions are near the top, or no lock is in sight | Contention, false sharing | Threads |

## Measured on one machine

Seven pairs that do the same work in a slow and a fast form. Intel Core i5-9500 (6 cores), Windows 10, g++ 13.1, median of 7 runs after one warm-up, 2026-12-22; other programs were running, and a second run moved the ratios by up to 25 percent. The numbers show how large an effect can be on one machine. They do not say what your program gains: that is for your own measurement.

| # | Work | Slow form | Fast form | `-O2`: ms, ratio | `-O3`: ratio |
|---|---|---|---|---|---|
| 1 | Sum a 4096 × 4096 `int` matrix | column by column | row by row | 138 / 6.3, 22× | 0.9× |
| 2 | Sum one `double` field of 4 million records | 64-byte records | the field in its own array | 27 / 4.3, 6× | 8× |
| 3 | Visit 8 million values | index chain in random order | in memory order | 863 / 3.4, 256× | 414× |
| 4 | 256-element scratch buffer, 2 million times | new `std::vector` each time | one vector, `assign` | 134 / 34, 4× | 0.5× |
| 5 | Two threads, one atomic counter each | counters side by side | 64 bytes apart | 1330 / 227, 6× | 7× |
| 6 | Sum the bytes ≥ 128 of 32 million | random order | sorted | 113 / 13.5, 8× | 6× |
| 7 | Four threads add to one total | a mutex for each add | local sum, merged once | 392 / 12.6, 31× | 35× |

Two rows changed sides at `-O3`. In row 1 the gap is gone (ratio 0.9). In row 4 the "fast" form became the slow one (270 ms against 140 ms; cause not looked into). So a tip that held on one build can be void or wrong on another: measure on the build that ships.

## Memory layout

- Keep data that is read together next to each other: an array of values, not nodes linked by pointers; visit it in memory order (rows 1 and 3). Row 3 mixes two costs: cache misses, and a chain in which each load waits for the one before.
- Take the hot field out of a wide record: a struct of arrays, or a hot part and a cold part (row 2).
- Make elements smaller: a 32-bit index in place of a pointer, a narrower integer where the range allows, fields ordered from large to small to cut padding.
- A cache line is 64 bytes on x86-64; some ARM64 chips use 128. Read the size from the target, do not assume it.
- A hash map or a tree with one node per entry pays a cache miss per lookup. For a small or fixed key set, measure a sorted array with binary search against it.

## Allocation

- Create the buffer once and reuse it in the loop; reserve the final size when it is known; pass the buffer into a function called in a loop (row 4 at `-O2`). Row 4 at `-O3` is the warning: check the gain on your build.
- Build text in one buffer, not through a temporary string for each item.
- In a language with a garbage collector, fewer allocations also mean less collector time. Go: `go test -bench . -benchmem` prints allocations per operation.
- A pool, an arena or another allocator is a design change: propose it with a before / after number, and only for a measured allocation hot spot.

## Branches and vector code

- A branch on unpredictable data is costly (row 6). Ways out: sort or partition the data first when later steps allow it, replace the `if` with arithmetic or a table lookup, or move the test out of the loop.
- A compiler sometimes removes such a branch itself. GCC reports what it did with `-fopt-info-vec` and `-fopt-info-vec-missed`. Checked here: as a function of its own, the loop of row 6 was reported "vectorized" at `-O3` and "missed" at `-O2`; inside the benchmark the gap stayed at both levels. Trust the timing, not the report alone.
- Help the compiler before writing vector code by hand: contiguous arrays, a plain counted loop, no call and no early exit in the body.
- A floating-point sum keeps its order of additions. A flag that lets the compiler reorder them (`-ffast-math` and its family) changes results: that is a behaviour change under rule 6.
- Intrinsics, `std::arch`, and flags that target the CPU of the build machine (`-march=native`, `target-cpu=native`): only with a measurement and the user's agreement. A binary built that way can crash on an older CPU.
- No branch hint (`likely`, `unlikely`, `#[cold]`) without a before / after number.

## Threads

- Fix the single-thread hot spot first (step 4 of the skill). More threads than cores do not speed up CPU-bound work.
- Share less: each thread works on its own data and the results are merged once (row 7). Keep a critical section short, and take a lock once for a batch, not for each item.
- False sharing: two threads write to different variables in the same cache line (row 5). The sign is no gain from more threads with no lock in sight. Keep data written by different threads at least one cache line apart: `alignas(64)` in C++, `#[repr(align(64))]` in Rust, padding fields in Go.
- A lock-free structure is not written by hand for speed without a measurement that shows the lock is the cost, and a review. Use the standard atomics, channels or a library the project already has. Correctness rules: `q code rules cpp --group CONC`, `q code rules rust --group ASYNC`, `q code rules go --group CONC`.

## Build settings

Profile and measure an optimised build. Link-time optimisation, profile-guided optimisation, the optimisation level and the number of code-generation units belong to the project: propose a change with a before / after number and wait for the user's agreement. Rows 1 and 4 show that the level alone can turn a result around.

## Do not

- No change from this file without a profile that names the hot spot and a measurement after it.
- No removed check (bounds, overflow, input validation) and no `unsafe` or unchecked access for speed without the user's agreement.
- No rewrite of code the profile does not show; with a flat profile, go back to step 4 of the skill.
