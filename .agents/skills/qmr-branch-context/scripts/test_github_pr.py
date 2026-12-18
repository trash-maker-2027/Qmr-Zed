"""用本地裸仓库执行真实的 Git 推送，只替换远端地址查询与 GitHub 请求。"""

import argparse
import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import github_pr


class DeliveryTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix="branch delivery ")
        self.addCleanup(temporary.cleanup)
        root = Path(temporary.name).resolve()
        self.repo = root / "checkout"
        self.repo.mkdir()
        environment = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        environment.update(
            GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1", GIT_ALLOW_PROTOCOL="file"
        )
        old_cwd = Path.cwd()
        self.addCleanup(os.chdir, old_cwd)
        os.chdir(self.repo)
        self.replace(patch.dict(os.environ, environment, clear=True))
        self.git("init", "--bare", "-b", "trunk", str(root / "remote"))
        self.git("init", "-b", "trunk")
        self.git("config", "user.name", "Branch test")
        self.git("config", "user.email", "test@example.invalid")
        self.git("remote", "add", "origin", str(root / "remote"))
        self.commit("base")
        self.base = self.git("rev-parse", "HEAD")
        self.git("push", "origin", "trunk")
        self.git("switch", "-c", "fix/date")
        self.commit("v1")
        body = root / "description.md"
        body.write_text("保留文件名。", encoding="utf-8")
        self.args = argparse.Namespace(
            repo="owner/demo",
            branch="fix/date",
            base="trunk",
            action="publish",
            expect_head=self.git("rev-parse", "HEAD"),
            pr=None,
            title="Keep file names",
            body_file=body,
        )
        self.creations = 0
        self.open = []
        self.fetch_url = "git@github.com:Owner/demo.git"
        self.push_url = "https://github.com/owner/demo"
        self.settings = {"repository": "owner/demo", "base": "trunk"}
        self.replace(patch.object(github_pr, "project", return_value=self.settings))
        self.replace(patch.object(github_pr, "git", self.transport))
        self.replace(patch.object(github_pr, "gh", self.github))

    def replace(self, replacement):
        replacement.start()
        self.addCleanup(replacement.stop)

    def git(self, *args):
        return subprocess.run(
            ["git", *args], capture_output=True, check=True, encoding="utf-8"
        ).stdout.strip()

    def commit(self, data):
        (self.repo / "example").write_text(data, encoding="utf-8")
        self.git("add", "example")
        self.git("commit", "-m", data)

    def transport(self, *args):
        if args[:2] == ("remote", "get-url"):
            return self.push_url if "--push" in args else self.fetch_url
        return self.git(*args)

    def remote_head(self):
        refs = self.git("ls-remote", "origin", "refs/heads/fix/date")
        return refs.split("\t")[0]

    def github(self, repo, action, *args, body=None):
        self.assertEqual(repo, "owner/demo")
        if action == "list":
            self.assertEqual(args[args.index("--head") + 1], "fix/date")
            return json.dumps([dict(item, headRefOid=self.remote_head()) for item in self.open])
        self.assertEqual(action, "create")
        self.assertEqual(self.remote_head(), self.args.expect_head)
        self.assertEqual(args[args.index("--base") + 1], "trunk")
        self.assertEqual(body, "保留文件名。")
        self.creations += 1
        self.open.append(
            {
                "number": 42,
                "url": "https://github.com/owner/demo/pull/42",
                "headRefName": "fix/date",
                "baseRefName": "trunk",
                "baseRefOid": self.base,
                "isCrossRepository": False,
            }
        )
        return self.open[0]["url"]

    def test_publish_reuse_after_fix_and_verify_are_idempotent(self):
        self.settings.clear()  # No project configuration in the user-level skill.
        first = github_pr.deliver(self.args)
        self.assertEqual(first["headRefOid"], self.args.expect_head)
        self.assertEqual(github_pr.deliver(self.args), first)
        self.args.pr = 42
        self.args.body_file = None
        self.commit("fixed")
        self.args.expect_head = self.git("rev-parse", "HEAD")
        self.args.action = "verify"
        with self.assertRaises(ValueError):
            github_pr.deliver(self.args)
        self.assertEqual(self.remote_head(), first["headRefOid"])
        self.args.action = "publish"
        latest = github_pr.deliver(self.args)
        self.assertEqual(latest["headRefOid"], self.args.expect_head)
        self.assertEqual(self.remote_head(), self.args.expect_head)
        self.assertEqual(self.creations, 1)
        self.args.action = "verify"
        self.assertEqual(github_pr.deliver(self.args), latest)
        self.open[0]["baseRefOid"] = "0" * 40
        with self.assertRaises(ValueError):
            github_pr.deliver(self.args)

    def test_wrong_remote_version_base_or_private_body_does_not_push(self):
        for attribute, value in (
            ("push_url", "https://github.com/owner/other.git"),
            ("push_url", self.push_url + "\nhttps://github.com/owner/other"),
            ("fetch_url", "https://github.com.invalid/owner/demo.git"),
        ):
            with patch.object(self, attribute, value), self.assertRaises(ValueError, msg=value):
                github_pr.deliver(self.args)
        for field, value in (
            ("expect_head", self.base),
            ("branch", "trunk"),
            ("base", "main"),
            ("repo", "another/project"),
            ("pr", 15),
        ):
            with patch.object(self.args, field, value), self.assertRaises(ValueError, msg=field):
                github_pr.deliver(self.args)
        self.args.body_file.write_text("# BCD: fix/date\n", encoding="utf-8")
        with self.assertRaises(ValueError):
            github_pr.deliver(self.args)
        self.assertEqual(self.remote_head(), "")
        self.assertEqual(self.creations, 0)

    def test_conflicting_or_closed_pr_stops_before_updating_the_branch(self):
        first = github_pr.deliver(self.args)
        self.args.pr = 42
        self.commit("fix")
        self.args.expect_head = self.git("rev-parse", "HEAD")
        for entries in (
            [],
            [first, first],
            [dict(first, isCrossRepository=True)],
            [dict(first, baseRefName="main")],
            [dict(first, number=43)],
            [dict(first, autoMergeRequest={"enabledAt": "now"})],
        ):
            with self.subTest(entries=entries):
                self.open = entries
                with self.assertRaises(ValueError):
                    github_pr.deliver(self.args)
                self.assertEqual(self.remote_head(), first["headRefOid"])
                self.assertEqual(self.creations, 1)

    def test_gitlink_only_change_is_not_treated_as_an_empty_branch(self):
        self.args.branch = "fix/submodule"
        self.git("switch", "--no-track", "-c", self.args.branch, "trunk")
        self.git("update-index", "--add", "--cacheinfo", f"160000,{self.base},vendor/library")
        self.git("commit", "-m", "add dependency")
        self.args.expect_head = self.git("rev-parse", "HEAD")
        self.git("config", "diff.ignoreSubmodules", "all")
        self.assertEqual(github_pr.check_local(self.args), self.base)

    def test_tracked_branch_notes_are_not_published(self):
        path = self.repo / "docs/bcds/example-1234567890abcdef.md"
        path.parent.mkdir(parents=True)
        path.write_text("# BCD: fix/date")
        self.git("add", "--", path)
        self.git("commit", "-m", "private draft")
        self.args.expect_head = self.git("rev-parse", "HEAD")
        with self.assertRaises(ValueError):
            github_pr.deliver(self.args)
        self.git("rm", "--", path)
        self.git("commit", "-m", "remove from tip only")
        self.args.expect_head = self.git("rev-parse", "HEAD")
        self.git("config", "diff.relative", "true")
        (self.repo / "src").mkdir()
        os.chdir(self.repo / "src")
        with self.assertRaisesRegex(ValueError, "BCD"):
            github_pr.deliver(self.args)
        self.assertEqual(self.remote_head(), "")


if __name__ == "__main__":
    unittest.main()
