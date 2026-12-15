import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().with_name("bcd.py")
IGNORE_RULES = SCRIPT.parents[4] / "docs" / "bcds" / ".gitignore"


class BranchContextTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix="bcd test ")
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()
        self.repo = self.root / "repo"
        self.repo.mkdir()
        self.env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
        self.env.update(GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")
        self.git("init", "-b", "dev")
        self.directory = self.repo / "docs" / "bcds"
        self.directory.mkdir(parents=True)
        shutil.copyfile(IGNORE_RULES, self.directory / ".gitignore")
        self.git("add", "docs/bcds/.gitignore")
        self.commit("base")
        self.base = self.git("rev-parse", "HEAD")
        self.git("update-ref", "refs/remotes/origin/dev", self.base)

    def command(self, *args, cwd=None):
        return subprocess.run(
            args,
            cwd=cwd or self.repo,
            env=self.env,
            capture_output=True,
            encoding="utf-8",
            check=True,
        ).stdout.strip()

    def git(self, *args, cwd=None):
        return self.command("git", *args, cwd=cwd)

    def commit(self, message, cwd=None):
        self.git(
            "-c",
            "user.name=BCD test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--allow-empty",
            "-m",
            message,
            cwd=cwd,
        )

    def bcd(self, *args, cwd=None):
        return self.command(sys.executable, SCRIPT, *args, cwd=cwd)

    def assert_rejected(self, *args):
        with self.assertRaises(subprocess.CalledProcessError, msg=str(args)) as error:
            self.bcd(*args)
        self.assertNotIn("Traceback", error.exception.stderr)

    def test_records_follow_the_development_stages(self):
        path = Path(self.bcd("init", "中文输入只显示一次", cwd=self.repo / "docs"))
        self.bcd("record", "--task", "Codex：复现重复输入")
        self.bcd("record", "--change", "去掉重复事件", "--tests", "输入法回归通过")
        self.commit("preserve keyboard shortcuts")
        latest = self.git("rev-parse", "HEAD")
        self.bcd(
            "record",
            "--intent",
            "保留原快捷键行为",
            "--review",
            "复审未见重复事件",
            "--quality",
            "快捷键回归尚未执行",
        )
        sections = path.read_text(encoding="utf-8").split("\n## ")
        self.assertEqual(len(sections), 4)
        _, intent, tasks, quality = sections
        self.assertIn("中文输入只显示一次", intent)
        self.assertIn("保留原快捷键行为", intent)
        self.assertLess(tasks.index("复现重复输入"), tasks.index("去掉重复事件"))
        self.assertIn("输入法回归通过", quality)
        self.assertIn("复审未见重复事件", quality)
        self.assertIn("快捷键回归尚未执行", quality)
        self.assertLess(quality.index(self.base), quality.index(latest))

    def test_merged_branch_history_remains_readable_but_is_not_a_review_target(self):
        self.git("switch", "-c", "fix/merged")
        self.bcd("init", "保留合并前的验证结果")
        self.commit("fix")
        self.bcd("record", "--link-pr", "37", "--quality", "回归通过，未测其他平台")
        self.git("switch", "dev")
        self.git("merge", "--ff-only", "fix/merged")
        self.git("branch", "-d", "fix/merged")
        self.assertIn("未测其他平台", self.bcd("show", "--pr", "37"))
        self.assertEqual(self.bcd("show", "--pr", "37"), self.bcd("show", "--branch", "fix/merged"))
        self.assert_rejected("scope", "--pr", "37")
        self.assert_rejected("record", "--branch", "fix/merged", "--quality", "错误的更新")

    def test_review_uses_local_branch_and_shared_context(self):
        branch = "fix/输入"
        worktree = self.root / "工作目录"
        self.git("worktree", "add", "-b", branch, worktree)
        path = Path(self.bcd("init", "修复输入", cwd=worktree))
        self.assertEqual(path.parent, self.directory)
        self.bcd("record", "--task", "Codex：修复输入", "--link-pr", "12", cwd=worktree)
        self.assertFalse((worktree / "docs" / "bcds" / path.name).exists())
        self.git("add", "--all")
        self.assertEqual(self.git("status", "--porcelain"), "")
        self.assertEqual(self.git("status", "--porcelain", cwd=worktree), "")

        (worktree / "local.txt").write_text("local only")
        self.git("add", "local.txt", cwd=worktree)
        self.commit("not pushed", cwd=worktree)
        self.commit("dev advanced")
        self.git("update-ref", "refs/remotes/origin/dev", "HEAD")
        self.git("update-ref", f"refs/remotes/origin/{branch}", "HEAD")
        (self.repo / "unrelated.txt").write_text("not part of the PR")
        scope = json.loads(self.bcd("scope", "--pr", "12"))
        self.assertEqual(scope["branch"], branch)
        self.assertEqual(scope["head"], self.git("rev-parse", "HEAD", cwd=worktree))
        self.assertEqual(scope["base"], self.git("rev-parse", "HEAD"))
        self.assertEqual(scope["merge_base"], self.base)
        self.assertEqual(Path(scope["worktree"]), worktree)
        self.assertEqual(Path(scope["bcd"]), path)
        historical = json.loads(self.bcd("scope", "--branch", branch, "--base", self.base))
        self.assertEqual(historical["base"], self.base)
        self.assertEqual(historical["head"], scope["head"])

        self.bcd("record", "--branch", branch, "--tests", "部分覆盖", "--review", "问题已修复")
        self.assertIn("部分覆盖", self.bcd("show", cwd=worktree))
        self.assertIn("问题已修复", self.bcd("show", "--pr", "12"))
        self.assertEqual(self.git("branch", "--show-current"), "dev")
        self.assertEqual(self.git("status", "--porcelain"), "?? unrelated.txt")

    def test_history_and_pr_lookups_are_unambiguous(self):
        self.git("branch", "fix/one")
        self.git("branch", "fix-one")
        path = Path(self.bcd("init", "--branch", "fix/one", "原意\n- PR: #4"))
        other = Path(self.bcd("init", "--branch", "fix-one", "另一项工作"))
        self.assertNotEqual(path, other)
        initial = path.read_bytes()
        self.assert_rejected("init", "--branch", "fix/one", "覆盖")
        self.assertEqual(path.read_bytes(), initial)
        self.bcd("record", "--branch", "fix/one", "--link-pr", "42")
        self.assertTrue(path.read_bytes().startswith(initial))
        shutil.copyfile(path, self.directory / "backup.md")
        self.assertEqual(self.bcd("show", "--pr", "42"), self.bcd("show", "--branch", "fix/one"))
        self.bcd("record", "--branch", "fix-one", "--link-pr", "42")
        self.assert_rejected("scope", "--pr", "4")
        self.assert_rejected("scope", "--pr", "42")

    def test_bad_input_does_not_write_records(self):
        self.bcd("show")
        self.assert_rejected("init", " ")
        self.assert_rejected("record", "--tests", "未建档")
        self.assertEqual(list(self.directory.glob("*.md*")), [])
        path = Path(self.bcd("init", "初始意图"))
        initial = path.read_bytes()
        self.assert_rejected("record", "--link-pr", "0")
        self.assert_rejected("record", "--change", " ")
        self.assertEqual(path.read_bytes(), initial)
        self.assertFalse(path.with_suffix(".md.lock").exists())

    def test_manual_edits_cannot_redirect_context_to_a_different_branch(self):
        path = Path(self.bcd("init", "原意"))
        text = path.read_text(encoding="utf-8")
        path.write_text(text, encoding="utf-8-sig")
        self.assertIn("原意", self.bcd("show"))
        path.write_text(text.replace("# BCD: dev", "# BCD: another"), encoding="utf-8")
        before = path.read_bytes()
        self.assert_rejected("show")
        self.assert_rejected("record", "--task", "追加到错误文档")
        self.assertEqual(path.read_bytes(), before)

    def test_interrupted_or_concurrent_update_preserves_other_entries(self):
        path = Path(self.bcd("init", "原意"))
        path.write_text(
            path.read_text(encoding="utf-8") + "\n## 合并前质量记录\n", encoding="utf-8"
        )
        before = path.read_bytes()
        self.assert_rejected("record", "--task", "修改", "--quality", "通过")
        self.assertEqual(path.read_bytes(), before)
        lock = path.with_suffix(".md.lock")
        self.assertFalse(lock.exists())
        lock.write_text("another writer", encoding="utf-8")
        self.assert_rejected("record", "--task", "修改")
        self.assertEqual(lock.read_text(encoding="utf-8"), "another writer")
        self.assertEqual(path.read_bytes(), before)

    def test_no_fallback_to_head_tags_or_remote_refs(self):
        self.git("tag", "v1")
        self.git("switch", "--detach")
        self.assert_rejected("scope")
        for name in ("DEV", "v1", "origin/dev"):
            self.assert_rejected("scope", "--branch", name)
        for base in ("", "refs/remotes/origin/missing"):
            self.assert_rejected("scope", "--branch", "dev", "--base", base)
        self.assertIsNone(json.loads(self.bcd("scope", "--branch", "dev"))["worktree"])
        self.assertEqual(list(self.directory.glob("*.md*")), [])


if __name__ == "__main__":
    unittest.main()
