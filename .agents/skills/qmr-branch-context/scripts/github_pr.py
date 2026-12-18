"""在 github.com 的同一仓库内推送已核对的提交并创建或复用 PR；不会提交、合并或发布评论。"""

import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path

from bcd import git, local_branch, pr_number, project


def gh(repo: str, *args: str, body=None) -> str:
    result = subprocess.run(
        ["gh", "pr", *args, "--repo", f"github.com/{repo}"],
        check=False,
        env=dict(os.environ, GH_PROMPT_DISABLED="1"),
        input=body,
        capture_output=True,
        encoding="utf-8",
    )
    if result.returncode:
        raise ValueError(result.stderr.strip() or "GitHub CLI 调用失败。")
    return result.stdout.strip()


def check_origin(repo: str) -> None:
    if not re.fullmatch(r"[\w.-]+/[\w.-]+", repo, re.ASCII):
        raise ValueError("请指定 GitHub 仓库 OWNER/REPO。")
    addresses = {
        prefix + repo.lower()
        for prefix in (
            "https://github.com/",
            "git@github.com:",
            "ssh://git@github.com/",
        )
    }
    for mode in ([], ["--push"]):
        urls = git("remote", "get-url", *mode, "--all", "origin").splitlines()
        if len(urls) != 1 or urls[0].lower().rstrip("/").removesuffix(".git") not in addresses:
            raise ValueError("origin 的拉取或推送地址不唯一，或与指定的仓库不符。")


def check_local(args: argparse.Namespace) -> str:
    settings = project()
    if (
        settings.get("repository", args.repo).lower() != args.repo.lower()
        or settings.get("base", args.base) != args.base
    ):
        raise ValueError("目标不符合项目的仓库或分支限制。")
    check_origin(args.repo)
    if args.branch == args.base or args.branch != git("branch", "--show-current"):
        raise ValueError("必须在要发布的开发分支上操作，不能直接推送到目标分支。")
    git("check-ref-format", f"refs/heads/{args.base}")
    if local_branch(args.branch)[0] != args.expect_head:
        raise ValueError("本地分支已变化，请核对最新提交和测试。")
    base = git("rev-parse", "--verify", f"refs/remotes/origin/{args.base}^{{commit}}")
    ancestor = git("merge-base", base, args.expect_head)
    paths = git(
        "diff",
        "--no-relative",
        "--name-only",
        "--no-renames",
        "-z",
        ancestor,
        args.expect_head,
        "--",
    )
    if not paths:
        raise ValueError("分支没有提交差异，不能创建或更新 PR。")
    # The tip can be clean even though an earlier commit would publish a private note.
    notes = git(
        "log",
        "--full-history",
        "-m",
        "--no-relative",
        "--no-renames",
        "--format=",
        "--name-only",
        "-z",
        f"{base}..{args.expect_head}",
        "--",
        ":(top,icase)docs/bcds/",
    )
    if any(
        re.fullmatch(r"docs/bcds/[^/]+-[0-9a-f]{16}\.md(?:\.lock)?", name, re.IGNORECASE)
        for name in notes.split("\0")
    ):
        raise ValueError("待推送历史中包含本地 BCD，请先排除。")
    return base


def remote_head(args: argparse.Namespace, base: str) -> str:
    target = f"refs/heads/{args.base}"
    source = f"refs/heads/{args.branch}"
    lines = git("ls-remote", "--symref", "origin", "HEAD", target, source).splitlines()
    refs = {name: value for value, name in (line.split("\t") for line in lines)}
    if f"ref: {source}\tHEAD" in lines:
        raise ValueError("不能用默认分支作为开发分支推送。")
    if refs.get(target) != base:
        raise ValueError("远端基线与本地不一致，请先 fetch 并重新核对。")
    return refs.get(source, "")


def lookup(args: argparse.Namespace) -> dict:
    fields = "number,url,isCrossRepository,baseRefName,baseRefOid,headRefName,headRefOid,autoMergeRequest"
    matches = json.loads(
        gh(args.repo, "list", "--state", "open", "--head", args.branch, "--json", fields)
    )
    if not isinstance(matches, list) or len(matches) > 1:
        raise ValueError("无法唯一确定已有 PR。")
    if not matches:
        if args.pr:
            raise ValueError("原 PR 已关闭或未找到，不自动另建。")
        return {}
    pr = matches[0]
    if (
        pr["isCrossRepository"]
        or pr["headRefName"] != args.branch
        or pr["baseRefName"] != args.base
        or (args.pr and pr["number"] != args.pr)
    ):
        raise ValueError("已有 PR 的编号、仓库或分支不符合预期。")
    return pr


def deliver(args: argparse.Namespace) -> dict:
    base = check_local(args)
    previous = lookup(args)
    head = remote_head(args, base)
    if previous and (previous["headRefOid"] != head or previous["baseRefOid"] != base):
        raise ValueError("PR 与远端分支不一致，请刷新后重新核对。")
    if args.action == "publish":
        if not previous:
            if not args.title or not args.title.strip() or not args.body_file:
                raise ValueError("新 PR 需要 --title 和 --body-file。")
            body = args.body_file.read_text(encoding="utf-8-sig")
            if not body.strip() or "# BCD:" in body:
                raise ValueError("请单独准备 PR 正文，不能上传 BCD。")
        if head != args.expect_head:
            if previous.get("autoMergeRequest"):
                raise ValueError("已有 PR 启用了自动合并，请先核对发布范围。")
            if head:
                git("merge-base", "--is-ancestor", head, args.expect_head)
            git(
                "push",
                "--no-follow-tags",
                "--recurse-submodules=no",
                "origin",
                f"{args.expect_head}:refs/heads/{args.branch}",
            )
            head = remote_head(args, base)
        if head != args.expect_head:
            raise ValueError("推送后远端提交与预期不符。")
        if not previous:
            gh(
                args.repo,
                "create",
                "--head",
                args.branch,
                "--base",
                args.base,
                "--title",
                args.title,
                "--body-file",
                "-",
                body=body,
            )
        pr = lookup(args)
    else:
        pr = previous
    if not pr or (previous and pr["number"] != previous["number"]):
        raise ValueError("未找到原 PR，请重新核对，不能重复创建。")
    if (
        head != args.expect_head
        or pr["headRefOid"] != head
        or pr["baseRefOid"] != base
        or check_local(args) != base
    ):
        raise ValueError("本地、远端或 PR 版本不一致，请刷新后重新核对。")
    return pr


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["verify", "publish"])
    parser.add_argument("--repo", required=True, help="已核对的 OWNER/REPO")
    parser.add_argument("--branch", required=True, help="开发分支")
    parser.add_argument("--base", required=True, help="目标分支")
    parser.add_argument("--expect-head", required=True, help="已核对的完整本地提交 SHA")
    parser.add_argument("--pr", type=pr_number, help="只允许复用这个已有 PR")
    parser.add_argument("--title", help="新 PR 标题")
    parser.add_argument("--body-file", type=Path, help="新 PR 的独立 UTF-8 正文文件")
    print(json.dumps(deliver(parser.parse_args()), ensure_ascii=False, indent=2))


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    try:
        main()
    except (OSError, ValueError, KeyError, TypeError) as error:
        sys.exit(str(error))
