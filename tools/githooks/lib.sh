# lib.sh - shared part of the git hooks in this folder (sourced, not run).
# Turn the hooks on once per clone:  git config core.hooksPath tools/githooks
# The hooks FAIL CLOSED: no Python 3.8+ or no word list means the commit or push is refused.
# The word list stays outside the repository; its path is in AI_SKILLS_TERMS (optional allow list: AI_SKILLS_ALLOW).
# Output of the scanner names terms only as term#<n>; never copy a matched word into a message.

ai_skills_fail() {
    printf 'ai-skills %s: %s\n' "$hook_name" "$1" >&2
    exit 1
}

ai_skills_find_python() {
    for candidate in python3 python; do
        found=$(command -v "$candidate" 2>/dev/null) || continue
        case "$found" in *WindowsApps*) continue ;; esac   # Windows store alias, not a real Python
        if "$candidate" -c 'import sys; sys.exit(0 if sys.version_info >= (3, 8) else 1)' >/dev/null 2>&1; then
            printf '%s' "$candidate"
            return 0
        fi
    done
    if command -v py >/dev/null 2>&1 && py -3 -c 'import sys; sys.exit(0 if sys.version_info >= (3, 8) else 1)' >/dev/null 2>&1; then
        printf '%s' "py -3"
        return 0
    fi
    return 1
}

ai_skills_root=$(git rev-parse --show-toplevel 2>/dev/null) || ai_skills_fail "not inside a git repository; refused"
ai_skills_py=$(ai_skills_find_python) || ai_skills_fail "no Python 3.8 or newer found; refused"
[ -n "${AI_SKILLS_TERMS:-}" ] || ai_skills_fail "AI_SKILLS_TERMS is not set (path of the private word list, kept outside the repository); ask the repository owner; refused"
[ -f "$AI_SKILLS_TERMS" ] || ai_skills_fail "AI_SKILLS_TERMS does not point to a readable file; refused"
if [ -n "${AI_SKILLS_ALLOW:-}" ] && [ ! -f "$AI_SKILLS_ALLOW" ]; then
    ai_skills_fail "AI_SKILLS_ALLOW does not point to a readable file; refused"
fi

# ai_skills_scan <scan_terms.py arguments ...>: run the scanner with the word list (and the allow list, if set).
ai_skills_scan() {
    # $ai_skills_py may be "py -3": split on purpose.
    # shellcheck disable=SC2086
    $ai_skills_py -I -B "$ai_skills_root/tools/scan_terms.py" "$@" --terms "$AI_SKILLS_TERMS"
}
