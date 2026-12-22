package main

// The matchers of the reminder items: what a prompt, a written file or a finished command is about.

import (
	"math"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strconv"
	"strings"
)

const (
	maxMatchText = 4000
	maxCommand   = 20000
	freshSeconds = 300
	tailBytes    = 262144
)

var editTools = []string{"Write", "Edit", "MultiEdit", "NotebookEdit"}
var shellTools = []string{"Bash", "PowerShell"}

func inList(list []string, s string) bool {
	for _, e := range list {
		if e == s {
			return true
		}
	}
	return false
}

func str(m M, key string) string {
	s, _ := m[key].(string)
	return s
}

// ---------------------------------------------------------------- kb.config.json

func kbConfig(project string) M {
	cfg, _ := readJSONObject(filepath.Join(project, "kb.config.json"))
	return cfg
}

func pyStr(v any) string {
	switch x := v.(type) {
	case string:
		return x
	case nil:
		return "None"
	}
	if f, ok := asNumber(v); ok {
		if i, isInt := isIntValue(v); isInt {
			return strconv.FormatInt(i, 10)
		}
		return strconv.FormatFloat(f, 'g', -1, 64)
	}
	return ""
}

func joinPath(base, p string) string {
	if pyIsAbs(p) {
		return p
	}
	return filepath.Join(base, p)
}

// kbWords are the lower-case words that mark a project question: kb.config.json and the KB folder names.
func kbWords(project string, cfg M) []string {
	words := map[string]bool{}
	kbRoot := strings.Trim(pyStr(orDefault(cfg["kb_root"], "kb")), "/")
	for scope := range asMap(cfg["project_scopes"]) {
		for _, w := range splitSlash(strings.ToLower(scope)) {
			if runeLen(w) >= 3 {
				words[w] = true
			}
		}
	}
	base := joinPath(project, kbRoot)
	if entries, err := os.ReadDir(base); err == nil {
		names := make([]string, 0, len(entries))
		for _, e := range entries {
			names = append(names, e.Name())
		}
		sort.Strings(names)
		if len(names) > 50 {
			names = names[:50]
		}
		for _, name := range names {
			if isDir(filepath.Join(base, name)) && !strings.HasPrefix(name, ".") && runeLen(name) >= 3 {
				low := strings.ToLower(name)
				if low != "shared" && low != "rules" && low != "common" {
					words[low] = true
				}
			}
		}
	}
	for _, w := range asList(asMap(cfg["hooks"])["route_keywords"]) {
		if s, ok := w.(string); ok && pyStrip(s) != "" {
			words[norm(s)] = true
		}
	}
	out := make([]string, 0, len(words))
	for w := range words {
		out = append(out, w)
	}
	sort.Strings(out)
	return out
}

func splitSlash(s string) []string {
	return strings.FieldsFunc(s, func(r rune) bool { return r == '/' || r == '\\' })
}

func orDefault(v any, def any) any {
	if truthy(v) {
		return v
	}
	return def
}

// pyIntOr is int(v or def); a value int() cannot read ends the run in silence (like the Python exception).
func pyIntOr(v any, def int) int {
	if !truthy(v) {
		return def
	}
	switch x := v.(type) {
	case bool:
		return 1
	case string:
		n, err := strconv.Atoi(pyStrip(x))
		if err != nil {
			panic("int(): bad value")
		}
		return n
	}
	if f, ok := asNumber(v); ok {
		return int(f)
	}
	panic("int(): bad value")
}

func matchKbFirst(prompt, project string) bool {
	cfg := kbConfig(project)
	if cfg == nil {
		return false
	}
	hooks := asMap(cfg["hooks"])
	if hooks["mode"] == "off" {
		return false
	}
	if b, ok := hooks["route"].(bool); ok && !b {
		return false
	}
	text := runeSlice(prompt, maxMatchText)
	stripped := pyStrip(text)
	if runeLen(stripped) < pyIntOr(hooks["route_min_chars"], 8) || strings.HasPrefix(stripped, "/") {
		return false
	}
	if hasWord(text, append(ruleKeywords("kb-first"), kbWords(project, cfg)...)) {
		return true
	}
	var patterns []string
	for _, source := range []any{cfg["issue_id_patterns"], hooks["route_id_patterns"]} {
		patterns = append(patterns, strList(source)...)
	}
	if len(patterns) > 50 {
		patterns = patterns[:50]
	}
	for _, raw := range patterns {
		re, err := pyRegexp(runeSlice(raw, 200), false)
		if err != nil {
			continue
		}
		if re.MatchString(text) {
			return true
		}
	}
	return false
}

var writingGroups = [][2]string{ // the first group that matches wins (a mail to translate is a translation)
	{"digest", "/q-write:digest"},
	{"translate", "/q-write:translate"},
	{"glossary", "/q-write:glossary"},
	{"mail", "/q-write:mail"},
	{"write", "/q-write:edit"},
}

// matchWritingStyle: the skill of the first group that matches, or "". The project's keywords (style file, K-9) join the
// "write" group, and the project's skill replaces /q-write:edit.
func matchWritingStyle(prompt string, st Style) string {
	for _, g := range writingGroups {
		words := ruleKeywords("writing-prompt", g[0])
		if g[0] == "write" {
			words = append(words, st.keywords...)
		}
		if hasWord(prompt, words) {
			if g[0] == "write" && st.skill != "" {
				return st.skill
			}
			return g[1]
		}
	}
	return ""
}

func matchFigure(prompt string) string {
	var found []string
	if hasWord(prompt, ruleKeywords("figure", "chart")) {
		found = append(found, "/q-design:chart")
	}
	if hasWord(prompt, ruleKeywords("figure", "diagram")) {
		found = append(found, "/q-design:diagram")
	}
	return strings.Join(found, " / ")
}

func matchReviewPrompt(prompt string) string {
	if !hasWord(prompt, ruleKeywords("review", "outbound")) {
		return ""
	}
	if hasWord(prompt, ruleKeywords("review", "code")) {
		return "/q-review:code"
	}
	return "/q-review:design"
}

// chatCommand is "status", "switch" or "" when the prompt asks to see or change the auto switches.
func chatCommand(prompt string) string {
	if !hasWord(prompt, ruleKeywords("chat-command", "subject")) {
		return ""
	}
	if hasWord(prompt, ruleKeywords("chat-command", "switch")) {
		return "switch"
	}
	if hasWord(prompt, ruleKeywords("chat-command", "view")) {
		return "status"
	}
	return ""
}

// ---------------------------------------------------------------- tool input

func toolPath(data M) string {
	ti := asMap(data["tool_input"])
	for _, key := range []string{"file_path", "notebook_path", "path"} {
		if s, ok := ti[key].(string); ok {
			return s
		}
	}
	return ""
}

func commandText(data M) string { return str(asMap(data["tool_input"]), "command") }

// relInside is the project-relative path with "/", or "" when it is outside the project, hidden or a vendor folder.
func relInside(project, path, base string) string {
	if path == "" {
		return ""
	}
	root := pyAbspath(project)
	var full string
	switch {
	case pyIsAbs(path):
		full = pyAbspath(path)
	case base != "":
		full = pyAbspath(filepath.Join(base, path))
	default:
		full = pyAbspath(filepath.Join(root, path))
	}
	rel, err := filepath.Rel(root, full)
	if err != nil || rel == ".." || strings.HasPrefix(rel, ".."+string(filepath.Separator)) {
		return ""
	}
	rel = strings.ReplaceAll(rel, "\\", "/")
	segs := strings.Split(rel, "/")
	for _, seg := range segs[:len(segs)-1] {
		if strings.HasPrefix(seg, ".") || seg == "node_modules" || seg == "__pycache__" {
			return ""
		}
	}
	return rel
}

func inPathChar(r rune) bool {
	if isPySpace(r) {
		return false
	}
	return !strings.ContainsRune("\"'`<>|;&(){}=,", r)
}

// commandFiles lists the files with one of exts named in a shell command and changed in the last 300 seconds.
// It follows the Python pattern  [^\s"'`<>|;&(){}=,]+?(?:ext|ext)(?![\w.])  (case-insensitive, non-overlapping).
func commandFiles(project, command string, exts []string, base string) []string {
	if command == "" || runeLen(command) > maxCommand {
		return nil
	}
	text := []rune(command)
	lowExts := make([][]rune, len(exts))
	for i, e := range exts {
		lowExts[i] = []rune(strings.ToLower(e))
	}
	extAt := func(m int) int { // length of the extension that ends the lazy part at m (and passes the look-ahead), or 0
		for _, ext := range lowExts {
			if m+len(ext) > len(text) {
				continue
			}
			same := true
			for i, r := range ext {
				c := text[m+i]
				if c >= 'A' && c <= 'Z' {
					c += 'a' - 'A'
				}
				if c != r {
					same = false
					break
				}
			}
			if !same {
				continue
			}
			end := m + len(ext)
			if end < len(text) && (isPyWord(text[end]) || text[end] == '.') {
				continue
			}
			return len(ext)
		}
		return 0
	}
	var out []string
	now := nowSeconds()
	for s := 0; s < len(text); {
		matched := 0
		if inPathChar(text[s]) {
			for m := s + 1; m <= len(text); m++ {
				if n := extAt(m); n > 0 {
					matched = m + n
					break
				}
				if m >= len(text) || !inPathChar(text[m]) {
					break
				}
			}
		}
		if matched == 0 {
			s++
			continue
		}
		path := string(text[s:matched])
		s = matched
		rel := relInside(project, path, base)
		if rel == "" || inList(out, rel) {
			continue
		}
		info, err := os.Stat(filepath.Join(pyAbspath(project), rel))
		if err != nil {
			continue
		}
		if info.Mode().IsRegular() && now-modSeconds(info) <= freshSeconds {
			out = append(out, rel)
		}
	}
	return out
}

var exitCodeRe = regexp.MustCompile(`(?i)exit code[\s\x{1c}-\x{1f}\x{85}\p{Z}]+([0-9]+)`)

// exitCode is the exit code of a finished shell command; ok is false when the input does not say.
func exitCode(data M, event string) (int64, bool) {
	if event == "PostToolUseFailure" {
		errText := ""
		if truthy(data["error"]) {
			errText = pyStr(data["error"])
		}
		if m := exitCodeRe.FindStringSubmatch(errText); m != nil {
			n, err := strconv.ParseInt(m[1], 10, 64)
			if err != nil {
				return 1, true
			}
			return n, true
		}
		return 1, true
	}
	resp := asMap(data["tool_response"])
	for _, key := range []string{"exit_code", "exitCode", "returncode", "code"} {
		if n, ok := isIntValue(resp[key]); ok {
			return n, true
		}
	}
	return 0, false
}

func isTestCommand(c string) bool    { return anyPattern(rulePatterns("test-command"), c, true) }
func isExtractCommand(c string) bool { return anyPattern(rulePatterns("extract-command"), c, true) }

// kbIndexState is "MISSING" when there is no index. When an index exists the Python router opens its SQLite file and
// compares the time it was built with the KB file times; Go has no SQLite in its standard library, so it answers
// "unsure" ("") and the kb-fresh line at session start stays silent (a known difference from the Python router).
func kbIndexState(project string) string {
	if !isFile(filepath.Join(project, ".qkb", "cache", "index.sqlite3")) {
		return "MISSING"
	}
	return ""
}

// ---------------------------------------------------------------- context size

func numOr(v any, def float64) float64 {
	if _, isBool := v.(bool); isBool {
		return def
	}
	if f, ok := asNumber(v); ok {
		return f
	}
	return def
}

// contextLevel is ("warn" | "strong", tokens) from the tail of the transcript, or "" when it says nothing.
func contextLevel(project string, data M) (string, int) {
	path := str(data, "transcript_path")
	if path == "" || !strings.HasSuffix(strings.ToLower(path), ".jsonl") || !isFile(path) {
		return "", 0
	}
	raw, _ := readJSONObject(filepath.Join(project, ".workflow", "workflow.config.json"))
	ctx := asMap(raw["context"])
	if b, ok := ctx["enabled"].(bool); ok && !b {
		return "", 0
	}
	window := numOr(ctx["window_tokens"], 0)
	var limits []float64
	for _, lv := range []struct {
		name string
		def  float64
	}{{"warn", 200000}, {"strong", 500000}} {
		value := numOr(ctx[lv.name+"_tokens"], lv.def)
		percent := numOr(ctx[lv.name+"_percent"], 0)
		if window != 0 && percent > 0 && percent <= 100 {
			value = math.Floor(window * percent / 100)
		}
		limits = append(limits, value)
	}
	warn, strong := limits[0], math.Max(limits[0], limits[1])
	f, err := os.Open(path)
	if err != nil {
		return "", 0
	}
	defer f.Close()
	info, err := f.Stat()
	if err != nil {
		return "", 0
	}
	size := info.Size()
	start := size - tailBytes
	if start < 0 {
		start = 0
	}
	buf := make([]byte, size-start)
	if _, err := f.ReadAt(buf, start); err != nil && int64(len(buf)) > 0 && err.Error() != "EOF" {
		return "", 0
	}
	lines := strings.Split(string(buf), "\n")
	if start > 0 {
		lines = lines[1:]
	}
	total := -1
	for i := len(lines) - 1; i >= 0; i-- {
		line := lines[i]
		boundary := strings.Contains(line, "compact_boundary")
		if !boundary && (!strings.Contains(line, `"usage"`) || !strings.Contains(line, `"assistant"`)) {
			continue
		}
		v, err := decodeJSON([]byte(strings.ToValidUTF8(line, "\ufffd")))
		entry := asMap(v)
		if err != nil || entry == nil {
			continue
		}
		if boundary && entry["type"] == "system" && entry["subtype"] == "compact_boundary" {
			return "", 0
		}
		if entry["type"] != "assistant" {
			continue
		}
		if b, ok := entry["isSidechain"].(bool); ok && b {
			continue
		}
		usage := asMap(asMap(entry["message"])["usage"])
		if usage == nil {
			continue
		}
		sub := 0.0
		for _, k := range []string{"input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"} {
			sub += numOr(usage[k], 0)
		}
		if sub > 0 {
			total = int(sub)
			break
		}
	}
	if total < 0 || float64(total) < warn {
		return "", 0
	}
	if float64(total) >= strong {
		return "strong", total
	}
	return "warn", total
}
