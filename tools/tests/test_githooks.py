"""tools/githooks: pre-commit, commit-msg and pre-push run through real git commands and fail closed."""
import os
import shutil
import stat
import subprocess
import sys
import unittest

from helpers import TOOLS, temp_dir, write
from gitrepo import GIT, git_env, git_ok, new_repo, run_git

WORD = "orderzeta"
CHECK_OK = "import sys\nprint('check: OK (stub)')\nsys.exit(0)\n"
CHECK_FAIL = "import sys\nprint('check: FAIL (stub)')\nsys.exit(1)\n"


@unittest.skipUnless(GIT, "git not found")
class GitHooks(unittest.TestCase):
    def setUp(self):
        self.repo, self.terms = new_repo(self)
        tools = os.path.join(self.repo, "tools")
        shutil.copytree(os.path.join(TOOLS, "githooks"), os.path.join(tools, "githooks"))
        for name in os.listdir(os.path.join(tools, "githooks")):
            path = os.path.join(tools, "githooks", name)
            os.chmod(path, os.stat(path).st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
        shutil.copy(os.path.join(TOOLS, "scan_terms.py"), os.path.join(tools, "scan_terms.py"))
        write(os.path.join(tools, "check.py"), CHECK_OK)
        write(os.path.join(self.repo, ".git", "info", "exclude"), "tools/\n")
        git_ok(self.repo, "config", "core.hooksPath", "tools/githooks")
        self.env = git_env({"AI_SKILLS_TERMS": self.terms})

    def commit(self, rel, text, message="feat: add file", env=None):
        write(os.path.join(self.repo, rel), text)
        git_ok(self.repo, "add", "--", rel, env=env or self.env)
        return run_git(self.repo, "commit", "-q", "-m", message, env=env or self.env)

    def commits(self):
        code, out = run_git(self.repo, "rev-list", "--count", "--all", env=self.env)
        return int(out.strip()) if code == 0 else 0

    def add_remote(self):
        bare = os.path.join(temp_dir(self), "remote.git")
        git_ok(self.repo, "init", "-q", "--bare", bare)
        git_ok(self.repo, "remote", "add", "origin", bare)

    def test_no_word_list_refuses_the_commit(self):
        code, out = self.commit("a.md", "plain\n", env=git_env())
        self.assertNotEqual(code, 0, out)
        self.assertIn("AI_SKILLS_TERMS is not set", out)
        self.assertEqual(self.commits(), 0)

    def test_missing_word_list_file_refuses_the_commit(self):
        env = git_env({"AI_SKILLS_TERMS": os.path.join(temp_dir(self), "nothing.txt")})
        code, out = self.commit("a.md", "plain\n", env=env)
        self.assertNotEqual(code, 0, out)
        self.assertIn("does not point to a readable file", out)

    def test_clean_commit_passes(self):
        code, out = self.commit("a.md", "Orders ship in two days.\n")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.commits(), 1)

    def test_staged_word_refuses_the_commit_without_printing_it(self):
        code, out = self.commit("a.md", "the orderzeta list\n")
        self.assertNotEqual(code, 0, out)
        self.assertIn("a.md:1: term#1", out)
        self.assertIn("commit refused", out)
        self.assertNotIn(WORD, out.lower())
        self.assertEqual(self.commits(), 0)

    def test_word_in_the_message_refuses_the_commit(self):
        code, out = self.commit("a.md", "plain\n", message="fix: orderzeta wording")
        self.assertNotEqual(code, 0, out)
        self.assertIn("message:1: term#1", out)
        self.assertEqual(self.commits(), 0)

    def test_push_with_a_word_in_history_is_refused(self):
        self.add_remote()
        write(os.path.join(self.repo, "a.md"), "orderzeta\n")
        git_ok(self.repo, "add", "a.md", env=self.env)
        git_ok(self.repo, "commit", "-q", "--no-verify", "-m", "feat: add", env=self.env)
        write(os.path.join(self.repo, "a.md"), "clean\n")
        git_ok(self.repo, "commit", "-q", "-a", "-m", "fix: clean", env=self.env)
        code, out = run_git(self.repo, "push", "-q", "origin", "main", env=self.env)
        self.assertNotEqual(code, 0, out)
        self.assertIn("push refused", out)
        self.assertRegex(out, r"blob [0-9a-f]{12} a\.md:1: term#1")
        self.assertNotIn(WORD, out.lower())

    def test_push_scans_only_commits_the_remote_does_not_have(self):
        self.add_remote()
        write(os.path.join(self.repo, "old.md"), "orderzeta\n")
        git_ok(self.repo, "add", "old.md", env=self.env)
        git_ok(self.repo, "commit", "-q", "--no-verify", "-m", "feat: old", env=self.env)
        git_ok(self.repo, "push", "-q", "--no-verify", "origin", "main", env=self.env)
        code, out = self.commit("new.md", "clean\n")
        self.assertEqual(code, 0, out)
        code, out = run_git(self.repo, "push", "-q", "origin", "main", env=self.env)
        self.assertEqual(code, 0, out)

    def test_push_ignores_a_stale_remote_tracking_ref(self):
        self.add_remote()
        write(os.path.join(self.repo, "old.md"), "orderzeta\n")
        git_ok(self.repo, "add", "old.md", env=self.env)
        git_ok(self.repo, "commit", "-q", "--no-verify", "-m", "feat: old", env=self.env)
        # the local record says the remote has this commit, but the remote is empty
        git_ok(self.repo, "update-ref", "refs/remotes/origin/main", "HEAD", env=self.env)
        code, out = self.commit("new.md", "clean\n")
        self.assertEqual(code, 0, out)
        code, out = run_git(self.repo, "push", "-q", "origin", "main", env=self.env)
        self.assertNotEqual(code, 0, out)
        self.assertIn("push refused", out)
        self.assertRegex(out, r"blob [0-9a-f]{12} old\.md:1: term#1")

    def test_push_runs_check_py(self):
        self.add_remote()
        code, out = self.commit("a.md", "clean\n")
        self.assertEqual(code, 0, out)
        write(os.path.join(self.repo, "tools", "check.py"), CHECK_FAIL)
        code, out = run_git(self.repo, "push", "-q", "origin", "main", env=self.env)
        self.assertNotEqual(code, 0, out)
        self.assertIn("tools/check.py failed", out)

    def test_branch_name_with_a_word_is_refused_on_push(self):
        self.add_remote()
        code, out = self.commit("a.md", "clean\n")
        self.assertEqual(code, 0, out)
        code, out = run_git(self.repo, "push", "-q", "origin", "main:refs/heads/orderzeta-test", env=self.env)
        self.assertNotEqual(code, 0, out)
        self.assertIn("ref refs/heads/term#1-test:0: term#1 [name]", out)


@unittest.skipUnless(GIT, "git not found")
class CheckInsideAHook(unittest.TestCase):
    def test_git_commands_of_a_step_do_not_reach_the_repository_of_the_hook(self):
        """git sets GIT_DIR for a hook that runs in a worktree; a step of check.py must not see it."""
        repo, _terms = new_repo(self)
        other = temp_dir(self)
        code = ("import sys; sys.path.insert(0, %r); import check; "
                "print(check.run([%r, 'init', '-q'], %r)); print(check.run([%r, 'config', 'demo.key', 'x'], %r))"
                % (TOOLS, GIT, other, GIT, other))
        env = git_env({"GIT_DIR": os.path.join(repo, ".git"), "GIT_WORK_TREE": repo, "GIT_INDEX_FILE": "index"})
        proc = subprocess.run([sys.executable, "-B", "-c", code], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        self.assertEqual(proc.returncode, 0, proc.stdout)
        self.assertNotEqual(run_git(repo, "config", "demo.key")[0], 0)
        self.assertEqual(run_git(other, "config", "demo.key")[1].strip(), "x")

    def test_the_list_of_variables_is_the_one_of_git(self):
        sys.path.insert(0, TOOLS)
        try:
            import check
        finally:
            sys.path.remove(TOOLS)
        code, out = run_git(TOOLS, "rev-parse", "--local-env-vars")
        self.assertEqual(code, 0, out)
        self.assertEqual(sorted(set(out.split()) - set(check.GIT_LOCAL)), [])


if __name__ == "__main__":
    unittest.main()
