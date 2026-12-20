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

    def test_tracked_ignore_rules_can_disappear_after_switching_branches(self):
        self.git("switch", "-c", "legacy")
        self.git("rm", "docs/bcds/.gitignore")
        self.commit("before branch records")
        self.git("switch", "dev")
        path = Path(self.bcd("init", "跨分支保密"))
        self.git("switch", "legacy")
        self.assertTrue(path.is_file())
        path.with_suffix(".md.lock").write_text("pending")
        self.git("add", "--all")
        self.assertEqual(self.git("status", "--porcelain"), "")

    def test_portable_skill_uses_remote_head_and_keeps_only_its_own_notes_private(self):
        output = self.root / "portable skills"
        export = SCRIPT.with_name("export_skill.py")
        target = Path(self.command(sys.executable, export, output))
        self.command(sys.executable, export, output, "--check")
        self.assertFalse((target / "project.json").exists())
        self.git("rm", "docs/bcds/.gitignore")
        self.commit("no ignore rules")
        self.git("update-ref", "refs/remotes/origin/trunk", "HEAD")
        self.git("symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/trunk")
        self.git("switch", "-c", "fix/中文")
        standalone = (sys.executable, target / "scripts/bcd.py")
        path = Path(self.command(*standalone, "init", "隐私测试"))
        self.assertEqual(
            json.loads(self.command(*standalone, "scope"))["base"], self.git("rev-parse", "HEAD")
        )
        self.assertEqual(json.loads(self.bcd("scope"))["base"], self.base)
        exclude = self.repo / ".git/info/exclude"
        original_rules = exclude.read_bytes()
        self.command(*standalone, "record", "--task", "重新打开工作区")
        self.assertEqual(exclude.read_bytes(), original_rules)
        path.with_suffix(".md.lock").write_text("pending")
        (self.directory / "public.md").write_text("public")
        self.git("add", "--all")
        self.assertEqual(self.git("diff", "--cached", "--name-only"), "docs/bcds/public.md")
        path.with_suffix(".md.lock").unlink()
        before = path.read_bytes()
        self.git("add", "-f", "--", path)
        self.assert_rejected("record", "--task", "拒绝写入被跟踪的记录")
        self.assertEqual(path.read_bytes(), before)
        (target / "SKILL.md").write_text("local changes")
        with self.assertRaises(subprocess.CalledProcessError):
            self.command(sys.executable, export, output)
        with self.assertRaises(subprocess.CalledProcessError):
            self.command(sys.executable, export, output, "--check")
        self.assertEqual((target / "SKILL.md").read_text(), "local changes")

    def test_review_must_follow_the_latest_commit_base_and_requirements(self):
        self.git("switch", "-c", "feat/date")
        path = Path(self.bcd("init", "按用户时区显示日期"))
        require = ("scope", "--require-clean-review")

        def review(key, verdict="clean", reviewer="review_agent_1"):
            return (
                "review",
                "--expect-scope",
                key,
                "--reviewer",
                reviewer,
                "--verdict",
                verdict,
                "--goals",
                "A1 跨午夜的测试已核对",
                "--review",
                "核对调用方及旧问题，未实测其他平台",
            )

        empty = json.loads(self.bcd("scope"))
        self.assertEqual(empty["review_status"], "empty")
        self.assert_rejected(*review(empty["review_key"]))
        self.bcd("record", "--acceptance", "A1 处理跨午夜的时区")
        (self.repo / "date.txt").write_text("local")
        self.git("add", "date.txt")
        self.commit("local time")
        scope = json.loads(self.bcd("scope"))
        key = scope["review_key"]
        self.assertEqual(scope["changed_files"], 1)
        self.assert_rejected("record", "--expect-head", self.base, "--tests", "旧提交")
        self.bcd(
            "record",
            "--expect-head",
            scope["head"],
            "--commit",
            "日期",
            "--push",
            "本地模拟",
            "--link-pr",
            "56",
            "--pr-update",
            "建立 PR",
        )
        before = path.read_bytes()
        self.bcd("record", "--link-pr", "#56")
        self.assertEqual(path.read_bytes(), before)
        self.bcd("record", "--review", "自查通过")
        self.assert_rejected(*require)
        self.assert_rejected(*review(key, reviewer="self"))
        for status in ("findings", "incomplete"):
            self.bcd(*review(key, status))
            self.assertEqual(json.loads(self.bcd("scope"))["review_status"], status)
            self.assert_rejected(*require)
        self.bcd(*review(key))
        self.bcd("record", "--ci", "无 CI", "--quality", "已核对")
        self.assertEqual(json.loads(self.bcd(*require, "--pr", "56"))["review_status"], "clean")
        self.assertIn("review_agent_1", self.bcd("show"))

        def advance_base():
            self.git("switch", "dev")
            self.commit("advance dev")
            self.git("switch", "feat/date")
            self.git("update-ref", "refs/remotes/origin/dev", "dev")

        for change in (
            lambda: self.bcd("record", "--intent", "文件名也要保留"),
            lambda: self.commit("new head"),
            advance_base,
        ):
            change()
            before = path.read_bytes()
            self.assert_rejected(*review(key))
            self.assertEqual(path.read_bytes(), before)
            self.assert_rejected(*require)
            current = json.loads(self.bcd("scope"))
            self.assertEqual(current["review_status"], "stale")
            key = current["review_key"]
            self.bcd(*review(key))
            self.bcd(*require)
        self.bcd(*review(key, "findings"))
        self.assert_rejected(*require)


if __name__ == "__main__":
    unittest.main()
