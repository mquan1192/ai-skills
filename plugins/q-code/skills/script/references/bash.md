# Bash scripts

Traps that make a shell script look right and fail later. The 7 points of the contract still apply. If `shellcheck` is installed, run it; do not install it unasked. Data to parse (JSON, CSV with quotes) or more than about 100 lines: use the project's own language instead.

## Start of the file

```bash
#!/usr/bin/env bash
set -euo pipefail
```

- `-e` stops at the first command that fails, `-u` at an unset variable, `pipefail` makes a pipeline fail when any part of it fails.
- `-e` is off inside `if`, `while`, `!`, and before `&&` or `||`, also for every command of a function called there. Check such a call by its own exit code.
- `(( n++ ))` returns 1 when `n` was 0, so `-e` stops the script: write `n=$((n + 1))`.
- `grep` with no match returns 1. When "no match" is fine: `count=$(grep -c x file || true)`.
- With `pipefail`, `cmd | head -1` can fail because `head` closes the pipe early.
- Save the file with LF line ends (`*.sh text eol=lf` in `.gitattributes`); CRLF breaks the first line.
- macOS has Bash 3.2: no `mapfile`, no `declare -A`, and `"${empty[@]}"` fails under `-u`. BSD `sed -i`, `date`, `readlink` take other options than GNU.

## Exit codes

```bash
load() {
  local text
  text=$(cat "$1")     # local text=$(cat "$1") would hide the failure
  printf '%s\n' "$text"
}
```

Script contract: 0 = pass, 1 = check failed, 2 = the command or input cannot be used. Many tools use 1 or 2 with their own meaning, so set your own code:

```bash
[[ $# -ge 1 ]] || { echo "usage: check.sh FOLDER. Fix: name one folder" >&2; exit 2; }
[[ -d $1 ]] || { echo "no folder $1. Fix: check the path" >&2; exit 2; }
```

## Quotes and file names

- Always `"$var"` and `"$@"`: a name with a space, `*` or a leading `-` breaks the rest. Put `--` before file names: `rm -- "$f"`.
- Build a command in an array, not in a string: `args=(--out "$out"); tool "${args[@]}"`. No `eval` on input.
- Walk files with zero bytes between the names, never `for f in $(ls)`. The loop reads from `< <(…)`, not from a pipe, so that variables set in it survive:

```bash
count=0
while IFS= read -r -d '' f; do
  count=$((count + 1))
done < <(find "$dir" -type f -name '*.txt' -print0)
echo "$count file(s)"
```

A failure of `find` in `< <(…)` is not seen by `-e`: check first that the folder exists.

## Temporary files and deletion

```bash
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
```

- `rm -rf "$dir/"` with an empty `dir` is `rm -rf /`. Write `rm -rf -- "${dir:?}/cache"`: an empty or unset `dir` stops the script.
- A command that deletes or writes stays a dry run until `--apply`: print the list first.

## Vietnamese and Japanese text

- Read and write UTF-8 and say so. Convert older files on purpose: `iconv -f SHIFT_JIS -t UTF-8 in.txt > out.txt` (`CP932` for files from Windows).
- `${#s}`, `cut -c`, `sort` and `[a-z]` depend on the locale. For the same result on every machine: `LC_ALL=C sort`; in `LC_ALL=C`, lengths are bytes.
- One accented name can be stored in two forms (composed, decomposed), typically between macOS and other systems: compare after normalising both.

## A script that can run again

- Look at the state before you write: `mkdir -p`, `ln -sfn`, `grep -qxF "$line" "$file" || printf '%s\n' "$line" >> "$file"`.
- Write to a temporary file in the same folder, then rename. A run that stops half-way leaves the old file whole:

```bash
new=$(mktemp "$out.XXXXXX")
make_report > "$new"
mv -- "$new" "$out"
```

`mktemp` creates the file with mode 600: `chmod` it when others read it.

- Run it twice: the second run changes nothing and exits 0.

Run on Linux with Bash 5.2: the examples above, with `echo` in place of `rm`. Not run: the `rm` commands themselves and everything about macOS.
