"""scan_terms.py git modes (--git, --git-staged, --message), masking, allow list and receipt."""
import json
import os
import unittest

from helpers import temp_dir, write
from gitrepo import GIT, commit_file, git_ok, new_repo, run_scan

WORD = "orderzeta"


@unittest.skipUnless(GIT, "git not found")
class GitHistory(unittest.TestCase):
    def scan(self, repo, terms, *extra):
        return run_scan("--git", repo, "--terms", terms, *extra, cwd=repo)

    def assertNoWord(self, out):
        self.assertNotIn(WORD, out.lower())
        self.assertNotIn("inv42", out.lower())

    def test_clean_history_passes(self):
        repo, terms = new_repo(self)
        commit_file(repo, "orders.md", "Orders ship in two days.\n")
        code, out = self.scan(repo, terms)
        self.assertEqual(code, 0, out)
        self.assertIn("0 hit(s)", out)

    def test_word_in_a_deleted_file_of_an_old_commit(self):
        repo, terms = new_repo(self)
        commit_file(repo, "notes.md", "line one\nThe orderzeta stock list\n")
        git_ok(repo, "rm", "-q", "notes.md")
        git_ok(repo, "commit", "-q", "--no-verify", "-m", "remove notes")
        code, out = self.scan(repo, terms)
        self.assertEqual(code, 1, out)
        self.assertRegex(out, r"blob [0-9a-f]{12} notes\.md:2: term#1")
        self.assertNoWord(out)

    def test_word_in_commit_message_and_author(self):
        repo, terms = new_repo(self)
        commit_file(repo, "a.md", "plain\n", message="fix\n\nsee Orderzeta ticket",
                    extra=("--author", "Inv42 Person <someone>"))
        code, out = self.scan(repo, terms)
        self.assertEqual(code, 1, out)
        self.assertRegex(out, r"commit [0-9a-f]{12} message:3: term#1")
        self.assertRegex(out, r"commit [0-9a-f]{12} author:0: term#2 \[name\]")
        self.assertNoWord(out)

    def test_trailer_address_is_not_a_hit(self):
        repo, terms = new_repo(self)
        # The address is built here so that this file itself has no e-mail address for the privacy check.
        address = "bot" + "@" + "example.com"
        commit_file(repo, "a.md", "plain\n", message="feat: add\n\nCo-Authored-By: Bot <%s>" % address)
        code, out = self.scan(repo, terms)
        self.assertEqual(code, 0, out)

    def test_branch_tag_and_path_names_are_masked(self):
        repo, terms = new_repo(self)
        commit_file(repo, "docs/orderzeta-plan.md", "plain\n")
        git_ok(repo, "branch", "feature/orderzeta")
        git_ok(repo, "tag", "-a", "v1", "-m", "release for inv42")
        code, out = self.scan(repo, terms)
        self.assertEqual(code, 1, out)
        self.assertIn("ref refs/heads/feature/term#1:0: term#1 [name]", out)
        self.assertIn("path docs/term#1-plan.md:0: term#1 [name]", out)
        self.assertRegex(out, r"tag [0-9a-f]{12} message:\d+: term#2")
        self.assertNoWord(out)

    def test_word_inside_a_committed_zip(self):
        import io
        import zipfile
        repo, terms = new_repo(self)
        buf = io.BytesIO()
        with zipfile.ZipFile(buf, "w") as archive:
            archive.writestr("inner/readme.txt", "first\nan orderzeta line\n")
        path = os.path.join(repo, "bundle.zip")
        with open(path, "wb") as handle:
            handle.write(buf.getvalue())
        git_ok(repo, "add", "bundle.zip")
        git_ok(repo, "commit", "-q", "--no-verify", "-m", "add bundle")
        code, out = self.scan(repo, terms)
        self.assertEqual(code, 1, out)
        self.assertRegex(out, r"blob [0-9a-f]{12} bundle\.zip!inner/readme\.txt:2: term#1")

    def test_rev_range_skips_commits_already_on_a_remote(self):
        repo, terms = new_repo(self)
        commit_file(repo, "old.md", "orderzeta\n")
        git_ok(repo, "update-ref", "refs/remotes/origin/main", "HEAD")
        commit_file(repo, "new.md", "clean\n")
        head = git_ok(repo, "rev-parse", "HEAD").strip()
        code, out = self.scan(repo, terms, "--rev=" + head, "--rev=--not", "--rev=--remotes=origin",
                              "--ref=refs/heads/main")
        self.assertEqual(code, 0, out)
        self.assertIn("1 commits", out)
        code, out = self.scan(repo, terms)
        self.assertEqual(code, 1, out)

    def test_allow_list_accepts_a_known_hit(self):
        repo, terms = new_repo(self)
        commit_file(repo, "README.md", "install orderzeta\n")
        allow = os.path.join(temp_dir(self), "allow.txt")
        write(allow, "term#1\tREADME*.md\tproduct name in the install command\n")
        code, out = self.scan(repo, terms, "--allow", allow)
        self.assertEqual(code, 0, out)
        self.assertIn("1 accepted", out)
        write(allow, "term#1\tREADME*.md\n")
        code, out = self.scan(repo, terms, "--allow", allow)
        self.assertEqual(code, 2, out)

    def test_receipt_has_counts_and_no_word(self):
        repo, terms = new_repo(self)
        commit_file(repo, "a.md", "orderzeta\n")
        receipt = os.path.join(temp_dir(self), "out", "history-scan.json")
        code, out = self.scan(repo, terms, "--receipt", receipt)
        self.assertEqual(code, 1, out)
        with open(receipt, encoding="utf-8") as handle:
            text = handle.read()
        data = json.loads(text)
        self.assertEqual(data["result"], "FAIL")
        self.assertEqual(data["terms"], 2)
        self.assertEqual(data["commits"], 1)
        self.assertEqual(data["mode"], "git")
        self.assertEqual(len(data["head"]), 40)
        self.assertNotIn(WORD, text.lower())

    def test_receipt_inside_the_repository_is_refused(self):
        repo, terms = new_repo(self)
        commit_file(repo, "a.md", "plain\n")
        code, out = self.scan(repo, terms, "--receipt", os.path.join(repo, "scan.json"))
        self.assertEqual(code, 2, out)
        self.assertFalse(os.path.exists(os.path.join(repo, "scan.json")))

    def test_show_terms_prints_the_word_on_request_only(self):
        repo, terms = new_repo(self)
        commit_file(repo, "a.md", "orderzeta\n")
        code, out = self.scan(repo, terms, "--show-terms")
        self.assertEqual(code, 1, out)
        self.assertIn(WORD, out)


@unittest.skipUnless(GIT, "git not found")
class GitStagedAndMessage(unittest.TestCase):
    def test_staged_word_is_found_and_unstaged_is_not(self):
        repo, terms = new_repo(self)
        commit_file(repo, "base.md", "plain\n")
        write(os.path.join(repo, "staged.md"), "one orderzeta\n")
        write(os.path.join(repo, "loose.md"), "inv42\n")
        git_ok(repo, "add", "staged.md")
        code, out = run_scan("--git-staged", repo, "--terms", terms, cwd=repo)
        self.assertEqual(code, 1, out)
        self.assertIn("staged.md:1: term#1", out)
        self.assertNotIn("loose.md", out)
        self.assertNotIn(WORD, out.lower())

    def test_staged_scan_reads_the_index_not_the_disk(self):
        repo, terms = new_repo(self)
        write(os.path.join(repo, "a.md"), "orderzeta\n")
        git_ok(repo, "add", "a.md")
        write(os.path.join(repo, "a.md"), "clean now\n")
        code, out = run_scan("--git-staged", repo, "--terms", terms, cwd=repo)
        self.assertEqual(code, 1, out)

    def test_message_mode_skips_comment_lines(self):
        folder = temp_dir(self)
        terms = os.path.join(folder, "terms.txt")
        write(terms, "orderzeta\n")
        message = os.path.join(folder, "COMMIT_EDITMSG")
        write(message, "fix(kb): wording\n\n# orderzeta in a git comment line\n")
        code, out = run_scan("--message", message, "--terms", terms)
        self.assertEqual(code, 0, out)
        write(message, "fix(kb): orderzeta wording\n")
        code, out = run_scan("--message", message, "--terms", terms)
        self.assertEqual(code, 1, out)
        self.assertIn("message:1: term#1", out)

    def test_one_mode_only(self):
        folder = temp_dir(self)
        terms = os.path.join(folder, "terms.txt")
        write(terms, "orderzeta\n")
        code, _out = run_scan(folder, "--git", folder, "--terms", terms)
        self.assertEqual(code, 2)
        code, _out = run_scan(folder, "--rev=HEAD", "--terms", terms)
        self.assertEqual(code, 2)


class FolderModeMasking(unittest.TestCase):
    def test_file_name_with_a_word_is_masked(self):
        folder = temp_dir(self)
        terms = os.path.join(folder, "terms.txt")
        write(terms, "orderzeta\n")
        write(os.path.join(folder, "tree", "orderzeta-notes.md"), "plain\n")
        code, out = run_scan(os.path.join(folder, "tree"), "--terms", terms)
        self.assertEqual(code, 1, out)
        self.assertIn("tree/term#1-notes.md:0: term#1 [name]", out)
        self.assertNotIn(WORD, out.lower())


if __name__ == "__main__":
    unittest.main()
