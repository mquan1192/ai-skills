#!/bin/sh
# probe.sh - sample SessionStart hook. The hook rules it shows: silent unless it has something to add, at most one
# short line per session, always exit 0, state only in the .probe folder of the project. It also writes one log line
# per run, so a test can see that it ran.
input=$(cat)
state="${CLAUDE_PROJECT_DIR:-.}/.probe"
[ -d "$state" ] || exit 0 # the plugin is not set up in this project

# value of a text field of the hook JSON
field() {
  printf '%s' "$input" | tr ',{}' '\n\n\n' | sed -n 's/^[[:space:]]*"'"$1"'"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p'
}

session=$(field session_id)
printf '%s\tsource=%s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$(field source)" >> "$state/hook-runs.log" 2>/dev/null
seen=$(cat "$state/hook-last-session.txt" 2>/dev/null)
if [ -n "$session" ] && [ "$session" = "$seen" ]; then
  exit 0 # once per session
fi
printf '%s\n' "$session" > "$state/hook-last-session.txt" 2>/dev/null
printf '%s\n' '{"hookSpecificOutput": {"hookEventName": "SessionStart", "additionalContext": "PROBE-HOOK-OK Probe plugin loaded (test sample)."}}'
exit 0
