# Go: API, packages, tests, module (`GO-PROJ`)

Rule lines are copies of `shared/rules/go.rules.tsv`; the pack wins. A project rule wins over a pack rule. Examples built, vetted and run with Go 1.27.5 (Linux, 2026-12-22). Each block is a file body without its `package` line. No `go vet` analyzer covers this group: all six rules need a reader.

## Contents

- `## Rules`: the list
- `## Packages and names`
- `## Test commands`
- `## Examples`: interfaces and signatures, table test and fuzz test, time in tests
- `## go.mod (GO-PROJ-06)`
- `## Sources`

## Rules

- GO-PROJ-01 [high] An exported name keeps its signature and an exported interface gains no method, unless the user agreed to a breaking change.
- GO-PROJ-02 [medium] An interface is declared by the package that uses it and has only the methods used there; constructors return concrete types.
- GO-PROJ-03 [medium] A test that depends on time or goroutines runs in `synctest.Test` (Go 1.25) or waits on a channel; it does not sleep to wait for work.
- GO-PROJ-04 [medium] Code that parses input from outside has a fuzz test, and every input that failed stays as a seed in `testdata/fuzz`.
- GO-PROJ-05 [medium] A failure message of a test names the call, its input, the result and the expected value.
- GO-PROJ-06 [high] A new `require`, `replace`, `tool` or `toolchain` line, and a higher `go` line, enter `go.mod` only with the agreement of the user.

## Packages and names

- A package name is short, lower case and part of each call: `bytes.Buffer`, not `bytes.BytesBuffer`; no `util` or `common`.
- An interface has one to three methods. Do not export one only to mock it.
- Acronyms keep their case (`ID`, `URL`, `HTTP`). A getter has no `Get` prefix.
- Code that must not be imported from outside goes below `internal/`.
- A zero value is useful where it can be; no constructor that only sets defaults.

## Test commands

```
go test -shuffle=on ./...
go test -count=1 -run '^TestName$' ./<package>
go test -run '^$' -fuzz '^FuzzName$' -fuzztime 30s ./<package>
```

- `-shuffle=on` runs the tests in random order and prints the seed; `-shuffle=<seed>` repeats that order. It finds tests that depend on each other.
- `-count=1` ignores the cached result.
- `-fuzz` takes one package and one fuzz test. Without `-fuzztime` it runs for ever. `-run '^$'` skips the other tests.
- An input that fails is written to `testdata/fuzz/<FuzzName>/`. Keep the file: a plain `go test` runs it from then on.
- Files go to `t.TempDir()`, teardown to `t.Cleanup`; tests share no global state. A helper starts with `t.Helper()`.
- To compare values without a new module: `==`, `slices.Equal`, `maps.Equal` (Go 1.21) or `reflect.DeepEqual`. The standard package `cmp` only orders values; it shows no difference.

## Examples

### GO-PROJ-01, GO-PROJ-02

```go
import "context"

type Order struct{ ID, Note string }

// Store is exported and has users who implement it.
// Bad: a new method Count here breaks every implementation outside this module.
type Store interface {
	Load(id string) (Order, error)
}

// Good: the new ability is a second interface; a store without it still works
type Counter interface {
	Count() (int, error)
}

func Size(s Store) (n int, known bool, err error) {
	c, ok := s.(Counter)
	if !ok {
		return 0, false, nil
	}
	n, err = c.Count()
	return n, true, err
}

type DB struct{ orders map[string]Order }

// Good: the constructor returns the concrete type, so new methods break nobody
func NewDB() *DB { return &DB{orders: map[string]Order{}} }

// Good: the signature of Load stays; the new parameter comes with a new name, and Load calls it.
// A variadic parameter is a change too: `var load func(string) (Order, error) = db.Load` stops compiling.
func (d *DB) Load(id string) (Order, error) { return d.LoadContext(context.Background(), id) }

func (d *DB) LoadContext(ctx context.Context, id string) (Order, error) {
	return d.orders[id], ctx.Err()
}

// Good: the package that uses the store names the one method it needs
type loader interface {
	Load(id string) (Order, error)
}

func note(l loader, id string) (string, error) {
	o, err := l.Load(id)
	return o.Note, err
}
```

### GO-PROJ-04, GO-PROJ-05

```go
import (
	"fmt"
	"strings"
	"testing"
)

func parsePair(s string) (key, value string, err error) {
	key, value, ok := strings.Cut(s, "=")
	if !ok || key == "" {
		return "", "", fmt.Errorf("parse pair %q: want key=value", s)
	}
	return key, value, nil
}

func TestParsePair(t *testing.T) {
	tests := []struct {
		name, in, key, value string
		wantErr              bool
	}{
		{name: "simple", in: "a=1", key: "a", value: "1"},
		{name: "second sign belongs to the value", in: "a=b=c", key: "a", value: "b=c"},
		{name: "no key", in: "=1", wantErr: true},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			key, value, err := parsePair(tt.in)
			if (err != nil) != tt.wantErr {
				t.Fatalf("parsePair(%q) error = %v, want error: %v", tt.in, err, tt.wantErr)
			}
			// Bad: t.Error("wrong result")
			if key != tt.key || value != tt.value {
				t.Errorf("parsePair(%q) = %q, %q; want %q, %q", tt.in, key, value, tt.key, tt.value)
			}
		})
	}
}

// No panic on any input, and what was accepted can be put together again
func FuzzParsePair(f *testing.F) {
	f.Add("a=1")
	f.Add("=")
	f.Fuzz(func(t *testing.T, s string) {
		key, value, err := parsePair(s)
		if err != nil {
			return
		}
		if got := key + "=" + value; got != s {
			t.Errorf("parsePair(%q) = %q, %q; together %q", s, key, value, got)
		}
	})
}
```

### GO-PROJ-03

Inside `synctest.Test` (Go 1.25) the clock is fake: it moves on when every goroutine of the test is blocked, so an hour takes no real time. Waiting for the network or for a mutex does not count as blocked: use `net.Pipe` or a fake connection. The test ends when every goroutine started in it has ended, so give each one an end. Before Go 1.25, wait on a channel that the goroutine closes.

```go
import (
	"context"
	"errors"
	"testing"
	"testing/synctest"
	"time"
)

func waitUntil(ctx context.Context, every time.Duration, ready func() bool) error {
	tick := time.NewTicker(every)
	defer tick.Stop()
	for !ready() {
		select {
		case <-ctx.Done():
			return ctx.Err()
		case <-tick.C:
		}
	}
	return nil
}

// Bad: go waitUntil(...); time.Sleep(50 * time.Millisecond); then check: slow, and it fails on a busy machine
func TestWaitUntilStops(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		ctx, cancel := context.WithTimeout(t.Context(), time.Hour)
		defer cancel()
		start := time.Now()
		err := waitUntil(ctx, time.Minute, func() bool { return false })
		if took := time.Since(start); !errors.Is(err, context.DeadlineExceeded) || took != time.Hour {
			t.Errorf("waitUntil(never ready) = %v after %v; want %v after 1h", err, took, context.DeadlineExceeded)
		}
	})
}
```

## go.mod (GO-PROJ-06)

`go get`, `go mod tidy`, `go mod edit` and the flag `-mod=mod` can write `go.mod`. Before the report, compare `go.mod` and `go.sum` with their state at the start: a line you did not agree on with the user goes back.

## Sources

Ideas only, in this file's own words: go.dev/blog/module-compatibility, go.dev/blog/synctest (written for the Go 1.24 trial version; `synctest.Test` checked with Go 1.27.5), go.dev/doc/security/fuzz, Google Go Style Guide ("Useful test failures").
