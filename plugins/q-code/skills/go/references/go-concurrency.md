# Go: goroutines, context, shared data (`GO-CONC`)

Rule lines are copies of `shared/rules/go.rules.tsv`; the pack wins. A project rule wins over a pack rule. Examples built and vetted with Go 1.27.5 (Linux, 2026-12-22). Each block is a file body without its `package` line.

`go vet` finds `GO-CONC-02`, `-04`, `-07`, `-08` and `-10` (analyzers `lostcancel`, `copylocks`, `waitgroup`, `loopclosure`, `testinggoroutine`). `waitgroup` needs a Go 1.25 toolchain; with an older one, read for it. `GO-CONC-05` needs `go test -race` on a test that runs the goroutines; the race detector reports only the races that happen in that run. The scan pattern of `GO-CONC-01` gives candidates: a `go` statement in a function that names no context, channel or `WaitGroup`. The owner may sit elsewhere, so read before you report.

## Contents

`## Rules`: the list. `## Examples`: one section for each rule code that has an example.

## Rules

- GO-CONC-01 [high] Every goroutine has an owner that can stop it (context, closed channel) and wait for it (`WaitGroup`, result channel).
- GO-CONC-02 [high] The `cancel` function of `context.WithCancel`, `WithTimeout` or `WithDeadline` is called on every path, usually with `defer cancel()`.
- GO-CONC-03 [high] A goroutine that blocks on a send, a receive or a long loop also watches `ctx.Done()`, so it ends when the caller gives up.
- GO-CONC-04 [high] A value that holds a `sync.Mutex`, a `sync.WaitGroup` or another `sync` type is passed by pointer and never copied.
- GO-CONC-05 [critical] Data shared by goroutines, maps included, is read and written under one mutex, through a channel or with `sync/atomic`.
- GO-CONC-06 [high] Only the sending side closes a channel, and once; with several senders, one owner closes it after all of them have finished.
- GO-CONC-07 [high] `wg.Add` runs before the `go` statement, not inside the new goroutine; from Go 1.25, `wg.Go` does both.
- GO-CONC-08 [high] Where the `go` line of `go.mod` is below 1.22, a closure started in a loop takes the loop variable as an argument or a fresh copy.
- GO-CONC-09 [high] A goroutine that can fail hands its error to its owner; the error is not dropped or only logged.
- GO-CONC-10 [high] A test calls `t.Fatal`, `t.FailNow` and `t.Skip` from the test goroutine only; other goroutines call `t.Error` and return.
- GO-CONC-11 [high] The number of goroutines started for a batch has a limit (worker pool or semaphore); it does not grow with the input size.

## Examples

### GO-CONC-01, GO-CONC-03

```go
import (
	"context"
	"sync"
)

// Bad: nobody can stop or wait for the goroutine; it blocks for ever once the reader leaves
func badSquares(in []int) <-chan int {
	out := make(chan int)
	go func() {
		for _, v := range in {
			out <- v * v
		}
		close(out)
	}()
	return out
}

// Good: the caller stops it through ctx and waits through wg; the sender closes the channel
func squares(ctx context.Context, wg *sync.WaitGroup, in []int) <-chan int {
	out := make(chan int)
	wg.Add(1)
	go func() {
		defer wg.Done()
		defer close(out)
		for _, v := range in {
			select {
			case out <- v * v:
			case <-ctx.Done():
				return
			}
		}
	}()
	return out
}
```

### GO-CONC-01: work that outlives a request

The context of a request ends with the request. `context.WithoutCancel` (Go 1.21) keeps its values and drops its cancellation; such work still needs its own timeout and an owner.

```go
import (
	"context"
	"sync"
	"time"
)

// Bad in a handler: save fails as soon as the handler returns, and nobody waits for it
func badAfterReply(ctx context.Context, save func(context.Context) error) {
	go save(ctx)
}

// Good: wg belongs to the server, which waits for it at shutdown; report gets the error
func afterReply(ctx context.Context, wg *sync.WaitGroup, save func(context.Context) error, report func(error)) {
	ctx, cancel := context.WithTimeout(context.WithoutCancel(ctx), 30*time.Second)
	wg.Add(1)
	go func() {
		defer wg.Done()
		defer cancel()
		if err := save(ctx); err != nil {
			report(err)
		}
	}()
}
```

### GO-CONC-02

```go
import (
	"context"
	"time"
)

func work(ctx context.Context) error { return ctx.Err() }

// Bad: the timer and the child context stay alive until the parent ends
func badCall(ctx context.Context) error {
	ctx, _ = context.WithTimeout(ctx, time.Second)
	return work(ctx)
}

// Good
func call(ctx context.Context) error {
	ctx, cancel := context.WithTimeout(ctx, time.Second)
	defer cancel()
	return work(ctx)
}
```

### GO-CONC-04, GO-CONC-05

```go
import "sync"

type Counter struct {
	mu sync.Mutex
	n  map[string]int
}

// Bad: the receiver is a copy, so each call locks its own mutex and the map write races
func (c Counter) BadInc(k string) {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.n[k]++
}

// Good: pointer receiver; every read and write of n holds mu
func (c *Counter) Inc(k string) {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.n[k]++
}

func (c *Counter) Get(k string) int {
	c.mu.Lock()
	defer c.mu.Unlock()
	return c.n[k]
}
```

Two goroutines that write one map without a lock can stop the program with a fatal error that `recover` does not catch.

### GO-CONC-06, GO-CONC-07, GO-CONC-09, GO-CONC-11

```go
import (
	"errors"
	"sync"
)

// Bad: Wait can return before the goroutine has called Add
func badRun(job func()) {
	var wg sync.WaitGroup
	go func() {
		wg.Add(1)
		defer wg.Done()
		job()
	}()
	wg.Wait()
}

// Good: at most `limit` goroutines; Add before go; every error reaches the caller;
// the channel is closed once, after all senders have finished
func runAll(jobs []func() error, limit int) error {
	var wg sync.WaitGroup
	sem := make(chan struct{}, limit)
	errs := make(chan error, len(jobs))
	for _, job := range jobs {
		sem <- struct{}{}
		wg.Add(1)
		go func() {
			defer wg.Done()
			defer func() { <-sem }()
			errs <- job()
		}()
	}
	wg.Wait()
	close(errs)
	var all []error
	for err := range errs {
		all = append(all, err)
	}
	return errors.Join(all...)
}
```

`runAll` reads `job` inside the closure. That is correct from Go 1.22, where each pass has its own `job`. From Go 1.25: `wg.Go(func() { defer func() { <-sem }(); errs <- job() })` replaces `wg.Add(1)` and the whole `go` statement.

### GO-CONC-08

```go
// With `go 1.21` or lower in go.mod, every closure of the bad form sees the last value of v
func start(values []int, use func(int)) {
	for _, v := range values {
		go func(v int) { use(v) }(v) // the argument gives each goroutine its own copy
	}
}
```

The bad form is `go func() { use(v) }()` in the same loop. `start` shows the loop variable only: its goroutines still need an owner (`GO-CONC-01`).

### GO-CONC-10

```go
import "testing"

func compute() (int, error) { return 1, nil }

// Bad: FailNow (inside Fatal) must run on the test goroutine; here the test may end first
func TestBad(t *testing.T) {
	go func() {
		if _, err := compute(); err != nil {
			t.Fatal(err)
		}
	}()
}

// Good: the goroutine reports with Error and returns; the test waits for it
func TestGood(t *testing.T) {
	done := make(chan struct{})
	go func() {
		defer close(done)
		if _, err := compute(); err != nil {
			t.Error(err)
		}
	}()
	<-done
}
```
