#!/usr/bin/env python3
"""Check the optional local embedding model (for example multilingual-e5-small) of one project. Read-only.

Usage: python -I -B model_check.py [--root PROJECT_DIR] [--json]

Reads PROJECT_DIR/.qkb/config.json (key "embedding": backend, model) and looks at PROJECT_DIR/.qkb/models/<model>/.
Prints ONE line and exits:
  OFF      embedding.backend is "none" (default)            -> exit 0, keyword search only
  ABSENT   backend is on but the model folder is missing     -> exit 0, keyword search only (fallback)
  READY    folder, files, sha256 of MODEL.txt and runtime OK -> exit 0, model search can be used
  BROKEN   folder exists but something is wrong              -> exit 1, keyword search only (fallback)
It never loads the model, never downloads anything and never opens the network. Python standard library only.
"""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import re
import sys
from pathlib import Path

NAMES = ("OFF", "ABSENT", "READY", "BROKEN")


def _sha256(path):
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def _linked(path):
    return path.is_symlink() or (hasattr(path, "is_junction") and path.is_junction())


def _recorded(record):
    out = {}
    for line in record.read_text(encoding="utf-8", errors="replace").splitlines():
        m = re.match(r"^\s*(\S+)\s+sha256\s+([0-9a-fA-F]{64})\s*$", line)
        if m:
            out[m.group(1).replace("\\", "/")] = m.group(2).lower()
    return out


def check(root):
    """Return (state, reason) for the project at root."""
    root = Path(root)
    cfg_file = root / ".qkb" / "config.json"
    emb = {}
    if cfg_file.is_file():
        try:
            data = json.loads(cfg_file.read_text(encoding="utf-8-sig"))
            emb = data.get("embedding") or {}
        except (ValueError, OSError, AttributeError):
            return "BROKEN", ".qkb/config.json cannot be read"
        if not isinstance(emb, dict):
            return "BROKEN", "embedding in .qkb/config.json is not an object"
    backend, name = emb.get("backend", "none"), emb.get("model", "")
    if backend == "none":
        return "OFF", 'embedding.backend is "none"'
    if backend != "onnx-local":
        return "BROKEN", "unknown embedding.backend %r (use none or onnx-local)" % (backend,)
    if not isinstance(name, str) or not name or "/" in name or "\\" in name or name in (".", ".."):
        return "BROKEN", "embedding.model must name a folder under .qkb/models/"
    folder = root / ".qkb" / "models" / name
    if not folder.is_dir():
        return "ABSENT", ".qkb/models/%s not found" % name
    if _linked(folder):
        return "BROKEN", "model folder is a symlink or junction"
    model = folder / "onnx" / "model.onnx"
    if not model.is_file():
        model = folder / "model.onnx"
    tokenizer = folder / "tokenizer.json"
    if not model.is_file() or not tokenizer.is_file():
        return "BROKEN", "model files missing (onnx/model.onnx and tokenizer.json)"
    if _linked(model) or _linked(tokenizer):
        return "BROKEN", "model file is a symlink or junction"
    record = folder / "MODEL.txt"
    if not record.is_file():
        return "BROKEN", "MODEL.txt missing (sha256 record)"
    recorded = _recorded(record)
    for path in (model, tokenizer):
        rel = path.relative_to(folder).as_posix()
        if rel not in recorded:
            return "BROKEN", "MODEL.txt has no sha256 for " + rel
        if _sha256(path) != recorded[rel]:
            return "BROKEN", "sha256 mismatch for " + rel
    missing = [m for m in ("onnxruntime", "numpy") if importlib.util.find_spec(m) is None]
    if missing:
        return "BROKEN", "python package missing: " + ", ".join(missing)
    return "READY", "model files and sha256 match"


def line(state, reason):
    tail = "model search can be used" if state == "READY" else "keyword search is used"
    return "kb-model: %s - %s - %s" % (state, reason, tail)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--root", default=".", help="project folder that holds .qkb/ (default: current folder)")
    ap.add_argument("--json", action="store_true", help="print one JSON object instead of the line")
    args = ap.parse_args(argv)
    state, reason = check(args.root)
    if args.json:
        print(json.dumps({"state": state, "reason": reason}))
    else:
        print(line(state, reason))
    return 1 if state == "BROKEN" else 0


if __name__ == "__main__":
    sys.exit(main())
