package main

// The per-project state file, its mutex and the per-event lock (same files and fields as auto.py).

import (
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"time"
)

const (
	keepSessions = 50
	lockTTL      = 10.0
)

func sha(text string) string {
	sum := sha256.Sum256([]byte(text))
	return hex.EncodeToString(sum[:])
}

func claudeHome() string {
	if v := os.Getenv("CLAUDE_CONFIG_DIR"); v != "" {
		return v
	}
	home, _ := os.UserHomeDir()
	return filepath.Join(home, ".claude")
}

func stateFolder() string {
	if v := os.Getenv("AI_SKILLS_STATE_DIR"); v != "" {
		return v
	}
	return filepath.Join(claudeHome(), "ai-skills", "state")
}

var errUnsafe = errors.New("unsafe folder")

func checkFolder(path string) error {
	info, err := os.Lstat(path)
	if err != nil {
		return err
	}
	if info.Mode()&os.ModeSymlink != 0 || (!info.IsDir() && info.Mode()&os.ModeIrregular == 0) {
		return errUnsafe
	}
	return nil
}

func ensureFolder(path string) error {
	if err := os.MkdirAll(path, 0o700); err != nil {
		return err
	}
	return checkFolder(path)
}

func atomicWrite(path, text string) error {
	folder := filepath.Dir(path)
	if err := os.MkdirAll(folder, 0o777); err != nil {
		return err
	}
	tmp, err := os.CreateTemp(folder, ".auto-*.tmp")
	if err != nil {
		return err
	}
	name := tmp.Name()
	if _, err := tmp.WriteString(text); err != nil {
		tmp.Close()
		os.Remove(name)
		return err
	}
	if err := tmp.Close(); err != nil {
		os.Remove(name)
		return err
	}
	if err := os.Rename(name, path); err != nil {
		os.Remove(name)
		return err
	}
	return nil
}

type Store struct {
	folder, path, mutex string
}

func newStore(project, folder string) *Store {
	if folder == "" {
		folder = stateFolder()
	}
	path := filepath.Join(folder, sha(pyAbspath(project))[:16]+".json")
	return &Store{folder: folder, path: path, mutex: path + ".mutex"}
}

func (s *Store) read() M {
	if info, err := os.Lstat(s.path); err == nil && info.Mode()&os.ModeSymlink != 0 {
		return M{}
	}
	raw, err := os.ReadFile(s.path)
	if err != nil {
		return M{}
	}
	v, err := decodeJSON(raw)
	if err != nil {
		return M{}
	}
	m := asMap(v)
	if m == nil || asMap(m["sessions"]) == nil {
		return M{}
	}
	return m
}

func (s *Store) session(sid string) M {
	if e := asMap(asMap(s.read()["sessions"])[sid]); e != nil {
		return e
	}
	return M{}
}

func (s *Store) lock() bool {
	deadline := time.Now().Add(600 * time.Millisecond)
	for time.Now().Before(deadline) {
		f, err := os.OpenFile(s.mutex, os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0o600)
		if err == nil {
			f.Close()
			return true
		}
		if !errors.Is(err, os.ErrExist) {
			return false
		}
		if info, e2 := os.Stat(s.mutex); e2 == nil && nowSeconds()-modSeconds(info) > 5 {
			if os.Remove(s.mutex) == nil {
				continue
			}
		}
		time.Sleep(20 * time.Millisecond)
	}
	return false
}

// update runs fn on the session entry under the mutex and saves; false when it could not be saved.
func (s *Store) update(sid string, fn func(M)) (ok bool) {
	if ensureFolder(s.folder) != nil {
		return false
	}
	if !s.lock() {
		return false
	}
	defer os.Remove(s.mutex)
	data := s.read()
	sessions := asMap(data["sessions"])
	if sessions == nil {
		sessions = M{}
	}
	entry := asMap(sessions[sid])
	if entry == nil {
		entry = M{}
	}
	fn(entry)
	entry["t"] = nowSeconds()
	sessions[sid] = entry
	type kv struct {
		k string
		t float64
	}
	var all []kv
	for k, v := range sessions {
		t := 0.0
		if m := asMap(v); m != nil {
			t, _ = asNumber(m["t"])
		}
		all = append(all, kv{k, t})
	}
	sort.Slice(all, func(i, j int) bool {
		if all[i].t != all[j].t {
			return all[i].t < all[j].t
		}
		return all[i].k < all[j].k
	})
	if len(all) > keepSessions {
		all = all[len(all)-keepSessions:]
	}
	keep := M{}
	for _, e := range all {
		keep[e.k] = sessions[e.k]
	}
	var b strings.Builder
	encodeJSON(&b, M{"schema": 1, "sessions": keep})
	return atomicWrite(s.path, b.String()) == nil
}

// claim is true for the one process that wins the lock file of this event (O_CREAT | O_EXCL).
func claim(folder, sid, eventKey string) bool {
	locks := filepath.Join(folder, "locks")
	if ensureFolder(folder) != nil || ensureFolder(locks) != nil {
		return false
	}
	path := filepath.Join(locks, sha(sid)[:12]+"-"+eventKey+".lock")
	for i := 0; i < 2; i++ {
		f, err := os.OpenFile(path, os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0o600)
		if err == nil {
			f.Close()
			tidy(locks)
			return true
		}
		if !errors.Is(err, os.ErrExist) {
			return false
		}
		info, e2 := os.Stat(path)
		if e2 != nil {
			return false
		}
		if nowSeconds()-modSeconds(info) <= lockTTL {
			return false
		}
		if os.Remove(path) != nil { // the same event repeated long ago: take over
			return false
		}
	}
	return false
}

func tidy(locks string) {
	entries, err := os.ReadDir(locks)
	if err != nil {
		return
	}
	if len(entries) > 200 {
		entries = entries[:200]
	}
	now := nowSeconds()
	for _, e := range entries {
		if !strings.HasSuffix(e.Name(), ".lock") {
			continue
		}
		if info, err := e.Info(); err == nil && now-modSeconds(info) > 300 {
			os.Remove(filepath.Join(locks, e.Name()))
		}
	}
}

// eventKey names the lock of one event. It is not the Python hash (that one hashes repr() of the tool input), so a
// Go router and a Python router never share a lock: only one of them may be registered for an event.
func eventKey(data M) string {
	get := func(k string) string {
		if s, ok := data[k].(string); ok {
			return s
		}
		var b strings.Builder
		encodeJSON(&b, data[k])
		return b.String()
	}
	var toolInput strings.Builder
	encodeJSON(&toolInput, data["tool_input"])
	parts := []string{get("hook_event_name"), get("tool_name"), get("tool_use_id"), get("source"), get("prompt"), runeSlice(toolInput.String(), 2000)}
	return sha(strings.Join(parts, "\x00"))[:16]
}
