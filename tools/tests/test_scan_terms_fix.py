"""scan_terms.py 1.2: UTF-16 and binary content, term list inside the repository, tags pushed under another
name, full-width letters, masked git errors, type changes, and the built-in forms of layer 3."""
import os
import unittest

from helpers import temp_dir, write
from gitrepo import GIT, commit_file, git_ok, new_repo, run_scan

WORD = "orderzeta"


def write_bytes(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as handle:
        handle.write(data)


def staged(repo, terms, *extra):
    return run_scan("--git-staged", repo, "--terms", terms, *extra, cwd=repo)


@unittest.skipUnless(GIT, "git not found")
class Content(unittest.TestCase):
    def test_utf16_file_with_bom_is_scanned(self):
        repo, terms = new_repo(self)
        write_bytes(os.path.join(repo, "notes.txt"), "plain\r\nthe orderzeta list\r\n".encode("utf-16"))
        git_ok(repo, "add", "notes.txt")
        code, out = staged(repo, terms)
        self.assertEqual(code, 1, out)
        self.assertIn("notes.txt:2: term#1", out)
        self.assertNotIn(WORD, out.lower())

    def test_utf16_file_without_bom_is_scanned(self):
        repo, terms = new_repo(self)
        write_bytes(os.path.join(repo, "out.log"), "plain\nthe orderzeta list\n".encode("utf-16-le"))
        git_ok(repo, "add", "out.log")
        code, out = staged(repo, terms)
        self.assertEqual(code, 1, out)
        self.assertIn("out.log:2: term#1", out)

    def test_binary_file_is_scanned_as_bytes_and_listed(self):
        repo, terms = new_repo(self)
        data = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR" + b"\x00" * 40 + b"tEXtComment\x00made by orderzeta" + b"\x00\x01"
        write_bytes(os.path.join(repo, "logo.png"), data)
        git_ok(repo, "add", "logo.png")
        code, out = staged(repo, terms)
        self.assertEqual(code, 1, out)
        self.assertIn("logo.png:0: term#1", out)
        self.assertIn("binary: logo.png: raw bytes scanned", out)
        self.assertIn("1 binary", out)
        self.assertNotIn(WORD, out.lower())

    def test_clean_binary_file_is_listed_but_passes(self):
        repo, terms = new_repo(self)
        write_bytes(os.path.join(repo, "data.bin"), bytes(range(256)) * 4)
        git_ok(repo, "add", "data.bin")
        code, out = staged(repo, terms)
        self.assertEqual(code, 0, out)
        self.assertIn("binary: data.bin", out)

    def test_full_width_letters_are_found(self):
        repo, terms = new_repo(self)
        wide = "".join(chr(0xFF21 + ord(c) - ord("A")) for c in "ORDERZETA")
        write(os.path.join(repo, "a.md"), "made by %s team\n" % wide)
        git_ok(repo, "add", "a.md")
        code, out = staged(repo, terms)
        self.assertEqual(code, 1, out)
        self.assertIn("a.md:1: term#1", out)

    def test_type_change_from_link_to_file_is_scanned(self):
        repo, terms = new_repo(self)
        link_target = run_git_input(repo, ["hash-object", "-w", "--stdin"], b"elsewhere.md")
        git_ok(repo, "update-index", "--add", "--cacheinfo", "120000,%s,link.md" % link_target.strip())
        git_ok(repo, "commit", "-q", "--no-verify", "-m", "add link")
        # stage a regular file in place of the link (plumbing: works also where git keeps links as links)
        blob = run_git_input(repo, ["hash-object", "-w", "--stdin"], b"now a file with orderzeta\n")
        git_ok(repo, "update-index", "--cacheinfo", "100644,%s,link.md" % blob.strip())
        status = git_ok(repo, "diff", "--cached", "--name-status")
        self.assertTrue(status.startswith("T"), status)
        code, out = staged(repo, terms)
        self.assertEqual(code, 1, out)
        self.assertIn("link.md:1: term#1", out)


def run_git_input(repo, args, data):
    import subprocess
    from gitrepo import git_env
    proc = subprocess.run([GIT, "-C", repo] + args, input=data, env=git_env(),
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if proc.returncode != 0:
        raise AssertionError("test setup: git %s failed" % " ".join(args))
    return proc.stdout.decode("ascii")


@unittest.skipUnless(GIT, "git not found")
class GitModes(unittest.TestCase):
    def test_term_list_inside_the_repository_is_refused(self):
        repo, _terms = new_repo(self)
        commit_file(repo, "a.md", "plain\n")
        inside = os.path.join(repo, "words.local.txt")
        write(inside, "orderzeta\n")
        git_ok(repo, "add", "words.local.txt")
        code, out = staged(repo, inside)
        self.assertEqual(code, 2, out)
        self.assertIn("term list is inside the repository", out)
        code, out = run_scan("--git", repo, "--terms", inside, cwd=repo)
        self.assertEqual(code, 2, out)
        self.assertNotIn(WORD, out.lower())

    def test_tag_pushed_under_another_name_is_scanned(self):
        repo, terms = new_repo(self)
        commit_file(repo, "a.md", "plain\n")
        git_ok(repo, "tag", "-a", "mytag", "-m", "build for orderzeta")
        tag = git_ok(repo, "rev-parse", "mytag").strip()
        code, out = run_scan("--git", repo, "--terms", terms, "--rev=" + tag, "--ref=refs/tags/v2.0.0", cwd=repo)
        self.assertEqual(code, 1, out)
        self.assertRegex(out, r"tag [0-9a-f]{12} message:\d+: term#1")
        self.assertIn("1 tags", out)

    def test_git_error_text_is_masked(self):
        repo, terms = new_repo(self)
        commit_file(repo, "a.md", "plain\n")
        code, out = run_scan("--git", repo, "--terms", terms, "--rev=orderzeta-branch", cwd=repo)
        self.assertEqual(code, 2, out)
        self.assertIn("failed", out)
        self.assertNotIn(WORD, out.lower())


class BuiltInForms(unittest.TestCase):
    """Layer 3 forms. Samples are built from pieces so that this file itself holds none of them."""

    def scan_text(self, text):
        folder = temp_dir(self)
        terms = os.path.join(folder, "terms.txt")
        write(terms, "orderzeta\n")
        write(os.path.join(folder, "tree", "a.md"), text + "\n")
        return run_scan(os.path.join(folder, "tree"), "--terms", terms)

    def assertLabel(self, text, label):
        code, out = self.scan_text(text)
        self.assertEqual(code, 1, out)
        self.assertIn("a.md:1: " + label, out)

    def assertClean(self, text):
        code, out = self.scan_text(text)
        self.assertEqual(code, 0, out)

    def test_private_ip(self):
        for first in ("10.", "172." + "16.", "172." + "31.", "192." + "168."):
            rest = "4.5" if first.count(".") == 2 else "3.4.5"
            self.assertLabel("server at " + first + rest + " port 80", "<private-ip>")

    def test_public_ip_and_version_numbers_are_not_private(self):
        self.assertClean("server at " + "8.8." + "4.4")
        self.assertClean("build " + "10.0." + "19041.6456")
        self.assertClean("range " + "172.32." + "1.1")

    def test_unc_path(self):
        self.assertLabel("copy to " + "\\" * 2 + "filesrv" + "\\" + "shared" + "\\x.txt", "<unc-path>")

    def test_internal_host(self):
        for suffix in (".local", ".lan", ".internal"):
            self.assertLabel("open http://build01" + suffix + "/", "<internal-host>")

    def test_file_names_and_code_are_not_internal_hosts(self):
        self.assertClean("copy words" + ".local.txt and settings" + ".local.json")
        self.assertClean("store = threading" + ".local()")

    def test_secret_forms(self):
        samples = [
            "AKIA" + "ABCDEFGHIJKLMNOP",
            "ghp_" + "a1" * 18,
            "xoxb-" + "1234567890-abcdef",
            "sk-" + "ant-" + "x9" * 12,
            "-----BEGIN " + "RSA PRIVATE KEY-----",
            "eyJ" + "hbGciOiJIUzI1" + ".eyJ" + "zdWIiOiIxMjM0" + "." + "abcdefghijkl",
        ]
        for sample in samples:
            self.assertLabel("token " + sample, "<secret>")

    def test_ordinary_words_are_not_secrets(self):
        self.assertClean("risk-" + "assessment-of-the-new-release-plan")
        self.assertClean("task" + "-sk-" + "list")


class Utf16Bom(unittest.TestCase):
    def test_utf16_file_with_a_bom_and_no_zero_byte_is_decoded(self):
        import shutil, subprocess, sys, tempfile
        import helpers
        SCAN = os.path.join(helpers.TOOLS, "scan_terms.py")
        # every UTF-16 code unit of these characters has two non-zero bytes, and there is no line break
        folder = tempfile.mkdtemp(prefix="bom-")
        self.addCleanup(shutil.rmtree, folder, True)
        terms = os.path.join(folder, "terms.txt")
        with open(terms, "w", encoding="utf-8") as handle:
            handle.write("\u691c\u7d22\u8a9e\n")
        scan = os.path.join(folder, "scan")
        os.makedirs(scan)
        data = "\u65e5\u672c\u691c\u7d22\u8a9e\u6587".encode("utf-16")
        self.assertNotIn(b"\x00", data)
        with open(os.path.join(scan, "note.txt"), "wb") as handle:
            handle.write(data)
        proc = subprocess.run([sys.executable, "-I", "-B", SCAN, scan, "--terms", terms],
                              stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        out = proc.stdout.decode("utf-8", "replace")
        self.assertEqual(proc.returncode, 1, out)
        self.assertIn("note.txt:1: term#1", out)


class FolderSkipsGitData(unittest.TestCase):
    def test_git_folder_is_not_scanned_in_folder_mode(self):
        root = temp_dir(self)
        terms = os.path.join(root, "terms.txt")
        write(terms, WORD + "\n")
        target = os.path.join(root, "repo")
        write(os.path.join(target, "README.md"), "clean\n")
        write(os.path.join(target, ".git", "config"), "[user]\n\tname = " + WORD + "\n")
        code, out = run_scan(target, "--terms", terms)
        self.assertEqual(code, 0, out)
        write(os.path.join(target, "notes", "a.txt"), "the " + WORD + "\n")
        code, out = run_scan(target, "--terms", terms)
        self.assertEqual(code, 1, out)
        self.assertNotIn(WORD, out.lower())

    def test_git_file_of_a_worktree_is_not_scanned(self):
        root = temp_dir(self)
        terms = os.path.join(root, "terms.txt")
        write(terms, WORD + "\n")
        target = os.path.join(root, "repo")
        write(os.path.join(target, "README.md"), "clean\n")
        write(os.path.join(target, ".git"), "gitdir: /" + WORD + "/repo/.git/worktrees/repo\n")
        code, out = run_scan(target, "--terms", terms)
        self.assertEqual(code, 0, out)


@unittest.skipUnless(GIT, "git not found")
class FolderSkipsIgnoredBuild(unittest.TestCase):
    """A cargo build folder is left out only when git ignores it and tracks nothing in it."""

    def setUp(self):
        self.repo, self.terms = new_repo(self)
        write(os.path.join(self.repo, "rust", "target", "CACHEDIR.TAG"), "Signature: 8a477f597d28d172789f06886806bc55\n")
        write(os.path.join(self.repo, "rust", "target", ".rustc_info.json"), "{}\n")
        write(os.path.join(self.repo, "rust", "target", "debug", "out.txt"), "the " + WORD + "\n")

    def scan(self):
        return run_scan(self.repo, "--terms", self.terms)

    def ignore(self):
        write(os.path.join(self.repo, ".gitignore"), "rust/target/\n")

    def test_ignored_build_folder_is_left_out_and_counted(self):
        self.ignore()
        code, out = self.scan()
        self.assertEqual(code, 0, out)
        self.assertIn("1 skipped build folder(s)", out)

    def test_not_ignored_build_folder_is_scanned(self):
        code, out = self.scan()
        self.assertEqual(code, 1, out)

    def test_build_folder_with_a_tracked_file_is_scanned(self):
        self.ignore()
        git_ok(self.repo, "add", "-f", "rust/target/debug/out.txt")
        code, out = self.scan()
        self.assertEqual(code, 1, out)

    def test_other_ignored_folder_is_scanned(self):
        write(os.path.join(self.repo, ".gitignore"), "rust/target/\nnotes/\n")
        write(os.path.join(self.repo, "notes", "a.txt"), "the " + WORD + "\n")
        code, out = self.scan()
        self.assertEqual(code, 1, out)
        self.assertIn("notes/a.txt:1", out)

    def test_other_files_beside_the_build_folder_are_scanned(self):
        self.ignore()
        write(os.path.join(self.repo, "rust", "a.txt"), "the " + WORD + "\n")
        code, out = self.scan()
        self.assertEqual(code, 1, out)


if __name__ == "__main__":
    unittest.main()
