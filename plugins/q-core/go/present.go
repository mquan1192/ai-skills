package main

// Which Q Kit plugins are on for a project, read from the files (R1, 4.0.0; port of auto.py enabled_plugins).
// The 3.x plugins recorded themselves at SessionStart with --register; 4.0 plugins do not, the router reads this.

import (
	"path/filepath"
	"sort"
	"strings"
)

const installRecord = "install-record.json"

var folderStates = [][2]string{{".qkb", "q-kb"}, {".workflow", "q-flow"}, {".design", "q-design"}, {".writing-style", "q-write"}}

// enabledPlugins: enabledPlugins of the user, project and local settings (far to near: the nearest scope that names a
// plugin decides) and the install record of a folder install. A broken or missing file counts as nothing.
func enabledPlugins(project string) []string {
	state := map[string]bool{}
	for _, path := range []string{filepath.Join(claudeHome(), "settings.json"),
		filepath.Join(project, ".claude", "settings.json"), filepath.Join(project, ".claude", "settings.local.json")} {
		data, _ := readJSONObject(path)
		for key, on := range asMap(data["enabledPlugins"]) {
			name := strings.SplitN(key, "@", 2)[0]
			if b, ok := on.(bool); ok && strings.HasPrefix(name, "q-") {
				state[name] = b
			}
		}
	}
	set := map[string]bool{}
	for name, on := range state {
		if on {
			set[name] = true
		}
	}
	for _, fs := range folderStates {
		if isFile(filepath.Join(project, fs[0], installRecord)) {
			set[fs[1]] = true
		}
	}
	out := make([]string, 0, len(set))
	for name := range set {
		out = append(out, name)
	}
	sort.Strings(out)
	return out
}

// presentPlugins: recorded by the router at SessionStart (from_settings), recorded by a 3.x plugin (plugins) and the
// caller; a session that recorded nothing is read from the files now.
func presentPlugins(entry M, caller, project string) map[string]bool {
	present := map[string]bool{}
	for k := range asMap(entry["plugins"]) {
		present[k] = true
	}
	for _, v := range asList(entry["from_settings"]) {
		if name, ok := v.(string); ok {
			present[name] = true
		}
	}
	if caller != "" {
		present[caller] = true
	}
	others := 0
	for k := range present {
		if k != caller {
			others++
		}
	}
	if others == 0 {
		for _, name := range enabledPlugins(project) {
			present[name] = true
		}
	}
	return present
}
