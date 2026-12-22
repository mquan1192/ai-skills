// q.exe - the q-core hook router in Go: the same decision as lib/aiskills/auto.py (hook mode), without starting Python.
//
//	q.exe hook --plugin q-core [--root <project>] [--register]   stdin: hook JSON; stdout: the one reminder line (JSON) or nothing
//	q.exe --selftest [--json]                                     one router run in a temporary folder; exit 0 = usable
//	q.exe --version
//
// A hook never blocks and never fails the session: every error, a bad input or a run longer than 2 seconds
// (AI_SKILLS_AUTO_TIMEOUT overrides, for tests) ends in silence and exit 0. status / on / off stay in auto.py.
// Standard library only. Rules: rules/*.json (copies of lib/aiskills, embedded); Unicode tables: normdata.txt.
package main

import (
	"fmt"
	"io"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"
)

const version = "3.0.0-go1"

func main() {
	args := os.Args[1:]
	if len(args) == 0 {
		fmt.Fprintln(os.Stderr, "usage: q.exe hook --plugin q-core | --selftest [--json] | --version")
		os.Exit(2)
	}
	switch args[0] {
	case "hook":
		runHook(args[1:])
		os.Exit(0)
	case "--selftest", "selftest":
		os.Exit(runSelftest(len(args) > 1 && args[1] == "--json"))
	case "--version", "version":
		fmt.Println("q-core router (go) " + version)
	case "--norm": // test helper: the Python norm() of stdin
		raw, _ := io.ReadAll(os.Stdin)
		fmt.Print(norm(string(raw)))
	default:
		fmt.Fprintln(os.Stderr, "unknown command "+args[0]+"; use: hook | --selftest | --version")
		os.Exit(2)
	}
}

type hookArgs struct {
	plugin, root string
	register     bool
}

func parseHookArgs(args []string) hookArgs {
	var h hookArgs
	for i := 0; i < len(args); i++ {
		a := args[i]
		value := func(name string) (string, bool) {
			if a == name && i+1 < len(args) {
				i++
				return args[i], true
			}
			if strings.HasPrefix(a, name+"=") {
				return a[len(name)+1:], true
			}
			return "", false
		}
		if v, ok := value("--plugin"); ok {
			h.plugin = v
		} else if v, ok := value("--root"); ok {
			h.root = v
		} else if a == "--register" {
			h.register = true
		}
	}
	return h
}

func hookTimeout() time.Duration {
	if v := os.Getenv("AI_SKILLS_AUTO_TIMEOUT"); v != "" {
		if f, err := strconv.ParseFloat(strings.TrimSpace(v), 64); err == nil && f >= 0 {
			return time.Duration(f * float64(time.Second))
		}
	}
	return 2 * time.Second
}

func decodeInput(raw []byte) string {
	var b strings.Builder
	for len(raw) > 0 {
		r, size := utf8.DecodeRune(raw)
		b.WriteRune(r) // an invalid byte becomes U+FFFD, like decode("utf-8", "replace")
		raw = raw[size:]
	}
	return strings.Trim(b.String(), "\ufeff \r\n\t")
}

func runHook(args []string) {
	defer func() { _ = recover() }() // a hook never breaks the turn
	h := parseHookArgs(args)
	timeout := hookTimeout()
	go func() { // a hook that hangs says nothing
		time.Sleep(timeout)
		os.Exit(0)
	}()
	rawBytes, _ := io.ReadAll(os.Stdin)
	raw := decodeInput(rawBytes)
	data := M{}
	if raw != "" {
		v, err := decodeJSON([]byte(raw))
		if err != nil {
			return
		}
		data = asMap(v)
		if data == nil {
			return
		}
	}
	event, line := handle(data, h.plugin, h.root, h.register, "")
	if line != "" {
		emit(event, line)
	}
}

func emit(event, line string) {
	var b strings.Builder
	b.WriteString(`{"hookSpecificOutput": {"hookEventName": `)
	jsonString(&b, event)
	b.WriteString(`, "additionalContext": `)
	jsonString(&b, line)
	b.WriteString("}}")
	os.Stdout.WriteString(b.String())
}

func sessionID(data M) string {
	v := data["session_id"]
	if !truthy(v) {
		return ""
	}
	if s, ok := v.(string); ok {
		return s
	}
	if i, ok := isIntValue(v); ok {
		return strconv.FormatInt(i, 10)
	}
	return "" // other kinds of id: stay silent
}

func pluginRoot() string {
	if v := os.Getenv("CLAUDE_PLUGIN_ROOT"); v != "" {
		return v
	}
	exe, err := os.Executable()
	if err != nil {
		return ""
	}
	return filepath.Dir(filepath.Dir(filepath.Dir(exe))) // <root>/go/bin/q.exe
}

// handle is (event, line to print or ""); the line is already recorded in the state file.
func handle(data M, caller, rootArg string, registerOnly bool, folder string) (string, string) {
	event, _ := data["hook_event_name"].(string)
	sid := sessionID(data)
	if !inList(events, event) || sid == "" || agentSession(data) {
		return event, ""
	}
	if registerOnly && (event != "SessionStart" || caller == "") {
		return event, "" // --register does nothing on the other events
	}
	project := rootArg
	if project == "" {
		project = os.Getenv("CLAUDE_PROJECT_DIR")
	}
	if project == "" {
		if cwd, ok := data["cwd"].(string); ok && cwd != "" {
			project = cwd
		}
	}
	if project == "" {
		project, _ = os.Getwd()
	}
	project = pyAbspath(project)
	store := newStore(project, folder)
	if event == "SessionStart" && caller != "" {
		root := pluginRoot()
		source := str(data, "source")
		var derived []any // the router: all plugins that are on (R1)
		if !registerOnly {
			for _, name := range enabledPlugins(project) {
				derived = append(derived, name)
			}
		}
		store.update(sid, func(e M) {
			ensureMap(e, "plugins")[caller] = root
			if !registerOnly {
				if derived == nil {
					derived = []any{}
				}
				e["from_settings"] = derived
			}
			if source == "clear" || source == "compact" {
				for _, name := range []string{"fired", "pending", "once"} {
					e[name] = M{}
				}
				e["turn"] = 0
			}
			if source == "clear" {
				delete(e, "chain") // the design chain closes at /clear, not at compact
			}
		})
		if registerOnly {
			return event, ""
		}
	}
	eff := effective(project)
	if !claim(store.folder, sid, eventKey(data)) {
		return event, ""
	}
	line, apply := decide(data, caller, project, store, eff)
	if apply != nil && !store.update(sid, apply) {
		return event, "" // could not record it: stay silent
	}
	return event, line
}

// selftest: the router path in a temporary state folder and project (register, one line, a repeat stays silent, the
// turn counter). It reads and writes nothing outside that folder: the Claude home is a temporary one too.
func selftest() (ok bool, ms float64, detail string) {
	start := time.Now()
	defer func() {
		if r := recover(); r != nil {
			ok, detail = false, fmt.Sprint("error: ", r)
		}
		ms = float64(time.Since(start).Microseconds()) / 1000
	}()
	tmp, err := os.MkdirTemp("", "aiskills-selftest-")
	if err != nil {
		return false, 0, "cannot make a temporary folder: " + err.Error()
	}
	defer os.RemoveAll(tmp)
	os.Setenv("CLAUDE_CONFIG_DIR", filepath.Join(tmp, "home"))
	os.Unsetenv("CLAUDE_PROJECT_DIR")
	os.Unsetenv("AI_SKILLS_STATE_DIR")
	project := filepath.Join(tmp, "project")
	if err := os.MkdirAll(project, 0o700); err != nil {
		return false, 0, "cannot make a temporary folder: " + err.Error()
	}
	state := filepath.Join(tmp, "state")
	sid := "selftest-" + strconv.Itoa(os.Getpid())
	base := func(extra M) M {
		d := M{"session_id": sid, "cwd": project}
		for k, v := range extra {
			d[k] = v
		}
		return d
	}
	var steps []string
	good := true
	add := func(name string, passed bool) {
		word := "ok"
		if !passed {
			word, good = "FAIL", false
		}
		steps = append(steps, name+" "+word)
	}
	_, line := handle(base(M{"hook_event_name": "SessionStart", "source": "startup"}), "q-kb", project, true, state)
	plugins := asMap(newStore(project, state).session(sid)["plugins"])
	_, has := plugins["q-kb"]
	add("register", line == "" && has)
	prompt := base(M{"hook_event_name": "UserPromptSubmit", "prompt": "auto status"})
	_, line = handle(prompt, router, project, false, state)
	add("line", strings.Contains(line, "status --json"))
	_, again := handle(prompt, router, project, false, state)
	add("once", again == "")
	add("turn", intOf(newStore(project, state).session(sid)["turn"], 0) == 1)
	return good, 0, strings.Join(steps, ", ")
}

func runSelftest(asJSON bool) int {
	done := make(chan struct{})
	go func() { // the whole test must end within 2 seconds
		select {
		case <-done:
		case <-time.After(2 * time.Second):
			fmt.Println("selftest: FAIL timeout: no answer within 2 seconds")
			os.Exit(1)
		}
	}()
	ok, ms, detail := selftest()
	close(done)
	detail = strings.ReplaceAll(strings.ReplaceAll(detail, "\r", " "), "\n", " ")
	if asJSON {
		var b strings.Builder // the key order of the Python selftest
		b.WriteString(`{"schema": 1, "ok": ` + strconv.FormatBool(ok) + `, "ms": ` + strconv.FormatFloat(ms, 'f', 1, 64) + `, "detail": `)
		jsonString(&b, detail)
		b.WriteString("}")
		fmt.Println(b.String())
	} else {
		status := "OK"
		if !ok {
			status = "FAIL"
		}
		fmt.Printf("selftest: %s %.1f ms (%s)\n", status, ms, detail)
	}
	if ok {
		return 0
	}
	return 1
}
