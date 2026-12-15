package main

// Helpers that reproduce the small Python behaviours the router relies on, so that both routers decide alike.

import (
	"encoding/json"
	"math"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"time"
	"unicode"
	"unicode/utf8"
)

type M = map[string]any

// isPySpace is str.isspace(): Python also counts \x1c-\x1f, which Go's unicode.IsSpace does not.
func isPySpace(r rune) bool {
	switch r {
	case ' ', '\t', '\n', '\v', '\f', '\r', 0x1c, 0x1d, 0x1e, 0x1f, 0x85, 0xa0, 0x1680, 0x2028, 0x2029, 0x202f, 0x205f, 0x3000:
		return true
	}
	return r >= 0x2000 && r <= 0x200a
}

// isPyWord is the \w of a Python str pattern: letters, numbers, underscore.
func isPyWord(r rune) bool { return r == '_' || unicode.IsLetter(r) || unicode.IsNumber(r) }

func pyStrip(s string) string { return strings.TrimFunc(s, isPySpace) }

func pyFields(s string) []string { return strings.FieldsFunc(s, isPySpace) }

func runeLen(s string) int { return utf8.RuneCountInString(s) }

// runeSlice is s[:n] counted in code points.
func runeSlice(s string, n int) string {
	if n <= 0 {
		return ""
	}
	count := 0
	for i := range s {
		if count == n {
			return s[:i]
		}
		count++
	}
	return s
}

func nowSeconds() float64 { return float64(time.Now().UnixNano()) / 1e9 }

func modSeconds(info os.FileInfo) float64 { return float64(info.ModTime().UnixNano()) / 1e9 }

// ---------------------------------------------------------------- JSON values

func asMap(v any) M {
	m, _ := v.(M)
	return m
}

func asList(v any) []any {
	l, _ := v.([]any)
	return l
}

func asString(v any) (string, bool) {
	s, ok := v.(string)
	return s, ok
}

// asNumber reads a JSON number (json.Number from a file, or a value this program stored).
func asNumber(v any) (float64, bool) {
	switch n := v.(type) {
	case json.Number:
		f, err := n.Float64()
		return f, err == nil
	case float64:
		return n, true
	case int:
		return float64(n), true
	case int64:
		return float64(n), true
	}
	return 0, false
}

// isIntValue is isinstance(v, int) and not bool for a value read from JSON: a number written without . or e.
func isIntValue(v any) (int64, bool) {
	switch n := v.(type) {
	case json.Number:
		i, err := strconv.ParseInt(string(n), 10, 64)
		return i, err == nil
	case int:
		return int64(n), true
	case int64:
		return n, true
	}
	return 0, false
}

// intOf is int(v or default) for the values the state file holds.
func intOf(v any, def int) int {
	if f, ok := asNumber(v); ok {
		return int(f)
	}
	if b, ok := v.(bool); ok && b {
		return 1
	}
	return def
}

func numEq(v any, n int) bool {
	f, ok := asNumber(v)
	return ok && f == float64(n)
}

// truthy is Python's bool(v) for a JSON value.
func truthy(v any) bool {
	switch x := v.(type) {
	case nil:
		return false
	case bool:
		return x
	case string:
		return x != ""
	case json.Number:
		f, _ := x.Float64()
		return f != 0
	case float64:
		return x != 0
	case int:
		return x != 0
	case int64:
		return x != 0
	case []any:
		return len(x) > 0
	case M:
		return len(x) > 0
	}
	return true
}

func ensureMap(m M, key string) M {
	if sub, ok := m[key].(M); ok {
		return sub
	}
	sub := M{}
	m[key] = sub
	return sub
}

func deepCopy(v any) any {
	switch x := v.(type) {
	case M:
		out := make(M, len(x))
		for k, e := range x {
			out[k] = deepCopy(e)
		}
		return out
	case []any:
		out := make([]any, len(x))
		for i, e := range x {
			out[i] = deepCopy(e)
		}
		return out
	}
	return v
}

// decodeJSON reads exactly one JSON value (numbers stay json.Number).
func decodeJSON(raw []byte) (any, error) {
	dec := json.NewDecoder(strings.NewReader(string(raw)))
	dec.UseNumber()
	var v any
	if err := dec.Decode(&v); err != nil {
		return nil, err
	}
	var extra any
	if err := dec.Decode(&extra); err == nil {
		return nil, errExtra
	} else if err.Error() != "EOF" {
		return nil, err
	}
	return v, nil
}

type simpleErr string

func (e simpleErr) Error() string { return string(e) }

const errExtra = simpleErr("extra data")

// ---------------------------------------------------------------- JSON output (json.dumps, ensure_ascii=True)

func jsonString(b *strings.Builder, s string) {
	const hexd = "0123456789abcdef"
	b.WriteByte('"')
	for _, r := range s {
		switch {
		case r == '"':
			b.WriteString(`\"`)
		case r == '\\':
			b.WriteString(`\\`)
		case r == '\n':
			b.WriteString(`\n`)
		case r == '\r':
			b.WriteString(`\r`)
		case r == '\t':
			b.WriteString(`\t`)
		case r == '\b':
			b.WriteString(`\b`)
		case r == '\f':
			b.WriteString(`\f`)
		case r >= 0x20 && r <= 0x7e:
			b.WriteRune(r)
		case r >= 0x10000:
			r -= 0x10000
			for _, u := range []rune{0xd800 + (r >> 10), 0xdc00 + (r & 0x3ff)} {
				b.WriteString(`\u`)
				for shift := 12; shift >= 0; shift -= 4 {
					b.WriteByte(hexd[(u>>uint(shift))&0xf])
				}
			}
		default:
			b.WriteString(`\u`)
			for shift := 12; shift >= 0; shift -= 4 {
				b.WriteByte(hexd[(r>>uint(shift))&0xf])
			}
		}
	}
	b.WriteByte('"')
}

func encodeJSON(b *strings.Builder, v any) {
	switch x := v.(type) {
	case nil:
		b.WriteString("null")
	case bool:
		if x {
			b.WriteString("true")
		} else {
			b.WriteString("false")
		}
	case string:
		jsonString(b, x)
	case json.Number:
		b.WriteString(string(x))
	case int:
		b.WriteString(strconv.Itoa(x))
	case int64:
		b.WriteString(strconv.FormatInt(x, 10))
	case float64:
		if x == math.Trunc(x) && math.Abs(x) < 1e15 {
			b.WriteString(strconv.FormatFloat(x, 'f', 1, 64))
		} else {
			b.WriteString(strconv.FormatFloat(x, 'g', -1, 64))
		}
	case []any:
		b.WriteByte('[')
		for i, e := range x {
			if i > 0 {
				b.WriteString(", ")
			}
			encodeJSON(b, e)
		}
		b.WriteByte(']')
	case M:
		keys := make([]string, 0, len(x))
		for k := range x {
			keys = append(keys, k)
		}
		sort.Strings(keys)
		b.WriteByte('{')
		for i, k := range keys {
			if i > 0 {
				b.WriteString(", ")
			}
			jsonString(b, k)
			b.WriteString(": ")
			encodeJSON(b, x[k])
		}
		b.WriteByte('}')
	default:
		b.WriteString("null")
	}
}

// ---------------------------------------------------------------- paths (os.path)

func pyAbspath(p string) string {
	a, err := filepath.Abs(p)
	if err != nil {
		return filepath.Clean(p)
	}
	return filepath.Clean(a)
}

// pyIsAbs is ntpath.isabs of Python 3.12 (a rooted path without a drive counts as absolute there).
func pyIsAbs(p string) bool {
	r := []rune(p)
	if len(r) > 3 {
		r = r[:3]
	}
	s := strings.ReplaceAll(string(r), "/", "\\")
	return strings.HasPrefix(s, "\\") || (len(s) >= 3 && s[1:3] == ":\\")
}

// pySplitExt is os.path.splitext(p)[1].
func pyExt(p string) string {
	sep := strings.LastIndexAny(p, "/\\")
	dot := strings.LastIndex(p, ".")
	if dot > sep {
		for i := sep + 1; i < dot; i++ {
			if p[i] != '.' {
				return p[dot:]
			}
		}
	}
	return ""
}

func extOf(p string) string { return strings.ToLower(pyExt(p)) }

func isDir(path string) bool {
	info, err := os.Stat(path)
	return err == nil && info.IsDir()
}

func isFile(path string) bool {
	info, err := os.Stat(path)
	return err == nil && info.Mode().IsRegular()
}
