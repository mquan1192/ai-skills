# lib.sh - shared part of the git hooks in this folder (sourced, not run).
# Turn the hooks on once per clone:  git config core.hooksPath tools/githooks
# The hooks FAIL CLOSED: no cargo, a build that fails or no word list means the commit or push is refused.
# The work is in `qdev githook <name>` (rust/crates/qdev). cargo builds it from this clone when its source changed,
# so a hook never runs an older check than the one in the tree.
# The word list stays outside the repository; its path is in AI_SKILLS_TERMS (optional allow list: AI_SKILLS_ALLOW).

# ai_skills_hook <name> <arguments git gives ...>
ai_skills_hook() {
    ai_skills_name=$1
    ai_skills_root=$(git rev-parse --show-toplevel 2>/dev/null) || {
        printf 'ai-skills %s: not inside a git repository; refused\n' "$ai_skills_name" >&2
        exit 1
    }
    command -v cargo >/dev/null 2>&1 || {
        printf 'ai-skills %s: cargo not found (install Rust, see docs/maintainers/WORKFLOW.md); refused\n' "$ai_skills_name" >&2
        exit 1
    }
    exec cargo run --quiet --locked --release --manifest-path "$ai_skills_root/rust/Cargo.toml" -p qdev --bin qdev -- githook "$@"
}
