package main

// The 10-step design chain (port of auto_chain.py). State lives in the session entry under "chain".

import (
	"regexp"
	"strconv"
	"strings"
)

type chainStep struct {
	n           int
	plugin      string
	kbConfig    bool
	skills      []string
	reads       string
	beforeWrite bool
	afterWrite  bool
	when        []string
	argsNot     *regexp.Regexp
	filesExt    string
	filesDD     bool
	text        M
}

type chainConfig struct {
	idleTurns  int
	marker     string
	tail       M
	keywords   M
	extensions M
	patterns   M
	ddFolders  []string
	ddExt      []string
	steps      []chainStep
}

var chainCache *chainConfig

func chain() *chainConfig {
	if chainCache != nil {
		return chainCache
	}
	v, err := decodeJSON(chainJSON)
	root := asMap(v)
	if err != nil || root == nil {
		panic("chain rules: " + errString(err))
	}
	c := &chainConfig{marker: str(root, "marker"), tail: asMap(root["tail"]), keywords: asMap(root["keywords"]),
		extensions: asMap(root["extensions"]), patterns: asMap(root["patterns"]),
		ddFolders: strList(root["dd_map_folders"]), ddExt: strList(root["dd_map_ext"])}
	c.idleTurns = intOf(root["idle_turns"], 10)
	for _, raw := range asList(root["steps"]) {
		m := asMap(raw)
		s := chainStep{n: intOf(m["n"], 0), plugin: str(m, "plugin"), skills: strList(m["skills"]), reads: str(m, "reads"),
			when: strList(m["when"]), filesExt: str(m, "files_ext"), text: asMap(m["text"])}
		s.kbConfig, _ = m["kb_config"].(bool)
		s.beforeWrite, _ = m["before_write"].(bool)
		s.afterWrite, _ = m["after_write"].(bool)
		s.filesDD, _ = m["files_dd"].(bool)
		if pat := str(m, "args_not"); pat != "" {
			s.argsNot = mustPattern(pat, true)
		}
		c.steps = append(c.steps, s)
	}
	chainCache = c
	return c
}

func skillMatch(name string, wanted []string) bool {
	name = strings.TrimLeft(strings.ToLower(pyStrip(name)), "/")
	for _, w := range wanted {
		if name == w || strings.HasSuffix(name, ":"+w) {
			return true
		}
	}
	return false
}

func promptFlags(text string) M {
	out := M{}
	for _, flag := range []string{"ui", "doc", "csv", "print"} {
		if hasWord(text, strList(chain().keywords[flag])) {
			out[flag] = 1
		}
	}
	if hasWord(text, ruleKeywords("review", "outbound")) {
		out["outbound"] = 1
	}
	return out
}

func fileFlags(rel string) M {
	ext := extOf(rel)
	out := M{}
	uiExt := strList(chain().extensions["ui"])
	if inList(uiExt, ext) {
		out["ui"] = 1
	}
	if inList(strList(chain().extensions["csv"]), ext) {
		out["csv"] = 1
	}
	if inList(ruleExtensions("code-check"), ext) && !inList(uiExt, ext) {
		out["code"] = 1
	}
	if inList(ruleExtensions("writing-file"), ext) {
		if anyPattern(rulePatterns("review-file"), rel, true) {
			out["doc"] = 1
		}
		out["written"] = 1
	}
	return out
}

func ddMapExists(project string) bool {
	pats := strList(chain().patterns["dd-map"])
	for _, folder := range chain().ddFolders {
		parts := []string{project}
		if folder != "" {
			parts = append(parts, strings.Split(folder, "/")...)
		}
		names := listSorted(pyJoin(parts), 300)
		for _, name := range names {
			if inList(chain().ddExt, extOf(name)) && anyPattern(pats, name, true) {
				return true
			}
		}
	}
	return false
}

func flagOf(flags M, name string) bool { return truthy(flags[name]) }

func condition(name string, flags M, project string) bool {
	switch name {
	case "doc_side": // the UI-only branch skips the document steps
		return !(flagOf(flags, "ui") && !flagOf(flags, "doc"))
	case "dd_map":
		return ddMapExists(project)
	}
	return flagOf(flags, name)
}

func doneHas(ch M, n int) bool {
	for _, d := range asList(ch["done"]) {
		if numEq(d, n) {
			return true
		}
	}
	return false
}

func stepActive(step chainStep, ch M, present map[string]bool, project string) bool {
	flags := asMap(ch["flags"])
	if step.plugin != "" && !present[step.plugin] {
		return false
	}
	if step.kbConfig && kbConfig(project) == nil {
		return false
	}
	if step.beforeWrite && flagOf(flags, "written") {
		return false
	}
	if step.afterWrite && !flagOf(flags, "written") {
		return false
	}
	for _, c := range step.when {
		if !condition(c, flags, project) {
			return false
		}
	}
	return true
}

func nextStep(ch M, present map[string]bool, project string) *chainStep {
	for i := range chain().steps {
		s := &chain().steps[i]
		if !doneHas(ch, s.n) && stepActive(*s, ch, present, project) {
			return s
		}
	}
	return nil
}

// claimSkill is the number of the first step this skill call completes, or 0.
func claimSkill(ch M, name, args string) int {
	flags := asMap(ch["flags"])
	for _, s := range chain().steps {
		if doneHas(ch, s.n) || len(s.skills) == 0 || !skillMatch(name, s.skills) {
			continue
		}
		if s.afterWrite && !flagOf(flags, "written") {
			continue
		}
		if s.beforeWrite && flagOf(flags, "written") {
			continue
		}
		if s.argsNot != nil && s.argsNot.MatchString(args) {
			continue
		}
		return s.n
	}
	return 0
}

func claimFile(ch M, rel string, read bool) int {
	flags := asMap(ch["flags"])
	for _, s := range chain().steps {
		if doneHas(ch, s.n) {
			continue
		}
		if read {
			pats := strList(chain().patterns[s.reads])
			if len(pats) > 0 && !flagOf(flags, "written") && anyPattern(pats, rel, true) {
				return s.n
			}
		} else if s.filesExt != "" && inList(strList(chain().extensions[s.filesExt]), extOf(rel)) {
			return s.n
		} else if s.filesDD && flagOf(flags, "code") && anyPattern(rulePatterns("review-file"), rel, true) {
			return s.n
		}
	}
	return 0
}

// applyChain records flags, the claimed step and the idle count; idle: -1 leaves it, 0 resets it, 1 adds one.
func applyChain(ch M, flagsNew M, claim int, idle int) M {
	if _, ok := ch["done"].([]any); !ok {
		ch["done"] = []any{}
	}
	flags := ensureMap(ch, "flags")
	for k, v := range flagsNew {
		flags[k] = v
	}
	if claim != 0 && !doneHas(ch, claim) {
		ch["done"] = append(asList(ch["done"]), claim)
	}
	switch idle {
	case 0:
		ch["idle"] = 0
	case 1:
		ch["idle"] = intOf(ch["idle"], 0) + 1
	}
	return ch
}

// chainSuffix is "thiết kế k/10" for the first line of a session after a compact, or "".
func chainSuffix(entry M, present map[string]bool, project string) string {
	ch := asMap(entry["chain"])
	if ch == nil {
		return ""
	}
	if step := nextStep(ch, present, project); step != nil {
		return "thiết kế " + strconv.Itoa(step.n) + "/10"
	}
	return ""
}

// chainTurn returns (line, hasLine, effect): hasLine false = leave the item line as it is, "" = say nothing in its
// place, text = replace it. effect records flags, done steps and the idle count (nil when nothing changes).
func chainTurn(data M, event string, entry M, present map[string]bool, project string, eff Effective, lang string, bestN, turnNo int) (string, bool, effect) {
	if !eff.chainDesign {
		return "", false, nil
	}
	var sim M
	old := asMap(entry["chain"])
	if old != nil {
		sim = deepCopy(old).(M)
	}
	flagsNew, claim, idle, design := M{}, 0, -1, false
	if event == "UserPromptSubmit" {
		text := pyStrip(str(data, "prompt"))
		if text == "" {
			return "", false, nil
		}
		if strings.HasPrefix(text, "/") {
			if sim == nil {
				return "", false, nil
			}
			parts := pySplit2(text)
			claim = claimSkill(sim, parts[0], parts[1])
		} else if hasWord(text, ruleKeywords("design-chain")) {
			design, flagsNew, idle = true, promptFlags(text), 0
		} else if sim == nil {
			return "", false, nil
		} else {
			idle = 1
		}
	} else if event == "PostToolUse" && sim != nil {
		tool := str(data, "tool_name")
		ti := asMap(data["tool_input"])
		switch {
		case tool == "Skill":
			args, _ := ti["args"].(string)
			claim = claimSkill(sim, str(ti, "skill"), args)
			if claim != 0 {
				idle = 0
			}
		case inList(shellTools, tool):
			docs := commandFiles(project, commandText(data), ruleExtensions("writing-file"), str(data, "cwd"))
			if len(docs) > 0 {
				flagsNew, idle = fileFlags(docs[0]), 0
			}
		default:
			read := tool == "Read"
			rel := ""
			if read || inList(editTools, tool) {
				rel = relInside(project, toolPath(data), "")
			}
			if rel != "" {
				flagsNew = fileFlags(rel)
				if read { // a read only tells that CSV data exists
					kept := M{}
					if v, ok := flagsNew["csv"]; ok {
						kept["csv"] = v
					}
					flagsNew = kept
				}
				applyChain(sim, flagsNew, 0, -1)
				claim = claimFile(sim, rel, read)
				if len(flagsNew) > 0 || claim != 0 {
					idle = 0
				}
			}
		}
	} else {
		return "", false, nil
	}
	if sim == nil {
		sim = M{}
	}
	sim = applyChain(sim, flagsNew, claim, idle)
	closing := intOf(sim["idle"], 0) >= chain().idleTurns
	var step *chainStep
	if !closing {
		step = nextStep(sim, present, project)
	}
	fired := asMap(entry["fired"])
	line, hasLine := "", false
	if step != nil && bestN != 1 && bestN != 2 {
		wanted := (bestN >= 3 && bestN <= 6) || (design && bestN == 0)
		if wanted {
			hasLine = true
			if numEq(fired["chain"], turnNo) {
				line = ""
			} else {
				text, _ := step.text[lang].(string)
				if text == "" {
					text, _ = step.text["vi"].(string)
				}
				tail, _ := chain().tail[lang].(string)
				if tail == "" {
					tail, _ = chain().tail["vi"].(string)
				}
				line = fit(strings.ReplaceAll(chain().marker, "{k}", strconv.Itoa(step.n)) + " " + text + " " + tail)
			}
		}
	}
	fx := func(e M) {
		if closing {
			delete(e, "chain")
			return
		}
		applyChain(ensureMap(e, "chain"), flagsNew, claim, idle)
		if line != "" {
			ensureMap(e, "fired")["chain"] = turnNo
			ensureMap(e, "last")["chain"] = nowSeconds()
		}
	}
	return line, hasLine, fx
}

// pySplit2 is text.split(None, 1) padded to two parts.
func pySplit2(text string) [2]string {
	text = strings.TrimLeftFunc(text, isPySpace)
	i := strings.IndexFunc(text, isPySpace)
	if i < 0 {
		return [2]string{text, ""}
	}
	return [2]string{text[:i], strings.TrimLeftFunc(text[i:], isPySpace)}
}

type effect func(M)
