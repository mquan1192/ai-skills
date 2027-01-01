#!/bin/sh
# Q Kit bootstrap: builds bin/ next to boot/ with the one program this machine needs.
#
#   sh q-boot.sh [--hook] [--target windows-x64|linux-x64] [--from <URL|folder>] [--force] [--then <arguments of q>...]
#
#   --hook    session start: every outcome exits 0, a failure prints one line, then an hour of silence
#   --target  fetch the program of another system
#   --from    take the program from this URL or folder instead of the address in boot/SOURCE
#   --force   fetch again even when bin/ is up to date
#   --then    must be last: run the program with these arguments afterwards; it gets stdin untouched
#
# Environment: QKIT_BIN_SOURCE (same as --from: an http(s) address or a folder, never printed), QKIT_BOOT=off (no download in --hook mode),
# CLAUDE_CODE_REMOTE (wording of the advice), CLAUDE_ENV_FILE (gets the PATH line).
# Test hooks, never set them by hand: QKIT_TEST_UNAME_S, QKIT_TEST_UNAME_M replace `uname -s`, `uname -m`.
#
# Exit codes: 0 done, 1 download or write failed or SHA-256 mismatch, 2 bad use, 3 unsupported machine,
# 4 no program published for this version. The SHA-256 always comes from boot/SHA256SUMS, never from the source.
# bin/SHA256SUMS is written last: a copy that equals boot/SHA256SUMS means "this version is fully built". The program
# itself is compared with that list on every run by hand and once a day in --hook mode; a damaged one is fetched again.
# POSIX sh only. This script never reads stdin: it belongs to the program started by --then.
set -u

hook=0 force=0 then=0 damaged=0 tries=0 target='' from='' tmp='' old=''

say() { # say <text>: one line for a person who ran this by hand
  if [ "$hook" = 0 ] && [ "$then" = 0 ]; then printf '[qkit] %s\n' "$1"; fi
}
undo() { # removes a half-done download and puts back a program that was moved aside
  if [ -n "$tmp" ]; then rm -f "${tmp:?}"; fi
  if [ -n "$old" ] && [ ! -e "$bin/q.exe" ]; then mv -n "$old" "$bin/q.exe" 2>/dev/null; fi
}
fail() { # fail <exit code> <text>
  undo
  if [ "$hook" = 0 ]; then
    printf '[qkit] %s\n' "$2" >&2
  else
    # The mark keeps the next hour silent and offline. A plugin folder that cannot be written has it in the state
    # folder of the user, with the path of bin/ at the end; without that folder too the line comes every time.
    case "$1" in
      1 | 3)
        now="$(date +%s) $(sha256 "$boot/SHA256SUMS")"
        { mkdir -p "$bin" && echo "$now" >"$bin/.q-boot.failed"; } 2>/dev/null ||
          { [ -n "$state_dir" ] && mkdir -p "$state_dir" && printf '%s %s\n' "$now" "$bin" >"$state_dir/boot.failed"; } 2>/dev/null
        ;;
    esac
    printf '[qkit] %s\n' "$2"
  fi
  exit "$1"
}
usage() {
  text="$1; usage: q-boot.sh [--hook] [--target windows-x64|linux-x64] [--from <URL|folder>] [--force] [--then <arguments>...]"
  if [ "$hook" = 1 ]; then
    printf '[qkit] %s\n' "$text"
    exit 0
  fi
  fail 2 "$text"
}
sha256() { # sha256 <file>: nothing when it cannot be read, another session may just be replacing it
  hash_of "$1" 2>/dev/null
}
hash_of() { # from stdin, so that no tool escapes or repeats the name
  if command -v sha256sum >/dev/null 2>&1; then
    h=$(sha256sum <"$1") || return 1
  elif command -v shasum >/dev/null 2>&1; then
    h=$(shasum -a 256 <"$1") || return 1
  elif command -v openssl >/dev/null 2>&1; then
    h=$(openssl dgst -sha256 <"$1") || return 1
    h=${h##*= }
  else
    return 1
  fi
  printf '%s' "${h%% *}"
}
sum_of() { # sum_of <path inside bin/>: its hash in boot/SHA256SUMS
  while read -r sum name || [ -n "$sum" ]; do
    if [ "$name" = "$1" ]; then printf '%s' "$sum"; fi
  done 2>/dev/null <"$boot/SHA256SUMS"
}
same() { cmp -s "$boot/$1" "$bin/$1" 2>/dev/null; }
new_temp() { # new_temp <folder>: a file name that is unique for each run
  mktemp "$1/.q-tmp.XXXXXX" 2>/dev/null || printf '%s' "$1/.q-tmp.$$"
}
no_write() { fail 1 "cannot write to $bin; close the sessions that use it, check the permissions and the free space, then run: sh \"$boot/q-boot.sh\""; }
again() { # Windows refuses for a moment to replace a file that another session reads: ten more tries, two seconds in all
  tries=$((tries + 1))
  if [ "$tries" -gt 10 ]; then return 1; fi
  # a sleep without fractions: two tries of a second each
  sleep 0.2 2>/dev/null || { tries=$((tries + 4)) && sleep 1; }
}
put() { # put <name> <mode>: boot/<name> to bin/<name> when it is not the same already
  until same "$1"; do
    small=$(new_temp "$bin")
    if { cp "$boot/$1" "$small" && chmod "$2" "$small" && mv -f "$small" "$bin/$1"; } 2>/dev/null; then return 0; fi
    rm -f "${small:?}"
    again || no_write
  done
}
failed_recently() { mark_counts "$bin/.q-boot.failed" '' || { [ -n "$state_dir" ] && mark_counts "$state_dir/boot.failed" "$bin"; }; }
mark_counts() { # the mark holds "<seconds> <SHA-256 of boot/SHA256SUMS>" and maybe a path; an updated plugin makes it void
  t='' of='' for_bin=''
  { read -r t of for_bin <"$1"; } 2>/dev/null || return 1
  if [ "$for_bin" != "$2" ]; then return 1; fi
  case "$t" in '' | 0* | *[!0-9]* | ????????????*) return 1 ;; esac
  age=$(($(date +%s) - t))
  [ "$age" -ge 0 ] && [ "$age" -lt 3600 ] && [ "$of" = "$(sha256 "$boot/SHA256SUMS")" ]
}
intact() { # is the program still the published one? A hook looks once a day; QKIT_BOOT=off leaves it alone
  today=$(date +%Y%m%d) day=''
  if [ "${QKIT_BOOT:-}" = off ]; then return 0; fi
  if [ "$hook" = 1 ]; then
    { read -r day <"$bin/.q-boot.checked"; } 2>/dev/null
    if [ "$day" = "$today" ]; then return 0; fi
  fi
  want=$(sum_of "$file") got=$(sha256 "$out")
  # No line in the list or no tool to compare with: nothing to say about the file.
  if [ -n "$want" ] && [ -n "$got" ] && [ "$got" != "$want" ]; then
    # It must not run again. Windows refuses to remove one that runs but does rename it; a later run removes it.
    rm -f "${bin:?}/SHA256SUMS" "${out:?}" 2>/dev/null
    if [ -e "$out" ]; then mv -f "$out" "$bin/.q-old.$$.$(date +%s).exe" 2>/dev/null; fi
    if [ -e "$out" ]; then
      # A folder that cannot be written: without the run bit, or at least not from here.
      chmod a-x "$out" 2>/dev/null
      damaged=1
    fi
    return 1
  fi
  { echo "$today" >"$bin/.q-boot.checked"; } 2>/dev/null
  return 0
}
add_path() { # bin/ was not there when this session started, so it is not on its PATH yet
  if [ -z "${CLAUDE_ENV_FILE:-}" ]; then return 0; fi
  p=$bin
  case "$p" in *[\\\"\$\`]*) p=$(printf '%s' "$p" | sed 's/[\\"$`]/\\&/g') ;; esac
  line="export PATH=\"${p}:"'$PATH"'
  if grep -qxF -e "$line" "$CLAUDE_ENV_FILE" 2>/dev/null; then return 0; fi
  if [ -n "$(tail -c 1 "$CLAUDE_ENV_FILE" 2>/dev/null)" ]; then
    line="
$line"
  fi
  { printf '%s\n' "$line" >>"$CLAUDE_ENV_FILE"; } 2>/dev/null || return 0
}
install_q_exe() { # install_q_exe <new q.exe, or nothing to keep the one in place>: Git Bash, launcher and program
  # Git Bash takes the name `q` for `q.exe`, so bin/q is only written while there is no q.exe. Windows does
  # not overwrite a program that runs but does rename it, so the old one moves aside; a later run removes it.
  if same q; then
    if [ -z "$1" ]; then return 0; fi
    # Another session may have been faster; its q.exe is as good.
    if [ -s "$bin/q.exe" ] && [ "$(sha256 "$bin/q.exe")" = "$want" ]; then
      rm -f "${1:?}"
      return 0
    fi
  fi
  if [ -e "$bin/q.exe" ]; then
    old="$bin/.q-old.$$.$(date +%s).exe"
    # This fails when another session has just done the same; what counts is the state at the end.
    if ! mv -f "$bin/q.exe" "$old" 2>/dev/null; then old=''; fi
  fi
  if [ ! -e "$bin/q.exe" ]; then put q 755; fi
  if [ -n "$1" ]; then
    until mv -f "$1" "$bin/q.exe" 2>/dev/null; do
      if [ "$(sha256 "$bin/q.exe")" = "$want" ]; then
        rm -f "${1:?}"
        break
      fi
      again || no_write
    done
  fi
  if [ -n "$old" ]; then
    # Only a program that stays (no new one was given) goes back. After an update the place can be empty for a moment,
    # when another session puts its copy there: the version from before the update must not take it.
    if [ -z "$1" ] && [ ! -e "$bin/q.exe" ]; then mv -n "$old" "$bin/q.exe" 2>/dev/null; fi
    rm -f "${old:?}" 2>/dev/null
    old=''
  fi
  until same q; do again || no_write; done
}
download() { # the program of $target to $tmp, checked
  # A project can set the environment of a session: its text never reaches the session or the options of curl.
  src=${from:-${QKIT_BIN_SOURCE:-}} said='the source in QKIT_BIN_SOURCE'
  if [ -z "$src" ]; then
    while read -r src || [ -n "$src" ]; do
      case "$src" in '' | '#'*) src='' ;; *) break ;; esac
    done 2>/dev/null <"$boot/SOURCE"
  fi
  src=${src%/}
  if [ -n "$from" ] || [ -z "${QKIT_BIN_SOURCE:-}" ]; then said=$src; fi
  state='Q Kit is off'
  if [ "$damaged" = 0 ] && [ -n "$host_file" ] && [ -s "$bin/$host_file" ]; then state='the previous version of Q Kit stays in use'; fi
  tmp=$(new_temp "${out%/*}") http=''
  case "$src" in
    https://* | http://*)
      # A session start waits 40 seconds at most, and 10 when the connection stalls; a run by hand waits for as
      # long as data comes. An https address never leads to a plain http one.
      if [ "$hook" = 1 ]; then limit='--max-time 40 --speed-time 10 --speed-limit 100000'; else limit='--speed-time 60 --speed-limit 1000'; fi
      case "$src" in https:*) only='=https' ;; *) only='=http,https' ;; esac
      if command -v curl >/dev/null 2>&1; then
        tool=curl
        # shellcheck disable=SC2086 # $limit is a list of options
        http=$(curl -fsSL --connect-timeout 5 $limit --max-filesize 100000000 --proto "$only" --proto-redir "$only" \
          -o "$tmp" -w '%{http_code}' --url "$src/$asset" </dev/null 2>/dev/null)
        code=$?
      elif command -v wget >/dev/null 2>&1; then
        tool=wget
        if [ "$hook" = 1 ] && command -v timeout >/dev/null 2>&1; then
          timeout 40 wget -q -t 1 -T 10 -O "$tmp" "$src/$asset" </dev/null >/dev/null 2>&1
        else
          wget -q -t 1 -T 10 -O "$tmp" "$src/$asset" </dev/null >/dev/null 2>&1
        fi
        code=$?
      else
        tool='no curl or wget' code=127
      fi
      if [ "$code" != 0 ]; then
        # The server answered and has no such file: no network setting repairs that.
        case "$tool:$code:$http" in
          curl:22:404 | curl:22:410)
            fail 1 "$asset is not published at $said (HTTP $http), so $state; this version of Q Kit may not be released yet, try again later or report it at https://github.com/mquan1192/ai-skills/issues"
            ;;
        esac
        if [ "${CLAUDE_CODE_REMOTE:-}" = true ]; then
          fail 1 "could not download $asset ($tool, code $code), so $state; set the network access of this environment to Limited with package managers, or allow github.com and release-assets.githubusercontent.com, then start a new session"
        fi
        fail 1 "could not download $asset ($tool, code $code), so $state; check the proxy or firewall; on a slow line run sh \"$boot/q-boot.sh\" yourself, it has no time limit; or get $asset from $said on another machine and run: sh \"$boot/q-boot.sh\" --from <folder>"
      fi
      ;;
    *)
      if ! cp -- "$src/$asset" "$tmp" 2>/dev/null; then
        fail 1 "could not copy $asset from the folder $said, so $state; put the file there and run: sh \"$boot/q-boot.sh\" --from <folder>"
      fi
      ;;
  esac
  got=$(sha256 "$tmp") || fail 1 "no SHA-256 tool (sha256sum, shasum or openssl), so $state; install one, then run: sh \"$boot/q-boot.sh\""
  if [ "$got" != "$want" ]; then
    fail 1 "$asset does not have the SHA-256 that this version expects, so $state; try again later or report it at https://github.com/mquan1192/ai-skills/issues"
  fi
  chmod 755 "$tmp" 2>/dev/null
}
build() { # runs in a subshell: `fail` ends the build, not the script
  if [ -z "$file" ]; then
    fail 3 "Q Kit runs on Windows x64 and Linux x64 only; keep this machine on Q Kit 3.1.0: https://github.com/mquan1192/ai-skills/blob/main/UPGRADING.md"
  fi
  want=$(sum_of "$file")
  if [ -z "$want" ]; then
    # A development copy: nothing to download and nothing the user can do, so a hook stays silent.
    if [ "$hook" = 1 ]; then exit 4; fi
    fail 4 "no $target program is published for this version of Q Kit (boot/SHA256SUMS has no line for $file)"
  fi
  trap 'undo; exit 1' HUP INT TERM
  mkdir -p "${out%/*}" 2>/dev/null || no_write
  # What a stopped session left behind. One that still runs is younger than an hour.
  find "$bin" -name '.q-tmp.*' -type f -mmin +60 -exec rm -f {} + </dev/null >/dev/null 2>&1
  # After an update the program may still be the right one; then only the small files change.
  if [ "$force" = 1 ] || [ ! -s "$out" ] || [ "$(sha256 "$out")" != "$want" ]; then download; fi
  if [ "$windows" = 0 ]; then
    put q 755
  elif [ "$file" = q.exe ]; then
    install_q_exe "$tmp"
    tmp=''
  else
    install_q_exe ''
  fi
  if [ -n "$tmp" ]; then
    mv -f "$tmp" "$out" 2>/dev/null || no_write
    tmp=''
  fi
  if [ "$windows" = 0 ] && [ "$target" = "$host" ]; then
    # A folder mounted noexec or a security rule: without the run bit the hooks stay silent instead of failing each time.
    chmod 755 "$out" 2>/dev/null
    { "$out" version </dev/null >/dev/null; } 2>/dev/null
    case $? in
      126 | 127)
        chmod 644 "$out" 2>/dev/null
        fail 1 "this machine refuses to run $out, so Q Kit is off; the folder may be mounted noexec or blocked by a security rule: allow it there, then run: sh \"$boot/q-boot.sh\""
        ;;
    esac
  fi
  put SOURCE 644
  # The other program in bin/ must match the new list too. An old one of this machine keeps working and
  # keeps bin/ marked as not built; an old one of another system is removed, `--target` brings it back.
  for o in q.exe linux-x64/q; do
    if [ "$o" = "$file" ] || [ ! -e "$bin/$o" ] || [ "$(sha256 "$bin/$o")" = "$(sum_of "$o")" ]; then continue; fi
    if [ "$o" = "$host_file" ]; then exit 0; fi
    rm -f "${bin:?}/${o:?}" 2>/dev/null
  done
  put SHA256SUMS 644
  rm -f "${bin:?}/.q-boot.failed"
  { date +%Y%m%d >"$bin/.q-boot.checked"; } 2>/dev/null
  return 0
}

# Where this script is. `pwd` gives the /c/... form in Git Bash, which is what PATH needs there.
case "$0" in */*) boot=${0%/*} ;; *\\*) boot=${0%\\*} ;; *) boot=. ;; esac
root=$(CDPATH='' cd -- "$boot/.." 2>/dev/null && pwd) || root=$boot/..
boot=$root/boot bin=$root/bin
# The state folder of Q Kit, as the router finds it.
state_dir=${CLAUDE_CONFIG_DIR:-${HOME:+$HOME/.claude}}
state_dir=${AI_SKILLS_STATE_DIR:-${state_dir:+$state_dir/qkit/state}}

while [ $# -gt 0 ]; do
  case "$1" in
    --hook) hook=1 ;;
    --force) force=1 ;;
    --target | --from)
      if [ $# -lt 2 ] || [ -z "$2" ]; then usage "$1 needs a value"; fi
      if [ "$1" = --target ]; then target=$2; else from=$2; fi
      shift
      ;;
    --then)
      shift
      if [ $# -eq 0 ]; then usage '--then needs the arguments of q'; fi
      then=1
      break
      ;;
    *) usage "unknown option: $1" ;;
  esac
  shift
done

# Which machine: the system first, then the processor.
u=$(uname -sm 2>/dev/null)
s=${QKIT_TEST_UNAME_S:-${u%% *}} m=${QKIT_TEST_UNAME_M:-${u##* }}
host='' host_file='' windows=0
case "$s" in
  Linux) case "$m" in x86_64 | amd64) host=linux-x64 host_file=linux-x64/q ;; esac ;;
  MINGW* | MSYS* | CYGWIN*)
    windows=1
    # Windows on arm64 runs x64 programs.
    case "$m" in x86_64 | amd64 | aarch64 | arm64) host=windows-x64 host_file=q.exe ;; esac
    ;;
esac
if [ "$then" = 1 ] && [ -n "$target" ] && [ "$target" != "$host" ]; then
  usage '--then cannot run the program of another system'
fi
if [ -z "$target" ]; then target=$host; fi
case "$target" in
  windows-x64) file=q.exe asset=q-windows-x64.exe ;;
  linux-x64) file=linux-x64/q asset=q-linux-x64 ;;
  '') file='' asset='' ;;
  *) usage "unknown target: $target" ;;
esac
out=$bin/$file

built=0
if [ "$force" = 0 ] && [ -n "$file" ] && [ -s "$out" ] && same SHA256SUMS && intact; then
  # Up to date: no network.
  if [ ! -x "$out" ]; then chmod 755 "$out" 2>/dev/null; fi
  if [ "$windows" = 1 ]; then
    for o in "${bin:?}"/.q-old.*.exe; do if [ -e "$o" ]; then rm -f "${o:?}" 2>/dev/null; fi; done
  fi
  say "already installed: $out"
elif [ "$hook" = 1 ] && { [ "${QKIT_BOOT:-}" = off ] || failed_recently; }; then
  : # an older program, if there is one, still runs below
else
  (build)
  code=$?
  if [ "$code" = 0 ]; then
    built=1 damaged=0
    say "installed: $out"
  elif [ "$hook" = 0 ]; then
    exit "$code"
  fi
fi

if [ "$damaged" = 0 ] && [ -n "$host_file" ] && [ "$target" = "$host" ] && [ -x "$out" ]; then
  if [ "$windows" = 0 ] || [ "$built" = 1 ]; then add_path; fi
  if [ "$then" = 1 ]; then exec "$out" "$@"; fi
fi
exit 0
