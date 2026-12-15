#!/usr/bin/env bash
# run-hook.sh - start a Python hook script of this plugin on Windows (Git Bash), macOS and Linux.
#
# Usage in hooks/hooks.json:
#   "command": "bash \"${CLAUDE_PLUGIN_ROOT}/hooks/run-hook.sh\" <script.py> [args...]"
#
# What it does:
# - finds the script next to this file (a plain file name; no folders, no "..");
# - picks a Python 3.8+ interpreter: $AI_SKILLS_PYTHON when set, else python3, python, py -3;
#   skips the Microsoft Store placeholder (a path under WindowsApps); an interpreter older than 3.8 stops at a
#   one-line version gate (exit 86) before the script runs, and the next one is tried;
# - on Windows turns /d/work/... into D:/work/... (Windows Python cannot read the Unix form);
# - runs python -I -S -B -X utf8 <script> [args] and passes stdin through. -I makes Python ignore PYTHON*
#   variables, so UTF-8 mode is switched on with -X utf8: stdout is UTF-8 even on code page 1252 / 932.
# Fast path: only bash built-ins before Python starts (no uname, cygpath, dirname or probe run), so one hook
# costs one bash and one Python start. Every extra process costs 50-300 ms on Windows.
# It always exits 0 and prints nothing of its own: no Python, a bad name or a crash of the script
# never blocks Claude Code and never adds text to the context (a hook must stay silent unless it has
# something to add, and must never fail the session). With no Python 3.8+ it writes the file
# <project>/.workflow/local/no-python (when that folder exists) so that lib/aiskills/doctor.py can say why.
# Source: shared/run-hook.sh in the repository; tools/sync_shared.py copies it into each plugin.

script="$1"
[ -n "$script" ] || exit 0
shift
case "$script" in
  */*|*\\*|..*|-*) exit 0 ;;
esac

self="${BASH_SOURCE[0]:-$0}"
self="${self//\\//}"
case "$self" in
  */*) dir="${self%/*}" ;;
  *) dir="." ;;
esac
case "$dir" in
  /*|[a-zA-Z]:/*) ;;
  *) dir="$(cd "$dir" 2>/dev/null && pwd)" || exit 0 ;;
esac
path="$dir/$script"
[ -f "$path" ] || exit 0

case "${OSTYPE:-}" in
  msys*|cygwin*|win*)
    case "$path" in
      /cygdrive/[a-zA-Z]/*) path="${path:10:1}:${path:11}" ;;
      /[a-zA-Z]/*) path="${path:1:1}:${path:2}" ;;
    esac
    ;;
esac

# For programs the script starts without -I (python -I itself ignores these two).
export PYTHONUTF8=1
export PYTHONIOENCODING=utf-8

# Version gate and start in one Python process: exit 86 = older than 3.8, nothing of the script ran.
# The script runs as with "python -I <script>": sys.argv[0] is its path, sys.path is left as -I sets it.
gate='import sys
if sys.version_info < (3, 8): sys.exit(86)
p = sys.argv[1]; sys.argv = sys.argv[1:]
exec(compile(open(p, "rb").read(), p, "exec"), {"__name__": "__main__", "__file__": p, "__builtins__": __builtins__})'

find_exe() {
  # sets $found to the program $1 (a path, or a name looked up in PATH) without starting a process
  local d f p="${1//\\//}"
  found=""
  case "$p" in
    */*) [ -f "$p" ] && [ -x "$p" ] && found="$p"; [ -n "$found" ]; return ;;
  esac
  set -f
  local IFS=:
  for d in $PATH; do
    for f in "$d/$1" "$d/$1.exe"; do
      if [ -f "$f" ] && [ -x "$f" ]; then found="$f"; set +f; return 0; fi
    done
  done
  set +f
  return 1
}

run_with() {
  # $1 = interpreter; returns 86 when it is missing, the Store placeholder or older than 3.8
  find_exe "$1" || return 86
  case "$found" in
    *WindowsApps*) return 86 ;;
  esac
  if [ "$1" = py ]; then
    "$found" -3 -I -S -B -X utf8 -c "$gate" "$path" "${args[@]}"
  else
    "$found" -I -S -B -X utf8 -c "$gate" "$path" "${args[@]}"
  fi
}

run_py() {
  # runs the script with the first Python 3.8+ (stdin passed through); 0 = it ran, 86 = no Python 3.8+
  local candidate
  for candidate in ${AI_SKILLS_PYTHON:+"$AI_SKILLS_PYTHON"} python3 python py; do
    run_with "$candidate"
    [ "$?" = 86 ] || return 0
  done
  return 86
}

# q-core on Windows (3.0.1): the Go router go/bin/q.exe answers "auto.py hook" first; experimental; red proof 24/24.
# Python stays the fallback and gives the same lines. q.exe runs only when go/bin/q.exe.ok is newer than q.exe:
# "auto.py go-verify" writes it after the SHA-256 is a known build and "q.exe --selftest" passes (lib/aiskills/gorouter.py),
# else it writes q.exe.bad, which keeps Python until q.exe changes. Python also answers with QKIT_ROUTER=python, with a
# file go/bin/q.exe.off, and when q.exe exits non-zero (then go-verify --failed writes q.exe.bad). Built-ins only here.
if [ "$script" = auto.py ] && [ "${1:-}" = hook ] && [ "${QKIT_ROUTER:-}" != python ]; then
  case "${OSTYPE:-}" in
    msys*|cygwin*|win*) gobin="${dir%/hooks}/go/bin" ;;
    *) gobin="" ;;
  esac
  exe="$gobin/q.exe"
  if [ -n "$gobin" ] && [ "$dir" != "${dir%/hooks}" ] && [ -f "$exe" ] && [ ! -e "$gobin/q.exe.off" ] \
     && [ ! "$gobin/q.exe.bad" -nt "$exe" ]; then
    if [ ! "$gobin/q.exe.ok" -nt "$exe" ]; then
      args=(go-verify)
      run_py </dev/null
    fi
    if [ "$gobin/q.exe.ok" -nt "$exe" ]; then
      input=""
      IFS= read -r -d '' input
      "$exe" "$@" <<<"$input" && exit 0
      args=(go-verify --failed "$?")
      run_py </dev/null
      args=("$@")
      run_py <<<"$input"
      exit 0
    fi
  fi
fi

args=("$@")
run_py && exit 0
# No Python 3.8+: leave a marker for the doctor check (lib/aiskills/doctor.py), only in an existing, real
# <project>/.workflow/local folder (no link on the way; built-ins only), and still print nothing.
mark="${CLAUDE_PROJECT_DIR:-}"
if [ -n "$mark" ] && [ -d "$mark/.workflow/local" ] && [ ! -L "$mark/.workflow" ] && [ ! -L "$mark/.workflow/local" ] \
   && [ ! -L "$mark/.workflow/local/no-python" ]; then
  printf '%s\n' "$script" > "$mark/.workflow/local/no-python" 2>/dev/null
fi
exit 0
