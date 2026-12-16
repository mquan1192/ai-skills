package main

// Switch files, the common config (language) and kb.config.json.

import (
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"unicode/utf8"
)

// The names before 3.1.0 are read while the new file is missing (same rule as config.py / auto.py).
const (
	switchFile    = "qkit.auto.json"
	oldSwitchFile = "ai-skills.auto.json"
	commonFile    = ".qkit.json"
	oldCommonFile = ".ai-skills.json"
)

// newOrOld: folder/name, or folder/old when only that file exists.
func newOrOld(folder, name, old string) string {
	path := filepath.Join(folder, name)
	if before := filepath.Join(folder, old); !isFile(path) && isFile(before) {
		return before
	}
	return path
}

var scopes = []string{"user", "project"}

// Item: number = priority (the smallest wins), key, plugin that must be present, needs kb.config.json.
type Item struct {
	n        int
	key      string
	plugin   string
	needsCfg bool
}

var items = []Item{
	{1, "kb-first", "q-kb", true},
	{2, "debug", "q-code", false},
	{3, "writing-prompt", "q-write", false},
	{4, "figure", "q-design", false},
	{5, "review", "q-review", false},
	{6, "writing-file", "q-write", false},
	{7, "code-check", "q-code", false},
	{8, "kb-fresh", "q-kb", true},
	{9, "context", "q-flow", false},
}

func itemNumber(key string) int {
	for _, it := range items {
		if it.key == key {
			return it.n
		}
	}
	return 0
}

// readJSONObject: (object, "") for a JSON object, (nil, reason) for a broken file, (nil, "") for a missing one.
func readJSONObject(path string) (M, string) {
	if path == "" || !isFile(path) {
		return nil, ""
	}
	raw, err := os.ReadFile(path)
	if err != nil || !utf8.Valid(raw) {
		return nil, "cannot read " + filepath.Base(path)
	}
	raw = []byte(strings.TrimPrefix(string(raw), "\ufeff"))
	v, err := decodeJSON(raw)
	if err != nil {
		return nil, "cannot read " + filepath.Base(path)
	}
	m := asMap(v)
	if m == nil {
		return nil, filepath.Base(path) + " is not a JSON object"
	}
	return m, ""
}

type itemState struct {
	on bool
	by string
}

type Effective struct {
	enabled     bool
	sessionLine bool
	chainDesign bool
	items       map[string]itemState
}

// effective applies the off-wins rule: a switch is on unless a scope holds false for it.
func effective(project string) Effective {
	found := map[string]M{}
	for _, scope := range scopes {
		path := newOrOld(claudeHome(), switchFile, oldSwitchFile)
		if scope == "project" {
			path = newOrOld(filepath.Join(project, ".claude"), switchFile, oldSwitchFile)
		}
		data, _ := readJSONObject(path)
		found[scope] = data
	}
	offScopes := func(get func(M) any) []string {
		var out []string
		for _, s := range scopes {
			if b, ok := get(found[s]).(bool); ok && !b {
				out = append(out, s)
			}
		}
		return out
	}
	eff := Effective{items: map[string]itemState{}}
	eff.enabled = len(offScopes(func(d M) any { return d["enabled"] })) == 0
	eff.sessionLine = len(offScopes(func(d M) any { return d["session_line"] })) == 0
	eff.chainDesign = len(offScopes(func(d M) any { return asMap(d["chains"])["design"] })) == 0
	for _, it := range items {
		key := it.key
		offs := offScopes(func(d M) any { return asMap(d["items"])[key] })
		if len(offs) > 0 {
			eff.items[key] = itemState{false, strings.Join(offs, "+")}
		} else {
			eff.items[key] = itemState{true, ""}
		}
	}
	return eff
}

// ---------------------------------------------------------------- language

var langPattern = regexp.MustCompile(`^(auto|[a-z]{2})\n?$`)

func configLanguage(project string) string {
	data, _ := readJSONObject(newOrOld(project, commonFile, oldCommonFile))
	if v, ok := data["language"]; ok {
		if s, ok := v.(string); ok && langPattern.MatchString(s) {
			return s
		}
	}
	return "auto"
}

func detectLanguage(text string) string {
	if text == "" {
		return ""
	}
	text = nfc(text)
	latin := false
	vi, ja := false, false
	for _, r := range text {
		switch {
		case strings.ContainsRune("ăâđêôơưĂÂĐÊÔƠƯ", r) || (r >= 0x1ea0 && r <= 0x1ef9):
			vi = true
		case (r >= 0x3040 && r <= 0x30ff) || (r >= 0x4e00 && r <= 0x9fff) || (r >= 0xff66 && r <= 0xff9f):
			ja = true
		case (r >= 'A' && r <= 'Z') || (r >= 'a' && r <= 'z'):
			latin = true
		}
	}
	switch {
	case vi:
		return "vi"
	case ja:
		return "ja"
	case latin:
		return "en"
	}
	return ""
}

func resolveLanguage(setting, text string) string {
	if setting != "" && setting != "auto" && langPattern.MatchString(setting) {
		return setting
	}
	if d := detectLanguage(text); d != "" {
		return d
	}
	return "vi"
}
