#!/usr/bin/env python3
"""Cài / gỡ gói thiết kế giao diện web (webdesign skill bundle: skill q-webdesign).

Hai nơi cài:
  --target <thư mục dự án>   skill dự án: <dự án>/.claude/skills/q-webdesign/ (bản ghi trong <dự án>/.webdesign/)
  --personal                 skill cá nhân: <CLAUDE_CONFIG_DIR hoặc ~/.claude>/skills/q-webdesign/

Mặc định chỉ chạy thử (in kế hoạch). Ghi thật cần --apply (thêm --yes khi không có bàn phím).
Chỉ ghi bên trong thư mục gốc đã chọn. Không sửa CLAUDE.md, settings.json hay cấu hình Claude nào.
Đã có skill q-webdesign khác bản của gói (ví dụ cài tay, hay cài bằng bộ cài 1.2.0 cũ): báo từng file khác
bao nhiêu dòng, giữ nguyên; --adopt sao lưu rồi thay.
Nâng cấp: file do bản cũ của gói cài mà bản này không còn được xóa nếu chưa ai sửa (có sao lưu); đã sửa thì giữ và báo.
Lệnh gọi Python của máy (python / python3 / py -3, hoặc --python) được ghi vào các lệnh chạy script trong SKILL.md
và references/*.md của skill; máy có `python` chạy được thì file cài giống bản trong gói từng byte.
Chỉ dùng thư viện chuẩn của Python (3.8+).

Ví dụ:
  python install.py --target <thư mục dự án>                 # chạy thử
  python install.py --target <thư mục dự án> --apply         # cài
  python install.py --personal --apply                       # cài cho mọi dự án của bạn trên máy này
  python install.py --target <thư mục dự án> --uninstall --apply
"""
from __future__ import annotations

import argparse
import difflib
import hashlib
import json
import os
import shutil
import sys
import time
from pathlib import Path

BUNDLE = Path(__file__).resolve().parent
sys.path.insert(0, str(BUNDLE / "tools"))
import pylauncher  # noqa: E402

MIN_PYTHON = (3, 8)
LAUNCHER = "python"     # lệnh gọi Python của máy này; pick_launcher() đặt một lần mỗi lần chạy
NAME = "webdesign-skill-bundle"
SKILL = "q-webdesign"
HOME = ".webdesign"
RECORD = HOME + "/install-record.json"
COMPONENTS = ("skills", "docs")
DOCS = ("README.md", "README_VN.md", "CHANGELOG.md", "LIMITATIONS.md", "SECURITY.md", "THIRD-PARTY-NOTICES.md")
RUN_MARK = b"`python scripts/"     # cách viết lệnh chạy script trong tài liệu của skill


class InstallError(Exception):
    pass


def say(text=""):
    sys.stdout.write(text + "\n")


def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def source_bytes(src_rel):
    """Nội dung file như sẽ ghi vào đích: tài liệu .md của skill dùng lệnh Python của máy này
    (LAUNCHER == "python" → giữ nguyên từng byte)."""
    data = (BUNDLE / src_rel).read_bytes()
    if LAUNCHER != "python" and src_rel.startswith("skills/") and src_rel.endswith(".md"):
        data = data.replace(RUN_MARK, ("`%s scripts/" % LAUNCHER).encode("utf-8"))
    return data


def pick_launcher(explicit):
    """Đặt LAUNCHER = lệnh thật sự chạy được Python 3.8+ trên máy này (xem tools/pylauncher.py)."""
    global LAUNCHER
    try:
        LAUNCHER, info, tried = pylauncher.choose(MIN_PYTHON, explicit=explicit)
    except pylauncher.LauncherError as exc:
        raise InstallError("Không tìm được lệnh gọi Python 3.8+ (%s). Cài Python bản chính thức, "
                           "hoặc chỉ rõ bằng --python <lệnh hoặc đường dẫn>." % exc)
    say("Lệnh Python ghi vào hướng dẫn chạy script: %s (Python %s)%s"
        % (LAUNCHER, ".".join(str(n) for n in info["version"]),
           "; bỏ qua: " + "; ".join("`%s` %s" % t for t in tried) if tried else ""))


def load_manifest():
    """Đọc MANIFEST.json và kiểm SHA-256 từng file của gói (gói bị sửa / thiếu file → dừng)."""
    data = json.loads((BUNDLE / "MANIFEST.json").read_text(encoding="utf-8"))
    files = data.get("files", {})
    bad = [rel for rel, meta in files.items()
           if not (BUNDLE / rel).is_file() or sha256(BUNDLE / rel) != meta.get("sha256")]
    if bad:
        raise InstallError("Gói không khớp MANIFEST.json (%d file): %s" % (len(bad), ", ".join(sorted(bad)[:5])))
    return data


class Root:
    """Thư mục gốc được phép ghi và nơi đặt skill bên trong nó."""

    def __init__(self, path, skills_rel, label):
        self.path, self.skills_rel, self.label = path, skills_rel, label


def choose_root(args):
    if bool(args.target) == bool(args.personal):
        raise InstallError("Chọn đúng một nơi cài: --target <thư mục dự án> hoặc --personal.")
    if args.personal:
        path = Path(os.environ.get("CLAUDE_CONFIG_DIR") or (Path.home() / ".claude")).expanduser()
        if args.apply and not args.uninstall:
            path.mkdir(parents=True, exist_ok=True)
        root = Root(path.resolve() if path.exists() else path.absolute(), "skills", "skill cá nhân")
    else:
        path = Path(args.target).expanduser().resolve()
        if not path.is_dir():
            raise InstallError("Thư mục đích không có: " + str(path))
        root = Root(path, ".claude/skills", "skill dự án")
    p = root.path
    if p == BUNDLE or BUNDLE in p.parents:
        raise InstallError("Thư mục đích không được là gói hoặc nằm trong gói.")
    for sub in (root.skills_rel + "/" + SKILL, HOME):
        dest = p / sub
        if dest == BUNDLE or dest in BUNDLE.parents:
            raise InstallError("Gói đang nằm trong chỗ sẽ ghi (%s): giải nén gói ra chỗ khác." % dest)
    return root


def inside(root, rel):
    """Đường dẫn đích tuyệt đối, bảo đảm nằm trong root và không đi qua symlink / junction."""
    rel = str(rel).replace("\\", "/")
    if not rel or rel.startswith("/") or ":" in rel or ".." in rel.split("/"):
        raise InstallError("Đường dẫn không hợp lệ: " + rel)
    p = root.path
    for part in rel.split("/"):
        if part in ("", "."):
            continue
        p = p / part
        if p.is_symlink() or (hasattr(os.path, "isjunction") and os.path.isjunction(p)):
            raise InstallError("Không ghi qua symlink / junction: " + str(p))
    if p.exists() and os.path.commonpath([str(root.path), str(p.resolve())]) != str(root.path):
        raise InstallError("Đường dẫn ra ngoài thư mục đích: " + rel)
    return p


def plan(root, manifest, components):
    """Danh sách (nguồn trong gói, đích tương đối)."""
    rows = []
    for rel in sorted(manifest["files"]):
        if rel.startswith("skills/%s/" % SKILL) and "skills" in components:
            rows.append((rel, root.skills_rel + "/" + rel[len("skills/"):]))
        elif rel in DOCS and "docs" in components:
            rows.append((rel, HOME + "/" + rel))
    return rows


def diff_lines(a, data):
    ta = a.read_text(encoding="utf-8", errors="replace").splitlines()
    tb = data.decode("utf-8", errors="replace").splitlines()
    return sum(1 for l in difflib.unified_diff(ta, tb, lineterm="", n=0)
               if l[:1] in "+-" and not l.startswith(("+++", "---")))


def read_record(root):
    path = root.path / RECORD
    if path.is_file():
        return json.loads(path.read_text(encoding="utf-8"))
    return {"bundle": NAME, "files": {}, "backups": {}, "created_dirs": []}


def save_record(root, record):
    """Ghi bản ghi (file tạm rồi thay, để không còn bản ghi viết dở)."""
    rec = inside(root, RECORD)
    rec.parent.mkdir(parents=True, exist_ok=True)
    tmp = rec.with_name(rec.name + ".tmp")
    tmp.write_text(json.dumps(record, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    os.replace(str(tmp), str(rec))


def missing_dirs(root, folder):
    out = []
    while folder != root.path and not folder.exists():
        out.append(folder.relative_to(root.path).as_posix())
        folder = folder.parent
    return out


def add_dirs(record, dirs):
    record["created_dirs"] = sorted(set(record.get("created_dirs", [])) | set(dirs))


def component_of(root, dest_rel):
    if dest_rel.startswith(root.skills_rel + "/"):
        return "skills"
    if dest_rel.startswith(HOME + "/"):
        return "docs"
    return None


def stale_files(root, record, rows, components):
    planned = {r[1] for r in rows}
    stale, kept = [], []
    for rel, digest in sorted(record.get("files", {}).items()):
        if rel in planned or component_of(root, rel) not in components or rel in record.get("backups", {}):
            continue
        f = root.path / rel
        if f.is_file():
            (stale if sha256(f) == digest else kept).append(rel)
    return stale, kept


def prune_empty(root, folder):
    stop = {root.path, root.path / ".claude", root.path / root.skills_rel, root.path / HOME}
    while folder not in stop and folder.is_dir() and not any(folder.iterdir()):
        folder.rmdir()
        folder = folder.parent


def backup(root, record, stamp, dest_rel):
    src = inside(root, dest_rel)
    bak_rel = HOME + "/backup/%s/%s" % (stamp, dest_rel)
    bak = inside(root, bak_rel)
    add_dirs(record, missing_dirs(root, bak.parent))
    bak.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, bak)
    return bak_rel


def install(args):
    root = choose_root(args)
    manifest = load_manifest()
    pick_launcher(args.python)
    components = tuple(c.strip() for c in (args.components or ",".join(COMPONENTS)).split(",") if c.strip())
    unknown = [c for c in components if c not in COMPONENTS]
    if unknown:
        raise InstallError("Thành phần không có: " + ", ".join(unknown))
    record = read_record(root)
    rows = plan(root, manifest, components)

    writes, skips, conflicts = [], [], []
    for src_rel, dest_rel in rows:
        dest = inside(root, dest_rel)
        want = sha256_bytes(source_bytes(src_rel))
        if not dest.exists():
            writes.append((src_rel, dest_rel, None))
        elif dest.is_file() and sha256(dest) == want:
            skips.append(dest_rel)
        elif dest_rel in record["files"] and dest.is_file() and sha256(dest) == record["files"][dest_rel]:
            writes.append((src_rel, dest_rel, "update"))
        elif args.adopt and dest.is_file():
            writes.append((src_rel, dest_rel, "backup"))
        else:
            conflicts.append((src_rel, dest_rel))

    old = record.get("version")
    say("Gói %s %s → %s (%s: %s/%s)%s" % (NAME, manifest.get("version", "?"), root.path, root.label, root.skills_rel,
                                           SKILL, (" — nâng cấp từ bản %s" % old) if old and old != manifest.get("version") else ""))
    say("Sẽ ghi: %d file · bỏ qua: %d · xung đột: %d" % (len(writes), len(skips), len(conflicts)))
    for _, d, how in writes:
        say("  + %s%s" % (d, {"update": " (cập nhật bản cũ của gói)", "backup": " (sao lưu rồi thay, --adopt)"}.get(how, "")))
    for d in skips:
        say("  = %s (giống bản trong gói)" % d)
    for src_rel, d in conflicts:
        dest = root.path / d
        detail = ("khác bản của gói %d dòng" % diff_lines(dest, source_bytes(src_rel))) if dest.is_file() else "không phải file"
        say("  ! %s: đã có, %s, không do gói cài → giữ nguyên (dùng --adopt để sao lưu rồi thay)" % (d, detail))
    if conflicts:
        say("  ! Đã có skill %s khác bản của gói (cài tay hoặc bộ cài cũ): xem các dòng trên trước khi --adopt." % SKILL)
    stale, stale_kept = stale_files(root, record, rows, components)
    for d in stale:
        say("  - %s (bản cũ của gói, không còn trong bản này, chưa ai sửa → xóa, có sao lưu)" % d)
    for d in stale_kept:
        say("  ! %s: bản cũ của gói, không còn trong bản này, đã sửa → giữ nguyên; xóa tay khi không dùng" % d)
    if not args.apply:
        say("Chạy thử: chưa ghi gì. Thêm --apply để cài.")
        return 0
    if conflicts and any(c[0].endswith("/SKILL.md") for c in conflicts):
        say("Chưa cài: SKILL.md đang có khác bản của gói; trộn hai bản sẽ làm skill lỗi. Dùng --adopt hoặc dời bản cũ đi.")
        return 1
    if not args.yes and not confirm("Cài %d file vào %s? [y/N] " % (len(writes), root.path)):
        say("Đã hủy.")
        return 1

    stamp = time.strftime("%Y%m%d-%H%M%S")
    record["complete"] = False
    try:
        add_dirs(record, missing_dirs(root, inside(root, RECORD).parent))
        save_record(root, record)
        for src_rel, dest_rel, how in writes:
            dest = inside(root, dest_rel)
            if how == "backup":
                record["backups"][dest_rel] = backup(root, record, stamp, dest_rel)
            elif how == "update" and dest_rel not in record["backups"]:
                backup(root, record, stamp, dest_rel)
            add_dirs(record, missing_dirs(root, dest.parent))
            record["pending"] = dest_rel
            save_record(root, record)
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(source_bytes(src_rel))
            record["files"][dest_rel] = sha256(dest)
            record.pop("pending", None)
            save_record(root, record)
        for dest_rel in stale:
            backup(root, record, stamp, dest_rel)
            dest = inside(root, dest_rel)
            record["pending"] = dest_rel
            save_record(root, record)
            dest.unlink()
            record["files"].pop(dest_rel, None)
            record.pop("pending", None)
            save_record(root, record)
            prune_empty(root, dest.parent)
        record["version"] = manifest.get("version")
        record["python"] = LAUNCHER
        record["installed_at"] = time.strftime("%Y-%m-%dT%H:%M:%S")
        record["complete"] = True
        save_record(root, record)
    except Exception as exc:
        raise InstallError("Cài dở dang (%s). Bản ghi từng bước: %s. Chạy lại với --uninstall --apply để gỡ phần đã ghi."
                           % (exc, root.path / RECORD))
    say("Đã cài. Bản ghi: %s. Mở phiên Claude Code mới rồi gõ /%s để dùng." % (root.path / RECORD, SKILL))
    return 0


def uninstall(args):
    root = choose_root(args)
    if not (root.path / RECORD).is_file():
        say("Không thấy bản ghi cài đặt (%s) → không có gì để gỡ." % (root.path / RECORD))
        return 0
    record = read_record(root)
    backups = record.get("backups", {})
    pending = record.get("pending")
    remove, keep, gone, restore = [], [], [], []
    for rel, digest in record["files"].items():
        if rel == pending:
            continue
        f = root.path / rel
        if not f.is_file():
            if rel in backups:
                gone.append(rel)
            continue
        if sha256(f) == digest:
            remove.append(rel)
            if rel in backups:
                restore.append(rel)
        else:
            keep.append(rel)
    if pending:
        if pending in backups:
            restore.append(pending)
        elif (root.path / pending).is_file():
            remove.append(pending)
    say("Gỡ %s khỏi %s" % (NAME, root.path))
    if not record.get("complete", True):
        say("Lần cài trước dừng giữa chừng → gỡ theo bản ghi từng bước.")
    say("Sẽ xóa: %d file (còn đúng như lúc cài) · giữ lại: %d file (đã sửa / đã xóa sau khi cài) · khôi phục: %d bản sao lưu"
        % (len(remove), len(keep) + len(gone), len(restore)))
    for rel in keep:
        say("  ! %s: đã sửa sau khi cài — giữ nguyên%s" % (rel, ("; bản trước khi cài: " + backups[rel]) if rel in backups else ""))
    for rel in gone:
        say("  ! %s: đã bị xóa sau khi cài — không khôi phục; bản trước khi cài: %s" % (rel, backups[rel]))
    if not args.apply:
        say("Chạy thử: chưa xóa gì. Thêm --apply để gỡ.")
        return 0
    if not args.yes and not confirm("Gỡ %d file khỏi %s? [y/N] " % (len(remove), root.path)):
        say("Đã hủy.")
        return 1
    for rel in remove:
        inside(root, rel).unlink()
        prune_empty(root, (root.path / rel).parent)
    for rel in restore:
        bak = inside(root, backups[rel])
        if bak.is_file():
            dest = inside(root, rel)
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(bak, dest)
    inside(root, RECORD).unlink()
    tmp = inside(root, RECORD + ".tmp")
    if tmp.is_file():
        tmp.unlink()
    for rel in sorted(record.get("created_dirs", []), key=lambda r: -r.count("/")):
        d = root.path / rel
        if d.is_dir() and not any(d.iterdir()):
            d.rmdir()
    d = root.path / HOME
    if d.is_dir() and not any(d.iterdir()):
        d.rmdir()
    say("Đã gỡ. Giữ nguyên %d file đã sửa / đã xóa sau khi cài; bản sao lưu (nếu có) nằm trong %s/backup/."
        % (len(keep) + len(gone), root.path / HOME))
    return 0


def confirm(prompt):
    if not sys.stdin or not sys.stdin.isatty():
        raise InstallError("Không có bàn phím để xác nhận: thêm --yes.")
    return input(prompt).strip().lower() in ("y", "yes", "c", "co", "có")


def main(argv=None):
    ap = argparse.ArgumentParser(description="Cài / gỡ skill q-webdesign (mặc định chỉ chạy thử).")
    where = ap.add_mutually_exclusive_group()
    where.add_argument("--target", help="Thư mục gốc dự án: cài vào <dự án>/.claude/skills/q-webdesign/")
    where.add_argument("--personal", action="store_true",
                       help="Cài cho riêng bạn: <CLAUDE_CONFIG_DIR hoặc ~/.claude>/skills/q-webdesign/")
    ap.add_argument("--apply", action="store_true", help="Ghi thật (không có thì chỉ in kế hoạch)")
    ap.add_argument("--yes", action="store_true", help="Không hỏi lại (cần khi chạy không có bàn phím)")
    ap.add_argument("--uninstall", action="store_true", help="Gỡ những gì gói đã cài (file đã sửa được giữ lại)")
    ap.add_argument("--components", help="skills,docs (mặc định: tất cả)")
    ap.add_argument("--python", help="Lệnh gọi Python ghi vào hướng dẫn chạy script (mặc định tự dò: python, python3, "
                                     "py -3). Ví dụ: python3, \"py -3\", đường dẫn python của venv")
    ap.add_argument("--adopt", action="store_true", help="Cho thay file đã có mà gói không nhận ra (sau khi sao lưu)")
    args = ap.parse_args(argv)
    if sys.version_info < MIN_PYTHON:
        say("Cần Python 3.8 trở lên.")
        return 2
    try:
        return uninstall(args) if args.uninstall else install(args)
    except InstallError as exc:
        say("DỪNG: " + str(exc))
        return 2


if __name__ == "__main__":
    sys.exit(main())
