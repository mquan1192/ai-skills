#!/usr/bin/env python3
"""kb_scope.py - remember the KB search scope on this machine (.qkb/local/scope.json; not shared, not part of the KB).
/q-kb:search (folder install: /kb-search) and the kb_route hook read the saved scope.

Usage (project root; installed as .qkb/engine/scripts/kb_scope.py):
  python .qkb/engine/scripts/kb_scope.py set <scope | all>
  python .qkb/engine/scripts/kb_scope.py get
  python .qkb/engine/scripts/kb_scope.py clear
  [--root <dir>]
A scope is a key of project_scopes in kb.config.json, a <project> or <project>/<part> folder below kb_root, or all.
Exit code: 0 done, 2 bad use or unknown scope.
"""
import os
import sys
import time

sys.dont_write_bytecode = True
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "hooks"))
import kb_common as kc  # noqa: E402


def valid_scopes(root, cfg):
    names = set(kc.project_scopes(cfg)) | {"all"}
    kb_root = os.path.join(root, str(cfg.get("kb_root") or "kb"))
    if os.path.isdir(kb_root):
        for p in os.listdir(kb_root):
            if os.path.isdir(os.path.join(kb_root, p)):
                names.add(p)
                for x in os.listdir(os.path.join(kb_root, p)):
                    if os.path.isdir(os.path.join(kb_root, p, x)):
                        names.add(p + "/" + x)
    return sorted(names)


def main(argv):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
        sys.stderr.reconfigure(encoding="utf-8", errors="replace")
    args = [a for i, a in enumerate(argv) if a != "--root" and (i == 0 or argv[i - 1] != "--root")]
    root = kc.project_root(argv)
    cfg = kc.load(root)
    s = kc.strings(cfg or {})
    if not args or args[0] not in ("set", "get", "clear") or (args[0] == "set" and len(args) != 2):
        print(s.t("kb.scope.usage"), file=sys.stderr)
        return 2
    if cfg is None:
        print(s.t("kb.scope.no_index"), file=sys.stderr)
        return 2
    path = kc.state_path(root, "scope.json")
    default = cfg.get("default_scope") or "all"
    if args[0] == "get":
        saved = kc.saved_scope(root)
        origin = s.t("kb.scope.origin_saved") if saved else s.t("kb.scope.origin_default")
        print(s.t("kb.scope.current", scope=saved or default, origin=origin))
        return 0
    if args[0] == "clear":
        if path and os.path.isfile(path) and not os.path.islink(path):
            os.remove(path)
        print(s.t("kb.scope.cleared", scope=default))
        return 0
    scope = args[1].strip().strip("/")
    allowed = valid_scopes(root, cfg)
    if scope not in allowed:
        print(s.t("kb.scope.unknown", scope=scope, choices=", ".join(allowed)), file=sys.stderr)
        return 2
    if not kc.write_json(path, {"scope": scope, "set_at": time.strftime("%Y-%m-%dT%H:%M:%S", time.localtime())}):
        print(s.t("kb.scope.write_failed"), file=sys.stderr)
        return 1
    print(s.t("kb.scope.saved", scope=scope))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
