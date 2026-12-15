"""kb_route.py - UserPromptSubmit hook: "is this a project question?" check, without a model call.

Match -> one line for the model only, at most once per session:
  [KB] This looks like a project question (scope <scope>): look it up with /q-kb:search (folder install: /kb-search) first and cite the source.
Signals come from kb.config.json only (nothing project-specific is built in): project scope names and their
path segments, issue_id_patterns, hooks.route_keywords, hooks.route_id_patterns. Words match as whole words.
Prompts starting with "/" (commands) and short prompts stay silent. The prompt is read in memory only;
it is never stored or logged. Language: the configured one, or the language of the prompt when "auto".
Usage: run-hook.sh kb_route.py [--root <dir>]   (stdin: hook JSON)
"""
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import kb_common as kc  # noqa: E402

SKIP_SEGMENTS = ("shared", "rules", "common")


def word_in(word, text):
    return re.search(r"(?<![\w-])" + re.escape(word) + r"(?![\w-])", text) is not None


def scope_words(root, cfg):
    """{scope: set of lower-case words naming it}: the <project>/<part> folders below kb_root, then the
    project_scopes keys of kb.config.json and their KB path segments."""
    kb_root = str(cfg.get("kb_root") or "kb").strip("/").lower()
    out = {}
    kb_dir = os.path.join(root, kb_root)
    for project in (sorted(os.listdir(kb_dir)) if os.path.isdir(kb_dir) else []):
        pdir = os.path.join(kb_dir, project)
        if not os.path.isdir(pdir) or project.startswith("."):
            continue
        for part in sorted(os.listdir(pdir)):
            if os.path.isdir(os.path.join(pdir, part)) and part.lower() not in SKIP_SEGMENTS:
                words = set(w for w in (project.lower(), part.lower()) if len(w) >= 3)
                if words:
                    out["%s/%s" % (project, part)] = words
    for scope, prefixes in kc.project_scopes(cfg).items():
        words = set(w for w in re.split(r"[/\\]", scope.lower()) if len(w) >= 3)
        for prefix in prefixes:
            segs = [x for x in str(prefix).lower().strip("/").split("/") if x and x != kb_root]
            words.update(x for x in segs if len(x) >= 3 and x not in SKIP_SEGMENTS)
        out[scope] = words
    return out


def match(prompt, root, cfg, hcfg):
    """(codes, best scope or None)."""
    prompt = prompt[:kc.MAX_MATCH_TEXT]
    text = prompt.lower()
    codes, best, best_hits = [], None, 0
    for scope, words in sorted(scope_words(root, cfg).items()):
        hits = sum(1 for w in words if word_in(w, text))
        if hits > best_hits:
            best, best_hits = scope, hits
    if best:
        codes.append("SCOPE_NAME")
    if any(p.search(prompt) for p in kc.compile_patterns(cfg.get("issue_id_patterns"))):
        codes.append("ISSUE_ID")
    if any(p.search(prompt) for p in kc.compile_patterns(hcfg["route_id_patterns"])):
        codes.append("DOC_ID")
    words = [w.lower() for w in kc.str_list(hcfg["route_keywords"]) if w.strip()]
    if any(word_in(w, text) for w in words):
        codes.append("KEYWORD")
    return codes, best


def main(argv):
    root = kc.project_root(argv)
    data = kc.read_stdin()
    cfg = kc.load(root)
    if cfg is None:
        return
    hcfg = kc.hooks_cfg(cfg)
    if hcfg["mode"] == "off" or hcfg["route"] is False:
        return
    prompt = data.get("prompt") if isinstance(data.get("prompt"), str) else ""
    stripped = prompt.strip()
    if len(stripped) < int(hcfg["route_min_chars"]) or stripped.startswith("/"):
        return
    codes, guessed = match(stripped, root, cfg, hcfg)
    if not codes:
        return
    if not kc.first_time(root, data.get("session_id"), "route"):
        return
    scope = kc.saved_scope(root) or guessed or cfg.get("default_scope") or "all"
    line = kc.strings(cfg, stripped).t("kb.route.hint", scope=scope)
    kc.emit(root, hcfg, "UserPromptSubmit", "kb_route", model_line=line, codes=codes)


if __name__ == "__main__":
    kc.run_main(main)
