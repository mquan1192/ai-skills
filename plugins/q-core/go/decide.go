package main

// The decision: which one line (if any) this event gets, and what to record about it (port of auto.py decide).

import (
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
)

var events = []string{"SessionStart", "UserPromptSubmit", "PostToolUse", "PostToolUseFailure"}

const router = "q-core"

func pyJoin(parts []string) string { return filepath.Join(parts...) }

func listSorted(dir string, limit int) []string {
	entries, err := os.ReadDir(dir)
	if err != nil {
		return nil
	}
	names := make([]string, 0, len(entries))
	for _, e := range entries {
		names = append(names, e.Name())
	}
	sort.Strings(names)
	if len(names) > limit {
		names = names[:limit]
	}
	return names
}

type Candidate struct {
	key, name string
	n         int
	fx        effect
	fields    []string
	swap      string // the project's skill, said instead of /q-write:edit (K-9)
}

func agentSession(data M) bool { return truthy(data["agent_type"]) || truthy(data["agent_id"]) }

func itemReady(key string, eff Effective, present map[string]bool, project string) bool {
	if !eff.items[key].on {
		return false
	}
	for _, it := range items {
		if it.key != key {
			continue
		}
		if it.plugin != "" && !present[it.plugin] {
			return false
		}
		if it.needsCfg && kbConfig(project) == nil {
			return false
		}
	}
	return true
}

func candidates(data M, event string, eff Effective, entry M, present map[string]bool, project string) []Candidate {
	var out []Candidate
	turn := intOf(entry["turn"], 0)
	fired := asMap(entry["fired"])
	var style *Style
	getStyle := func() Style { // the project's writing settings (K-9), read once per event and only when needed
		if style == nil {
			st := loadStyle(project)
			style = &st
		}
		return *style
	}
	ready := func(key string) bool {
		return itemReady(key, eff, present, project) && !numEq(fired[key], turn)
	}
	add := func(key, name string, fx effect, fields ...string) {
		out = append(out, Candidate{key: key, name: name, n: itemNumber(key), fx: fx, fields: fields})
	}
	addSwap := func(key, swap string, fields ...string) {
		out = append(out, Candidate{key: key, name: key, n: itemNumber(key), fields: fields, swap: swap})
	}

	if event == "UserPromptSubmit" {
		text := pyStrip(str(data, "prompt"))
		if text == "" || strings.HasPrefix(text, "/") {
			return out
		}
		if ready("kb-first") && matchKbFirst(text, project) {
			add("kb-first", "kb-first", nil)
		}
		if ready("writing-prompt") {
			if st := getStyle(); st.prompt {
				if skill := matchWritingStyle(text, st); skill != "" {
					add("writing-prompt", "writing-prompt", nil, "skill", skill)
				}
			}
		}
		if ready("figure") {
			if skill := matchFigure(text); skill != "" {
				add("figure", "figure", nil, "skill", skill)
			}
		}
		if ready("review") {
			if skill := matchReviewPrompt(text); skill != "" {
				add("review", "review", nil, "skill", skill)
			}
		}
		// K-7 (4.0.0): writing-file and code-check are said once per write; the next prompt does not repeat them
		if ready("context") {
			if level, tokens := contextLevel(project, data); level != "" {
				once := asMap(entry["once"])
				if !truthy(once["context."+level]) {
					level := level
					fx := func(e M) { ensureMap(e, "once")["context."+level] = 1 }
					add("context", "context-"+level, fx, "k", strconv.Itoa(tokens/1000))
				}
			}
		}
		return out
	}

	tool := str(data, "tool_name")
	isPost := event == "PostToolUse" || event == "PostToolUseFailure"
	if isPost && tool == "Skill" {
		return out
	}
	if isPost && inList(shellTools, tool) {
		command := commandText(data)
		code, hasCode := exitCode(data, event)
		if ready("debug") && isTestCommand(command) && hasCode && code != 0 {
			add("debug", "debug", nil)
		}
		if event == "PostToolUse" && ready("kb-fresh") && isExtractCommand(command) {
			add("kb-fresh", "kb-fresh", nil, "skill", "/q-kb:update")
		}
		if ready("writing-file") && event == "PostToolUse" && getStyle().file {
			st := getStyle()
			var docs []string
			if exts := st.fileExtensions(); len(exts) > 0 { // an empty list would match any word in Python
				for _, d := range commandFiles(project, command, exts, str(data, "cwd")) {
					if st.dirOK(d) {
						docs = append(docs, d)
					}
				}
			}
			if len(docs) > 0 {
				addSwap("writing-file", st.skill, "ext", extOf(docs[0]))
			}
		}
		return out
	}
	if event == "PostToolUse" && inList(editTools, tool) {
		rel := relInside(project, toolPath(data), "")
		if rel == "" {
			return out
		}
		ext := extOf(rel)
		if ready("review") && inList(ruleExtensions("review-file"), ext) && anyPattern(rulePatterns("review-file"), rel, true) {
			add("review", "review", nil, "skill", "/q-review:design")
		}
		if ready("writing-file") && getStyle().file && inList(getStyle().fileExtensions(), ext) && getStyle().dirOK(rel) {
			addSwap("writing-file", getStyle().skill, "ext", ext)
		}
		if ready("code-check") && inList(ruleExtensions("code-check"), ext) {
			add("code-check", "code-check", nil)
		}
	}
	return out
}

// clearingEffects drops a 3.1.0 re-reminder slot ("pending", kept in old state files) when the work it asks for was
// done (skill called / tests passed). 4.0.0 writes no new slot (K-7).
func clearingEffects(data M, event string) effect {
	tool := str(data, "tool_name")
	var drop []string
	if event == "PostToolUse" && tool == "Skill" {
		name := str(asMap(data["tool_input"]), "skill")
		for _, c := range [][3]string{{"writing-file", "q-write:edit", "check"}, {"code-check", "q-code:change", "change"}} {
			if name == c[1] || name == c[2] {
				drop = append(drop, c[0])
			}
		}
	} else if event == "PostToolUse" && inList(shellTools, tool) {
		command := commandText(data)
		code, hasCode := exitCode(data, event)
		if isTestCommand(command) && (!hasCode || code == 0) {
			drop = append(drop, "code-check")
		}
	}
	if len(drop) == 0 {
		return nil
	}
	return func(e M) {
		pending := asMap(e["pending"])
		for _, key := range drop {
			delete(pending, key)
		}
	}
}

func sessionLine(data M, eff Effective, lang string, kbHint bool) string {
	text := ""
	var offs []string
	for _, it := range items {
		if !eff.items[it.key].on {
			offs = append(offs, it.key)
		}
	}
	source := str(data, "source")
	// a status line in every session pulled skill choice off; say it only when an item is off (default: silent)
	if eff.sessionLine && (source == "startup" || source == "clear" || source == "compact") && len(offs) > 0 {
		names := lineText("session-off", lang, "names", strings.Join(offs, ", "))
		text = lineText("session", lang, "on", strconv.Itoa(len(items)-len(offs)), "total", strconv.Itoa(len(items)), "off", names)
	}
	if kbHint {
		if text != "" {
			text += lineText("session-kb", lang)
		} else {
			text = lineText("kb-fresh", lang, "skill", "/q-kb:index")
		}
	}
	return fit(text)
}

func kbFreshAtStart(data M, eff Effective, present map[string]bool, project string) bool {
	source := str(data, "source")
	if source != "startup" && source != "clear" && source != "compact" {
		return false
	}
	if present["q-kb"] { // the kb plugin's own SessionStart hook gives the KB line
		return false
	}
	if !itemReady("kb-fresh", eff, present, project) {
		return false
	}
	state := kbIndexState(project)
	return state == "MISSING" || state == "STALE"
}

// libAuto is the path of the Python auto.py that answers "status" and "on / off": lib/aiskills/auto.py of the plugin.
func libAuto() string {
	return filepath.Join(pluginRoot(), "lib", "aiskills", "auto.py")
}

func selfCommand() string { return `python -I -B "` + libAuto() + `" status --json` }

// decide is the line to print (or "") and what to record, after the checks of the event.
func decide(data M, caller, project string, store *Store, eff Effective) (string, effect) {
	event := str(data, "hook_event_name")
	sid := sessionID(data)
	prompt, hasPrompt := data["prompt"].(string)
	lang := resolveLanguage(configLanguage(project), prompt)
	if lang != "vi" && lang != "en" && lang != "ja" {
		lang = "vi"
	}
	entry := store.session(sid)
	present := presentPlugins(entry, caller, project)
	stamp := nowSeconds()

	if event == "SessionStart" {
		line := ""
		if eff.enabled {
			line = sessionLine(data, eff, lang, kbFreshAtStart(data, eff, present, project))
		}
		mark := ""
		if eff.enabled && eff.chainDesign && str(data, "source") == "compact" {
			mark = chainSuffix(entry, present, project)
		}
		if mark != "" { // " · " only between two parts, and the joined line still fits
			if line != "" {
				line = fit(line + " · " + mark)
			} else {
				line = fit("[qkit] " + mark)
			}
		}
		return line, nil
	}
	if event == "UserPromptSubmit" {
		mode := chatCommand(prompt)
		bump := func(e M) {
			e["turn"] = intOf(e["turn"], 0) + 1
			e["fired"] = M{}
		}
		if mode != "" {
			if !store.update(sid, bump) {
				return "", nil
			}
			base := selfCommand()
			cmd := base
			if mode != "status" {
				cmd = strings.Replace(base, "status --json", "on|off <khóa|all> --scope user --json", -1)
			}
			return lineText("chat-command", lang, "cmd", cmd), nil
		}
		if !eff.enabled {
			return "", nil
		}
		if !store.update(sid, bump) {
			return "", nil
		}
		entry = store.session(sid)
	} else if !eff.enabled {
		return "", nil
	}
	_ = hasPrompt
	found := candidates(data, event, eff, entry, present, project)
	clear := clearingEffects(data, event)
	var best *Candidate
	for i := range found {
		if best == nil || found[i].n < best.n {
			best = &found[i]
		}
	}
	turn := intOf(entry["turn"], 0)
	bestN := 0
	if best != nil {
		bestN = best.n
	}
	chainLine, hasChain, chainFx := chainTurn(data, event, entry, present, project, eff, lang, bestN, turn)
	if best == nil && chainFx == nil {
		return "", clear
	}
	apply := func(e M) {
		if best != nil {
			ensureMap(e, "fired")[best.key] = turn
			ensureMap(e, "last")[best.key] = stamp
			if best.fx != nil {
				best.fx(e)
			}
		}
		if clear != nil {
			clear(e)
		}
		if chainFx != nil {
			chainFx(e)
		}
	}
	line := ""
	switch {
	case hasChain:
		line = chainLine
	case best != nil:
		line = lineText(best.name, lang, best.fields...)
		if best.swap != "" {
			line = strings.Replace(line, "/q-write:edit", best.swap, -1)
		}
		line = fit(line)
	}
	return line, apply
}
