#!/usr/bin/env bash
# Installs, upgrades and rolls back Q Kit the way a user does, with built programs from a folder. Linux and Git Bash.
#
#   bash tools/release/e2e.sh <folder with q-linux-x64 and / or q-windows-x64.exe>
#
# Works in a temporary folder outside the repository and never touches the user's Claude Code settings.
# The upgrade parts need the tags v3.1.0, v4.0.0, v4.1.0 and v4.2.0 in the clone; 3.1.0 also Python 3 and PowerShell 7 (what
# it needs itself), 4.0.0 and later their program, from the folder QKIT_E2E_OLD/v<version> or from their Release. The
# video part needs ffmpeg. A part whose tool is missing prints SKIP. Last line: `e2e: OK (n passed, k skipped)`.
set -uo pipefail
if [ $# -ne 1 ] || [ ! -d "$1" ]; then echo "usage: bash tools/release/e2e.sh <folder with the built programs>" >&2; exit 2; fi
progs=$(cd "$1" && pwd) repo=$(cd "$(dirname "$0")/../.." && pwd)
case "$(uname -s)" in MINGW* | MSYS* | CYGWIN*) windows=1 mine=q-windows-x64.exe ;; *) windows=0 mine=q-linux-x64 ;; esac
[ -f "$progs/$mine" ] || { echo "e2e: $mine is not in $progs" >&2; exit 2; }
native() { if [ $windows = 1 ]; then cygpath -m "$1"; else printf '%s' "$1"; fi; }
top=$(mktemp -d); top=$(cd "$top" && pwd -P)
trap 'rm -rf "${top:?}"' EXIT
export HOME="$top/home" CLAUDE_CONFIG_DIR DOTNET_SYSTEM_GLOBALIZATION_INVARIANT=1 PYTHONUTF8=1
mkdir -p "$HOME/.claude"; CLAUDE_CONFIG_DIR=$(native "$HOME/.claude")
if [ $windows = 1 ]; then USERPROFILE=$(cygpath -w "$HOME"); export USERPROFILE; fi
unset CLAUDE_CODE_REMOTE CLAUDE_ENV_FILE CLAUDE_PROJECT_DIR CLAUDE_PLUGIN_ROOT QKIT_BIN_SOURCE QKIT_BOOT AI_SKILLS_STATE_DIR
git config --global user.name e2e; git config --global user.email e2e
git config --global core.autocrlf false; git config --global init.defaultBranch main

passed=0 failed=0 skipped=0
ok() { passed=$((passed + 1)); echo "PASS $1"; }
bad() { failed=$((failed + 1)); echo "FAIL $1"; if [ -n "${2:-}" ]; then printf '%s\n' "$2" | tail -n 12 | sed 's/^/     | /'; fi; }
skip() { skipped=$((skipped + 1)); echo "SKIP $1"; }
is() { if [ "$2" = "$3" ]; then ok "$1"; else bad "$1" "got: $2
want: $3"; fi; }                                  # is <what> <got> <want>
has() { case "$2" in *"$3"*) ok "$1" ;; *) bad "$1" "no '$3' in: $2" ;; esac; }   # has <what> <text> <part>
sum() { sha256sum <"$1" | cut -d ' ' -f 1; }
tree() { (cd "$1" && find . -type f -not -path './.git/*' -not -path './.qkit-backup/*' -print0 | sort -z | xargs -0 sha256sum | sed 's/ \*/  /'); }   # Git Bash writes " *"

# ---- the kit as it will be in the tagged commit: the hashes of the two programs are in boot/SHA256SUMS
kit="$top/kit"; mkdir -p "$kit"
git -C "$repo" ls-files -z --cached --others --exclude-standard | (cd "$repo" && tar cf - --ignore-failed-read --null -T - 2>/dev/null) | tar xf - -C "$kit"
boot="$kit/plugins/q-core/boot" bin="$kit/plugins/q-core/bin"
grep -vE '  (q\.exe|linux-x64/q)$' "$boot/SHA256SUMS" >"$top/sums"
for pair in q-windows-x64.exe:q.exe q-linux-x64:linux-x64/q; do
  if [ -f "$progs/${pair%%:*}" ]; then echo "$(sum "$progs/${pair%%:*}")  ${pair#*:}" >>"$top/sums"; fi
done
cp "$top/sums" "$boot/SHA256SUMS"
version=$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' "$kit/plugins/q-core/.claude-plugin/plugin.json" | head -n 1)

echo "== start program without a download"
gone=$(native "$top/nothing-here")
out=$(QKIT_BIN_SOURCE=https://127.0.0.1:9/none sh "$boot/q-boot.sh" --hook --then hook --plugin q-core </dev/null 2>&1); code=$?
is "blocked network at session start: exit 0" "$code" 0
is "blocked network at session start: one line" "$(printf '%s\n' "$out" | grep -c .)" 1
has "blocked network at session start: says that Q Kit is off" "$out" "Q Kit is off"
is "the next session says nothing" "$(QKIT_BIN_SOURCE=https://127.0.0.1:9/none sh "$boot/q-boot.sh" --hook --then hook --plugin q-core </dev/null 2>&1; echo $?)" 0
rm -rf "${bin:?}"
mkdir "$top/wrong"; for f in q-windows-x64.exe q-linux-x64; do echo "not the program" >"$top/wrong/$f"; done
out=$(sh "$boot/q-boot.sh" --from "$top/wrong" 2>&1); code=$?
is "a program with another SHA-256 is refused: exit 1" "$code" 1
has "a program with another SHA-256 is refused: message" "$out" "SHA-256"
is "a refused program leaves nothing behind" "$(find "$bin" -type f -size +0 -name '*q*' ! -name '.q-boot.failed' ! -name q | grep -c .)" 0
rm -rf "${bin:?}"

echo "== start program"
out=$(sh "$boot/q-boot.sh" --from "$progs" 2>&1); code=$?
is "install from a folder: exit 0" "$code" 0
q="$bin/q"
is "q version" "$("$q" version 2>&1)" "q $version"
out=$(sh "$boot/q-boot.sh" --from "$gone" 2>&1); has "a second run needs no source" "$out" "already installed"
if [ $windows = 1 ]; then
  rm -rf "${bin:?}"
  out=$(powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$(cygpath -w "$boot/q-boot.ps1")" -From "$(cygpath -w "$progs")" 2>&1); code=$?
  is "install with Windows PowerShell: exit 0" "$code" 0
  is "q.exe version" "$("$bin/q.exe" version 2>&1 | tr -d '\r')" "q $version"
fi

setup() { "$q" setup "$@" --target "$(native "$project")" 2>&1; }   # setup <plan|apply|rollback> [options]
session() { # one session start and one prompt through the router of the project's q
  local p; p=$(native "$project")
  printf '{"hook_event_name":"SessionStart","source":"startup","session_id":"e2e","cwd":"%s"}' "$p" | "$q" hook --plugin q-core >/dev/null || return 1
  printf '{"hook_event_name":"UserPromptSubmit","prompt":"hello","session_id":"e2e","cwd":"%s"}' "$p" | "$q" hook --plugin q-core >/dev/null
}
new_project() { project="$top/$1"; mkdir -p "$project"; git init -q "$project"; echo "# demo" >"$project/README.md"; }
round_trip() { # round_trip <name> [options of plan and apply]: plan, apply, doctor, rollback; the state in between stays for `inside`
  local name=$1 before out code digest; shift
  before=$(tree "$project")
  out=$(setup plan "$@"); code=$?
  is "$name: plan exit 0" "$code" 0; if [ $code != 0 ]; then printf '%s\n' "$out" | tail -n 5; return; fi
  is "$name: plan writes nothing" "$(tree "$project")" "$before"
  digest=$(printf '%s\n' "$out" | sed -n 's/.*digest \([0-9a-f]*\).*/\1/p' | tail -n 1)
  out=$(setup apply "$@" --expect "$digest"); code=$?
  is "$name: apply exit 0" "$code" 0; if [ $code != 0 ]; then printf '%s\n' "$out" | tail -n 5; return; fi
  out=$(setup plan "$@"); has "$name: a second plan has nothing to do" "$out" "DA CAI $version"
  session && ok "$name: session start and prompt" || bad "$name: session start and prompt"
  out=$("$q" doctor --root "$(native "$project")" 2>&1); code=$?
  if printf '%s\n' "$out" | grep -q '^FAIL'; then bad "$name: doctor" "$(printf '%s\n' "$out" | grep -E '^(FAIL|doctor)')"; else ok "$name: doctor, $(printf '%s\n' "$out" | tail -n 1 | tr -d '\r')"; fi
  if [ -n "${inside:-}" ]; then "$inside"; fi
  out=$(setup rollback --apply); code=$?
  is "$name: rollback exit 0" "$code" 0
  after=$(tree "$project" | grep -vF "${ignore:-  ./.gitignore}"); before=$(printf '%s\n' "$before" | grep -vF "${ignore:-  ./.gitignore}")
  if [ "$after" = "$before" ]; then ok "$name: every file is back, byte for byte"; else bad "$name: every file is back" "$(diff <(printf '%s\n' "$before") <(printf '%s\n' "$after"))"; fi
}

echo "== new install"
for way in plugin folder; do new_project "new-$way"; round_trip "new install, $way" --env local --way $way; done

echo "== upgrade from 3.1.0"
old="$top/old"; mkdir "$old"
py=$(command -v python3 || command -v python || true) pwsh=$(command -v pwsh || true)
if ! git -C "$repo" rev-parse -q --verify 'v3.1.0^{commit}' >/dev/null; then skip "upgrade: no tag v3.1.0 in this clone"; else
  git -C "$repo" archive v3.1.0 | tar xf - -C "$old"
  if [ -z "$pwsh" ]; then skip "upgrade of a script install: no pwsh"; else
    new_project up-plugin
    out=$("$pwsh" -NoProfile -File "$(native "$old/tools/install/install-i3.ps1")" -Target "$(native "$project")" -Apply 2>&1); code=$?
    is "3.1.0 script install" "$code" 0
    round_trip "upgrade of a script install" --env local
  fi
  if [ -z "$py" ] || ! "$py" -c 'import sys; sys.exit(sys.version_info < (3, 9))' 2>/dev/null; then skip "upgrade of a folder install: no Python"; else
    new_project up-folder; mkdir -p "$project/kb"
    printf -- '---\nid: DOC-1\ntitle: Orders\n---\n# Orders\n\nAn order is closed after the payment. RULE-1 says so.\n' >"$project/kb/orders.md"
    for p in q-kb q-flow q-design; do
      data=''; if [ $p = q-kb ]; then data=--init-data; fi
      out=$(cd "$old" && "$py" -I -B "plugins/$p/setup/install.py" --target "$(native "$project")" --apply $data 2>&1); is "3.1.0 folder install of $p" "$?" 0
    done
    (cd "$project" && "$py" -I -B .qkb/engine/scripts/qkb.py build >/dev/null 2>&1); is "3.1.0 index" "$?" 0
    kb_after() {
      local out
      out=$(cd "$project" && "$q" kb status 2>&1); has "old index is seen as old" "$out" "STALE"
      out=$(cd "$project" && "$q" kb update 2>&1); is "q kb update" "$?" 0
      out=$(cd "$project" && "$q" kb status 2>&1); has "index is current" "$out" "CURRENT"
      out=$(cd "$project" && "$q" kb search payment 2>&1); has "search finds the page" "$out" "orders"
    }
    # The index is data: `q kb update` changes it on purpose, the rollback of the program does not touch it.
    ignore='  ./.qkb/cache/' inside=kb_after round_trip "upgrade of a folder install" --env local --way folder
    out=$(cd "$project" && "$py" -I -B .qkb/engine/scripts/qkb.py update 2>&1 && "$py" -I -B .qkb/engine/scripts/qkb.py search payment 2>&1); code=$?
    is "after the rollback 3.1.0 reads the index again" "$code" 0; has "after the rollback 3.1.0 finds the page" "$out" "orders"
  fi
fi

for from in 4.0.0 4.1.0 4.2.0; do
  echo "== upgrade from $from"
  if [ "$version" = "$from" ]; then skip "upgrade: this is $from"; continue; fi
  if ! git -C "$repo" rev-parse -q --verify "v$from^{commit}" >/dev/null; then skip "upgrade: no tag v$from in this clone"; continue; fi
  short=${from//[.0]/} oldkit="$top/old${from//[.0]/}"; mkdir "$oldkit"   # short names: paths on Windows are limited
  git -C "$repo" archive "v$from" | tar xf - -C "$oldkit"
  if ! out=$(sh "$oldkit/plugins/q-core/boot/q-boot.sh" ${QKIT_E2E_OLD:+--from "$QKIT_E2E_OLD/v$from"} 2>&1); then skip "upgrade: no program of $from ($(printf '%s\n' "$out" | tail -n 1))"; continue; fi
  new=$q
  for way in plugin folder; do
    new_project "up$short-$way"
    q="$oldkit/plugins/q-core/bin/q"
    out=$(setup plan --env local --way $way); digest=$(printf '%s\n' "$out" | sed -n 's/.*digest \([0-9a-f]*\).*/\1/p' | tail -n 1)
    out=$(setup apply --env local --way $way --expect "$digest"); is "$from install, $way" "$?" 0
    has "$from install, $way: version" "$(setup plan --env local --way $way)" "DA CAI $from"
    q=$new
    case "$(setup plan --env local --way $way)" in *"da sua trong"*) bad "upgrade from $from, $way: the list of its files" ;; *) ok "upgrade from $from, $way: the list of its files" ;; esac
    round_trip "upgrade from $from, $way" --env local --way $way
  done
done

echo "== q-video with real ffmpeg"
if ! command -v ffmpeg >/dev/null; then skip "video: no ffmpeg"; else
  v="$top/video dữ liệu"; mkdir "$v"
  ffmpeg -loglevel error -f lavfi -i testsrc=size=320x240:rate=25:duration=3 -f lavfi -i sine=duration=3 -shortest -pix_fmt yuv420p "$(native "$v/a.mp4")" </dev/null
  ffmpeg -loglevel error -f lavfi -i testsrc2=size=640x360:rate=30:duration=3 -pix_fmt yuv420p "$(native "$v/b.mp4")" </dev/null
  printf '# source | in | out | label\na.mp4 | 0:00.5 | 0:01.5 | one\nb.mp4 | 1 | 2.5 | two\n' >"$v/cut.md"
  out=$(cd "$v" && "$q" video cutlist-check cut.md 2>&1); is "video cutlist-check" "$?" 0; [ -n "$out" ] || bad "video cutlist-check prints nothing"
  out=$(cd "$v" && "$q" video cut-commands cut.md --size 320x240 --fps 25 --out-dir out --run 2>&1); code=$?
  if [ $code = 0 ]; then ok "video cut-commands --run"; else bad "video cut-commands --run" "$out"; fi
  made=$(find "$v/out" -name '*.mp4' -size +1k 2>/dev/null | wc -l | tr -d ' ')
  if [ "$made" -ge 1 ]; then ok "video: $made file(s) written"; else bad "video: no file written" "$out"; fi
  final=$(ls -t "$v"/out/*.mp4 2>/dev/null | head -n 1)
  if [ -n "$final" ] && command -v ffprobe >/dev/null; then
    len=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$(native "$final")" | tr -d '\r')
    if awk "BEGIN { exit !($len > 2.3 && $len < 2.8) }"; then ok "video: the final file is 2.5 s long"; else bad "video: length $len, not 2.5"; fi
  fi
  printf '<!doctype html><meta charset="utf-8"><title>t</title><body style="margin:0;background:#246"><h1 style="color:#fff">Q</h1><script>window.renderAt=function(t){document.body.style.opacity=1}</script></body>' >"$v/scene.html"
  began=$SECONDS
  out=$(cd "$v" && "$q" video render-plan scene.html --duration 1 --fps 5 --width 320 --height 240 --work work --out scene.mp4 --run ${QKIT_E2E_BROWSER:+--browser "$QKIT_E2E_BROWSER"} ${QKIT_E2E_NO_SANDBOX:+--no-sandbox} 2>&1); code=$?
  case "$code:$out" in
    0:*) if [ -s "$v/scene.mp4" ]; then ok "video render-plan --run in a browser ($((SECONDS - began)) s)"; else bad "video render-plan wrote no file" "$out"; fi ;;
    *) bad "video render-plan --run" "$out" ;;
  esac
fi

if [ $failed = 0 ]; then echo "e2e: OK ($passed passed, $skipped skipped)"; exit 0; fi
echo "e2e: FAIL ($failed failed, $passed passed, $skipped skipped)"; exit 1
