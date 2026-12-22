beta: no check command yet

# Go: speed and memory (`GO-PERF`)

Rule lines are copies of `shared/rules/go.rules.tsv`; the pack wins. A project rule wins over a pack rule. Examples built and vetted with Go 1.27.5 (Windows, 2026-12-22); no timing was measured for them. Each block is a file body without its `package` line.

Use this file after a measurement names the slow or large part. The method (baseline, one change, measure again) is in the perf skill.

## Contents

`## Rules`: the list. `## Measure (GO-PERF-01)`. `## Examples`: one section for each rule code that has an example.

## Rules

- GO-PERF-01 [medium] A change made for speed or memory comes with a benchmark or a profile taken before and after it.
- GO-PERF-02 [medium] A slice or map whose final size is known is created with that capacity.
- GO-PERF-03 [medium] A small part of a large slice or string that is kept for long is copied, so the large backing array can be freed.
- GO-PERF-04 [medium] A benchmark keeps setup out of the timed loop (`b.Loop` from Go 1.24, else `b.ResetTimer`) and uses its result.

## Measure (GO-PERF-01)

```
go test -run "^$" -bench . -benchmem -count 10 ./<package>
go test -run "^$" -bench <Name> -cpuprofile cpu.out ./<package>
go tool pprof -top cpu.out
```

- Run the benchmark before and after the change with the same `-count`, on the same idle machine, and report both sets of numbers. One run proves nothing: quote the spread.
- `-benchmem` prints bytes and allocations per operation. A lower allocation count is a result of its own.
- `-memprofile mem.out` gives the allocation profile; `go tool pprof -top -sample_index=alloc_space mem.out` lists it.
- Tests and benchmarks run project code: trusted code only.

## Examples

### GO-PERF-02, GO-PERF-03

```go
import "slices"

type User struct{ ID int }

// Bad: ids grows several times, and each growth copies it
func badIDs(users []User) []int {
	var ids []int
	for _, u := range users {
		ids = append(ids, u.ID)
	}
	return ids
}

// Good: one allocation
func ids(users []User) []int {
	ids := make([]int, 0, len(users))
	for _, u := range users {
		ids = append(ids, u.ID)
	}
	return ids
}

// Bad: the 8 bytes keep the whole packet alive (the caller has checked the length)
func badHeader(packet []byte) []byte { return packet[:8] }

// Good: a copy of its own (slices.Clone: Go 1.21; strings.Clone for a string: Go 1.20)
func header(packet []byte) []byte { return slices.Clone(packet[:8]) }
```

`GO-PERF-03` is for a part that outlives the large value. A part used and dropped inside one function needs no copy.

### GO-PERF-04

```go
import "testing"

type User struct{ ID int }

func ids(users []User) []int {
	ids := make([]int, 0, len(users))
	for _, u := range users {
		ids = append(ids, u.ID)
	}
	return ids
}

// Go 1.24 and later: setup before the loop is not timed; b.Loop keeps the call from being removed
func BenchmarkIDs(b *testing.B) {
	users := make([]User, 1000)
	for b.Loop() {
		ids(users)
	}
}

var sink []int

// Before Go 1.24: reset the timer after setup and store the result
func BenchmarkIDsOld(b *testing.B) {
	users := make([]User, 1000)
	b.ReportAllocs()
	b.ResetTimer()
	for i := 0; i < b.N; i++ {
		sink = ids(users)
	}
}
```
