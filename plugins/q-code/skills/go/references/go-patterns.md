# Go patterns and review points

Reference for the go skill. Short rules with the reason; the project's own conventions override them.

## Contents
- Errors
- Context
- Concurrency
- Packages, interfaces, naming
- Testing
- Review checklist

## Errors

- Return early on error; keep the happy path unindented.
- Wrap once per layer with `%w`; add what this layer knows (operation, id, path), not a copy of the inner text.
- Sentinel errors (`var ErrNotFound = errors.New("not found")`) for conditions callers branch on; a custom type implementing `Error()` when callers need data (`errors.As`).
- `errors.Join` (or a slice of errors) when several failures are collected.
- Do not log and return the same error; do one of them. Log at the top of the call chain.
- `defer f.Close()` on a writer hides the close error: assign it to the named result when the data matters.

## Context

- First parameter, named `ctx`. Create at the edge (`main`, request handler); pass down.
- `context.WithTimeout` / `WithCancel` always paired with `defer cancel()`.
- Values in context only for request-scoped data (trace id), never for optional parameters.
- Long loops check `ctx.Err()` or select on `ctx.Done()`.

## Concurrency

- Start goroutines only when there is real concurrent work; know who stops them and how errors come back (`errgroup`-style pattern, or a result channel).
- The sender closes a channel, never the receiver. A nil channel blocks forever; a closed one never blocks.
- Capture loop variables explicitly if the Go version in `go.mod` is older than 1.22.
- `sync.Mutex` zero value is ready; do not copy a struct that holds one.
- Unbuffered channels synchronize; buffered ones need a reason for the size.

## Packages, interfaces, naming

- Package names short and lower case, no `util` / `common`; the package name is part of the call (`bytes.Buffer`, not `bytes.BytesBuffer`).
- Interfaces belong to the consumer and have one to three methods. Do not export an interface just to mock it.
- Acronyms keep their case (`ID`, `URL`, `HTTP`). Getters have no `Get` prefix.
- `internal/` for code that must not be imported from outside.
- Zero values should be useful; avoid constructors that only set defaults.

## Testing

- Table-driven tests; name each case; use `t.Run`. Compare with `cmp`-style helpers from the standard library only if no module may be added (`reflect.DeepEqual` or manual checks).
- `t.TempDir()` for files; `t.Cleanup` for teardown; no global state shared between tests.
- `go test -race`, `-count=1` to defeat the cache, `-run` to narrow.
- Benchmarks: `b.ReportAllocs()`, reset the timer after setup.

## Review checklist

- [ ] `gofmt -l .` empty, `go vet` clean, tests pass (results quoted).
- [ ] No change in `go.mod` / `go.sum`, or approved.
- [ ] Every error checked and wrapped with `%w` where it crosses a layer.
- [ ] Blocking calls take a context; every goroutine has a stop path.
- [ ] Exported API changes listed and documented.
- [ ] A test covers the change (a failing one first for a bug).
