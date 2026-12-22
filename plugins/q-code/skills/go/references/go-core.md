# Go: errors, resources, data (`GO-CORE`)

Rule lines are copies of `shared/rules/go.rules.tsv`; the pack wins. A project rule wins over a pack rule. Examples built and vetted with Go 1.27.5 (Linux, 2026-12-22). Each block is a file body without its `package` line.

`go vet` finds `GO-CORE-04`, `-08` and `-10` (analyzers `errorsas`, `httpresponse`, `stdversion`). `stdversion` needs a Go 1.23 toolchain; with an older one, read for it. The others need a reader.

## Contents

`## Rules`: the list. `## Examples`: one section for each rule code that has an example.

## Rules

- GO-CORE-01 [high] Every returned `error` is checked at once; one that is discarded on purpose is assigned to `_` with a comment that says why.
- GO-CORE-02 [medium] An error that crosses a layer is wrapped once with what this layer knows: `%w` if callers may match it, `%v` if not; it is not both logged and returned.
- GO-CORE-03 [high] Errors are compared with `errors.Is` and `errors.As`, never with `==` on an error that may be wrapped, and never by message text.
- GO-CORE-04 [high] The target of `errors.As` is a non-nil pointer to a type that implements `error`, or to an interface type.
- GO-CORE-05 [high] A function with an `error` result returns the literal `nil` on success, never a nil pointer of a concrete error type.
- GO-CORE-06 [high] The error of `Close` is checked on a file or writer that was written to; a bare `defer f.Close()` is for read-only handles.
- GO-CORE-07 [medium] A resource opened once per loop pass is released in that pass: the body is a function with its own `defer`, not a `defer` in the loop.
- GO-CORE-08 [high] An HTTP response body is closed on every path, and `defer resp.Body.Close()` stands after the error check of the call.
- GO-CORE-09 [high] A slice or map taken from a caller, or handed out to one, is copied before it is stored or changed, unless sharing is the documented intent.
- GO-CORE-10 [medium] The code uses no standard-library symbol newer than the `go` line of `go.mod`.
- GO-CORE-11 [high] An HTTP client sets `Timeout` and a server sets `ReadHeaderTimeout`: with the zero values a slow peer can hold a connection for ever.
- GO-CORE-12 [medium] A type assertion uses the two-value form `v, ok := x.(T)`, unless a wrong type can only be a programmer error.
- GO-CORE-13 [high] `rows.Close` is deferred after the error check of the query, and `rows.Err` is checked after the loop over the rows.
- GO-CORE-14 [high] A file name from outside is opened through `os.Root` (Go 1.24) or checked with `filepath.IsLocal` first; joining paths alone is no protection.

## Examples

### GO-CORE-01, GO-CORE-02, GO-CORE-03

```go
import (
	"errors"
	"fmt"
	"io/fs"
	"os"
)

// Bad: the error of Remove is lost, and the check depends on message text
func badClean(path string) bool {
	os.Remove(path)
	_, err := os.Stat(path)
	return err != nil && err.Error() == "file does not exist"
}

// Good: checked at once, wrapped once, compared with errors.Is; %w lets callers match the inner error
func clean(path string) error {
	if err := os.Remove(path); err != nil && !errors.Is(err, fs.ErrNotExist) {
		return fmt.Errorf("clean %s: %w", path, err)
	}
	return nil
}
```

A layer either logs an error or returns it; the top of the call chain logs. `%w` makes the inner error part of the API; use `%v` where callers must not depend on it.

### GO-CORE-04

```go
import (
	"errors"
	"io/fs"
)

// Bad: the target is a value, not a pointer; errors.As panics at run time
func badPath(err error) string {
	var pe fs.PathError
	if errors.As(err, pe) {
		return pe.Path
	}
	return ""
}

// Good: *fs.PathError implements error; the target is a pointer to it
func path(err error) string {
	var pe *fs.PathError
	if errors.As(err, &pe) {
		return pe.Path
	}
	return ""
}
```

From Go 1.26, `errors.AsType[T](err)` does the same without a target. `%w` with a pointer `*E` where `E` itself is the error type defeats `errors.As` and `errors.Is`; `go vet` 1.27 reports it.

### GO-CORE-05

```go
type ParseError struct{ Line int }

func (e *ParseError) Error() string { return "parse error" }

// Bad: the result is an interface that holds a nil *ParseError, so `err != nil` is true on success
func badCheck(ok bool) error {
	var p *ParseError
	if !ok {
		p = &ParseError{Line: 1}
	}
	return p
}

// Good
func check(ok bool) error {
	if !ok {
		return &ParseError{Line: 1}
	}
	return nil
}
```

### GO-CORE-06

```go
import (
	"errors"
	"os"
)

// Bad: a full disk may show only in Close, and that error is dropped
func badSave(path string, data []byte) error {
	f, err := os.Create(path)
	if err != nil {
		return err
	}
	defer f.Close()
	_, err = f.Write(data)
	return err
}

// Good: the close error joins the named result (errors.Join: Go 1.20)
func save(path string, data []byte) (err error) {
	f, err := os.Create(path)
	if err != nil {
		return err
	}
	defer func() { err = errors.Join(err, f.Close()) }()
	_, err = f.Write(data)
	return err
}
```

### GO-CORE-07

```go
import "os"

// Bad: every file stays open until badTotal returns
func badTotal(paths []string) (int64, error) {
	var total int64
	for _, p := range paths {
		f, err := os.Open(p)
		if err != nil {
			return 0, err
		}
		defer f.Close()
		st, err := f.Stat()
		if err != nil {
			return 0, err
		}
		total += st.Size()
	}
	return total, nil
}

// Good: one call per pass; its defer runs when the pass ends
func size(p string) (int64, error) {
	f, err := os.Open(p)
	if err != nil {
		return 0, err
	}
	defer f.Close()
	st, err := f.Stat()
	if err != nil {
		return 0, err
	}
	return st.Size(), nil
}
```

### GO-CORE-08

```go
import (
	"io"
	"net/http"
)

// Bad: resp is nil when err is not, so the deferred call panics
func badGet(c *http.Client, url string) ([]byte, error) {
	resp, err := c.Get(url)
	defer resp.Body.Close()
	if err != nil {
		return nil, err
	}
	return io.ReadAll(resp.Body)
}

// Good
func get(c *http.Client, url string) ([]byte, error) {
	resp, err := c.Get(url)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	return io.ReadAll(resp.Body)
}
```

### GO-CORE-09

```go
import "slices"

type Config struct{ hosts []string }

// Bad: the caller still holds the same backing array and can change the hosts later
func (c *Config) BadSetHosts(h []string) { c.hosts = h }

// Good (slices.Clone: Go 1.21; before that, append([]string(nil), h...))
func (c *Config) SetHosts(h []string) { c.hosts = slices.Clone(h) }
func (c *Config) Hosts() []string     { return slices.Clone(c.hosts) }
```

`b := append(a[:2], x)` also writes into the array of `a` when `a` has spare capacity: copy first, or cut the capacity with `a[:2:2]`.

### GO-CORE-10

Examples: `errors.Join` 1.20; `slices` and `maps` 1.21; `for range n` 1.22. Raising the `go` line is a question for the user.

`go vet` reports a too new symbol only when the `go` line is 1.21 or higher (seen with Go 1.27.5). Below 1.21, check by hand.

### GO-CORE-11

```go
import (
	"net/http"
	"time"
)

// Bad: http.Get uses http.DefaultClient, which has no time limit
func badFetch(url string) (*http.Response, error) { return http.Get(url) }

// Good: the limit covers the whole exchange, reading the body included
var client = &http.Client{Timeout: 10 * time.Second}

// Good: a peer that sends its headers slowly is cut off
func newServer(addr string, h http.Handler) *http.Server {
	return &http.Server{Addr: addr, Handler: h, ReadHeaderTimeout: 5 * time.Second}
}
```

### GO-CORE-14

```go
import (
	"fmt"
	"os"
	"path/filepath"
)

// Bad: Join only cleans the path; the name "../../etc/passwd" leaves dir
func badOpen(dir, name string) (*os.File, error) { return os.Open(filepath.Join(dir, name)) }

// Good from Go 1.24: refuses "..", absolute names and symbolic links that lead out of dir
func openIn(dir, name string) (*os.File, error) { return os.OpenInRoot(dir, name) }

// Good from Go 1.20, for the name only: a symbolic link inside dir can still lead out
func openLocal(dir, name string) (*os.File, error) {
	if !filepath.IsLocal(name) {
		return nil, fmt.Errorf("file name %q leaves the folder", name)
	}
	return os.Open(filepath.Join(dir, name))
}
```
