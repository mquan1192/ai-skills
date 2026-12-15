package main

// The matching rules: auto.rules.json and auto.chain.json (copies of lib/aiskills, embedded) and the keyword and
// pattern matchers that behave like the Python ones (whole-word, NFC + casefold, Unicode \w and \s).

import (
	_ "embed"
	"regexp"
	"strconv"
	"strings"
)

//go:embed rules/auto.rules.json
var rulesJSON []byte

//go:embed rules/auto.chain.json
var chainJSON []byte

var rulesCache M

func rules() M {
	if rulesCache == nil {
		v, err := decodeJSON(rulesJSON)
		if err != nil || asMap(v) == nil {
			panic("rules: " + errString(err))
		}
		rulesCache = asMap(v)
	}
	return rulesCache
}

func errString(err error) string {
	if err == nil {
		return "not an object"
	}
	return err.Error()
}

func strList(v any) []string {
	var out []string
	for _, e := range asList(v) {
		if s, ok := e.(string); ok {
			out = append(out, s)
		}
	}
	return out
}

func ruleKeywords(path ...string) []string {
	var v any = rules()["keywords"]
	for _, p := range path {
		v = asMap(v)[p]
	}
	return strList(v)
}

func ruleExtensions(key string) []string { return strList(asMap(rules()["extensions"])[key]) }

// ---------------------------------------------------------------- keywords

// A keyword is matched as a whole word: not preceded and not followed by a word character or "-"; spaces inside
// it match any run of spaces. A keyword with a Japanese character is matched as plain text.
type keyword struct {
	cjk   bool
	lit   []rune
	parts [][]rune
}

var keywordCache = map[string]*keyword{}

func isCJK(r rune) bool {
	return (r >= 0x3040 && r <= 0x30ff) || (r >= 0x3400 && r <= 0x9fff) || (r >= 0xff66 && r <= 0xff9f)
}

func compileKeyword(raw string) *keyword {
	if k, ok := keywordCache[raw]; ok {
		return k
	}
	text := pyStrip(norm(raw))
	var out *keyword
	if text != "" {
		out = &keyword{}
		for _, r := range text {
			if isCJK(r) {
				out.cjk = true
			}
		}
		if out.cjk {
			out.lit = []rune(text)
		} else {
			for _, part := range pyFields(text) {
				out.parts = append(out.parts, []rune(part))
			}
		}
	}
	keywordCache[raw] = out
	return out
}

func hasRunesAt(text []rune, at int, part []rune) bool {
	if at+len(part) > len(text) {
		return false
	}
	for i, r := range part {
		if text[at+i] != r {
			return false
		}
	}
	return true
}

func wordEdge(r rune) bool { return isPyWord(r) || r == '-' }

func (k *keyword) match(text []rune) bool {
	if k.cjk {
		for i := 0; i+len(k.lit) <= len(text); i++ {
			if hasRunesAt(text, i, k.lit) {
				return true
			}
		}
		return false
	}
	for i := 0; i < len(text); i++ {
		if i > 0 && wordEdge(text[i-1]) {
			continue
		}
		p, ok := i, true
		for n, part := range k.parts {
			if n > 0 {
				q := p
				for q < len(text) && isPySpace(text[q]) {
					q++
				}
				if q == p {
					ok = false
					break
				}
				p = q
			}
			if !hasRunesAt(text, p, part) {
				ok = false
				break
			}
			p += len(part)
		}
		if ok && !(p < len(text) && wordEdge(text[p])) {
			return true
		}
	}
	return false
}

func hasWord(text string, words []string) bool {
	runes := []rune(norm(text))
	for _, w := range words {
		if k := compileKeyword(w); k != nil && k.match(runes) {
			return true
		}
	}
	return false
}

// ---------------------------------------------------------------- patterns

// pyRegexp turns a Python pattern of the rule files into a Go one: the look-around "not a word character before /
// after" becomes a group that consumes the neighbour (enough to ask "does it match"), and \s \d use the Unicode sets.
func pyRegexp(pattern string, fold bool) (*regexp.Regexp, error) {
	p := strings.ReplaceAll(pattern, `(?<![\w-])`, `(?:^|[^\p{L}\p{N}_-])`)
	p = strings.ReplaceAll(p, `(?![\w-])`, `(?:[^\p{L}\p{N}_-]|$)`)
	p = strings.ReplaceAll(p, `\s`, `[\s\v\x{1c}-\x{1f}\x{85}\p{Z}]`)
	p = strings.ReplaceAll(p, `\d`, `\p{Nd}`)
	if fold {
		p = "(?i)" + p
	}
	return regexp.Compile(p)
}

var patternCache = map[string]*regexp.Regexp{}

func mustPattern(p string, fold bool) *regexp.Regexp {
	key := strconv.FormatBool(fold) + p
	if re, ok := patternCache[key]; ok {
		return re
	}
	re, err := pyRegexp(p, fold)
	if err != nil {
		panic("pattern " + p + ": " + err.Error())
	}
	patternCache[key] = re
	return re
}

func anyPattern(patterns []string, text string, fold bool) bool {
	for _, p := range patterns {
		if mustPattern(p, fold).MatchString(text) {
			return true
		}
	}
	return false
}

func rulePatterns(key string) []string { return strList(asMap(rules()["patterns"])[key]) }

// ---------------------------------------------------------------- lines

const maxLine = 200

func lineText(name, lang string, fields ...string) string {
	table := asMap(asMap(rules()["lines"])[name])
	text, _ := table[lang].(string)
	if text == "" {
		text, _ = table["vi"].(string)
	}
	for i := 0; i+1 < len(fields); i += 2 {
		text = strings.ReplaceAll(text, "{"+fields[i]+"}", fields[i+1])
	}
	return text
}

func fit(text string) string {
	if runeLen(text) <= maxLine {
		return text
	}
	return runeSlice(text, maxLine-1) + "…"
}
