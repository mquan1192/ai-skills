package main

// K-9 (4.0.0): what the router reads of <project>/.writing-style/style.config.json (port of config.py load_style and
// style_dir_ok). A missing or broken file, or a key with a wrong type, keeps the 3.1.0 behaviour.

import (
	"path/filepath"
	"regexp"
	"strings"
)

var (
	styleSkillName = regexp.MustCompile(`^/?[A-Za-z0-9][A-Za-z0-9:_.-]{0,59}$`)
	styleExt       = regexp.MustCompile(`^\.[a-z0-9]{1,8}$`)
	oldStyleSkills = []string{"writing-style", "q-writing-style", "q-doc-edit"}
)

const maxStyleItems = 200

// Style: prompt / file = the writing-prompt / writing-file reminders may run; skill = "" or "/name" (instead of
// /q-write:edit); keywords = extra words of the "write" group; extensions / dirs = nil when the file does not set them.
type Style struct {
	prompt, file bool
	skill        string
	keywords     []string
	extensions   []string
	hasExt       bool
	dirs         []string
	hasDirs      bool
}

// styleList: the non-empty strings of a JSON list (at most limit), and false when v is not a list.
func styleList(v any, limit int) ([]string, bool) {
	list, ok := v.([]any)
	if !ok {
		return nil, false
	}
	out := []string{}
	for _, e := range list {
		s, ok := e.(string)
		if !ok || runeLen(s) > 100 {
			continue
		}
		if t := pyStrip(s); t != "" {
			out = append(out, t)
		}
	}
	if len(out) > limit {
		out = out[:limit]
	}
	return out, true
}

func isFalse(v any) bool {
	b, ok := v.(bool)
	return ok && !b
}

func loadStyle(project string) Style {
	st := Style{prompt: true, file: true}
	data, _ := readJSONObject(filepath.Join(project, ".writing-style", "style.config.json"))
	if len(data) == 0 {
		return st
	}
	if isFalse(data["enabled"]) {
		st.prompt, st.file = false, false
	}
	if name, ok := data["skill_name"].(string); ok {
		name = pyStrip(name)
		if styleSkillName.MatchString(name) && !inList(oldStyleSkills, strings.TrimLeft(name, "/")) {
			st.skill = "/" + strings.TrimLeft(name, "/")
		}
	}
	prompt := asMap(data["prompt_reminder"])
	if isFalse(prompt["enabled"]) {
		st.prompt = false
	}
	st.keywords, _ = styleList(prompt["keywords"], maxStyleItems)
	files := asMap(data["file_reminder"])
	if isFalse(files["enabled"]) {
		st.file = false
	}
	if exts, ok := styleList(files["extensions"], 50); ok {
		st.hasExt, st.extensions = true, []string{}
		for _, e := range exts {
			if e = strings.ToLower(e); styleExt.MatchString(e) {
				st.extensions = append(st.extensions, e)
			}
		}
	}
	if dirs, ok := styleList(files["output_dirs"], 50); ok {
		st.hasDirs, st.dirs = true, []string{}
		for _, d := range dirs {
			if d = strings.ToLower(strings.Trim(strings.ReplaceAll(d, "\\", "/"), "/")); d != "" {
				st.dirs = append(st.dirs, d)
			}
		}
	}
	return st
}

// fileExtensions: the extensions of the writing-file reminder (the style file wins over the rules).
func (st Style) fileExtensions() []string {
	if st.hasExt {
		return st.extensions
	}
	return ruleExtensions("writing-file")
}

// dirOK: true when the project-relative path rel is under one of the style folders, or the file sets no folder.
func (st Style) dirOK(rel string) bool {
	if !st.hasDirs {
		return true
	}
	low := "/" + strings.ToLower(strings.ReplaceAll(rel, "\\", "/"))
	for _, d := range st.dirs {
		if strings.Contains(low, "/"+d+"/") {
			return true
		}
	}
	return false
}
