"""管理 docs/bcds/ 下的本地分支记录，不切换分支、不访问远端。"""

import argparse
import hashlib
import json
import re
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

INTENT = "开发意图"
TASKS = "Agent 任务记录"
QUALITY = "合并前质量记录"


def git(*args: str) -> str:
    result = subprocess.run(["git", *args], capture_output=True, encoding="utf-8")
    if result.returncode:
        raise ValueError(result.stderr.strip() or f"git {' '.join(args)} 失败")
    return result.stdout.rstrip("\r\n")


def document_directory() -> Path:
    # Git lists the main worktree first. Keep notes there even if a temporary worktree is removed.
    primary = git("worktree", "list", "--porcelain", "-z").partition("\0\0")[0].split("\0")
    root = primary[0].removeprefix("worktree ")
    if "bare" in primary:
        root = git("rev-parse", "--show-toplevel")
    return Path(root) / "docs" / "bcds"


def document(directory: Path, branch: str) -> Path:
    # Slashes and case-insensitive filesystems make a readable prefix alone ambiguous.
    prefix = re.sub(r"[^\w-]+", "-", branch)[:48].strip("-") or "branch"
    digest = hashlib.sha256(branch.encode()).hexdigest()[:16]
    return directory / f"{prefix}-{digest}.md"


def read_document(path: Path, branch: str) -> str:
    text = path.read_text(encoding="utf-8-sig")
    if not text.startswith(f"# BCD: {branch}\n"):
        raise ValueError("BCD 与目标分支不符，请核对文档。")
    return text


def pr_number(value: str) -> int:
    number = int(value)
    if number <= 0:
        raise argparse.ArgumentTypeError("PR 编号必须是正整数。")
    return number


def branch_for_pr(directory: Path, number: int) -> str:
    matches = []
    for path in directory.glob("*.md"):
        lines = path.read_text(encoding="utf-8-sig").splitlines()
        if f"- PR: #{number}" in lines and lines[0].startswith("# BCD: "):
            branch = lines[0].removeprefix("# BCD: ")
            if path == document(directory, branch):
                matches.append(branch)
    if len(matches) != 1:
        raise ValueError(f"PR #{number} 匹配到 {len(matches)} 个 BCD，请用 --branch 指定本地分支。")
    return matches[0]


def local_branch(branch: str) -> tuple[str, str]:
    if not branch:
        raise ValueError("没有当前分支，请用 --branch 指定本地分支。")
    ref = f"refs/heads/{branch}"
    # show-ref --verify can accept the wrong case on Windows. Match the stored name.
    entry = git(
        "for-each-ref", "--count=1", "--format=%(refname)%00%(objectname)%00%(worktreepath)", ref
    )
    if not entry.startswith(ref + "\0"):
        raise ValueError(f"没有名为 {branch} 的本地分支。")
    _, head, worktree = entry.split("\0", 2)
    return head, worktree


def note(label: str, text: str) -> str:
    # Keep quoted PR references inside notes distinct from explicit --link-pr entries.
    return f"- {label}：" + "\n  ".join(text.strip().splitlines())


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    target = argparse.ArgumentParser(add_help=False)
    selection = target.add_mutually_exclusive_group()
    selection.add_argument("--branch", help="本地分支名，默认当前分支")
    selection.add_argument("--pr", type=pr_number, help="从已有 BCD 查找 PR 编号对应的本地分支")
    commands.add_parser("show", parents=[target], help="读取 BCD")
    scope = commands.add_parser("scope", parents=[target], help="确定本地审查范围，输出 JSON")
    scope.add_argument("--base", default="refs/remotes/origin/dev")
    init = commands.add_parser("init", help="新建 BCD，不覆盖已有记录")
    init.set_defaults(pr=None)
    init.add_argument("--branch")
    init.add_argument("intent", help="用户想解决的问题和期望结果，不预设实现方式")
    record = commands.add_parser("record", parents=[target], help="按阶段追加分支记录")
    record.add_argument("--intent", help="补充或更正意图")
    record.add_argument("--task", "--change", help="Agent 本轮完成的主要任务、决策和遗留问题")
    record.add_argument("--tests", help="命令、结果、覆盖范围和缺口")
    record.add_argument("--review", help="审查范围、发现和处理状态")
    record.add_argument("--quality", help="合并前核对测试、构建、审查结果和剩余风险")
    record.add_argument("--link-pr", type=pr_number, help="关联本仓库 PR 编号")
    return parser.parse_args()


def append_records(text: str, heading: str, args: argparse.Namespace) -> str:
    updates: dict[str, list[str]] = {}
    if args.link_pr is not None:
        updates[QUALITY] = [f"- PR: #{args.link_pr}"]
    for section, label, value in [
        (INTENT, "意图更新", args.intent),
        (TASKS, "主要任务", args.task),
        (QUALITY, "测试覆盖", args.tests),
        (QUALITY, "本地 PR 审查", args.review),
        (QUALITY, "合并前核对", args.quality),
    ]:
        if value and value.strip():
            updates.setdefault(section, []).append(note(label, value))
    if not updates:
        raise ValueError("请提供要追加的记录。")
    for section, lines in updates.items():
        marker = f"\n## {section}\n"
        if text.count(marker) != 1:
            raise ValueError(f"BCD 缺少或重复章节：{section}，未写入。")
        end = text.find("\n## ", text.index(marker) + 1)
        if end == -1:
            end = len(text)
        entry = heading + "\n".join(lines)
        text = text[:end].rstrip("\n") + "\n\n" + entry + "\n" + text[end:]
    return text


def write_entry(path: Path, branch: str, head: str, args: argparse.Namespace) -> None:
    timestamp = datetime.now(timezone.utc).strftime("%Y-%m-%d %H:%M UTC")
    heading = f"### {timestamp} · 分支提交 `{head}`\n\n"
    if args.command == "init":
        if not args.intent.strip():
            raise ValueError("请写明开发意图。")
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("x", encoding="utf-8") as file:
            file.write(
                f"# BCD: {branch}\n\n## {INTENT}\n\n{heading}"
                f"{note('目标', args.intent)}\n\n## {TASKS}\n\n## {QUALITY}\n"
            )
        return

    if not path.is_file():
        raise ValueError("尚未建档，请先用 init 记录开发意图。")
    # Updating a section rewrites the file; don't let two worktrees lose each other's entries.
    pending = path.with_suffix(".md.lock")
    stream = pending.open("x", encoding="utf-8")
    try:
        with stream:
            text = read_document(path, branch)
            stream.write(append_records(text, heading, args))
        pending.replace(path)
    except BaseException:
        pending.unlink(missing_ok=True)
        raise


def main() -> None:
    args = parse_args()
    directory = document_directory()
    branch = branch_for_pr(directory, args.pr) if args.pr is not None else args.branch
    if branch is None:
        branch = git("branch", "--show-current")
    path = document(directory, branch)
    if args.command == "show":
        # Merged branches can be deleted while their test and review history is still useful.
        if path.is_file():
            content = read_document(path, branch)
        else:
            local_branch(branch)
            content = "尚未建档。"
        print(path)
        print(content)
        return

    head, worktree = local_branch(branch)
    if args.command == "scope":
        if not args.base.strip():
            raise ValueError("请指定有效的审查基线。")
        base = git("rev-parse", "--verify", "--end-of-options", f"{args.base}^{{commit}}")
        scope = {
            "branch": branch,
            "head": head,
            "base_ref": args.base,
            "base": base,
            "merge_base": git("merge-base", base, head),
            "worktree": worktree or None,
            "bcd": str(path),
        }
        print(json.dumps(scope, ensure_ascii=False, indent=2))
    else:
        write_entry(path, branch, head, args)
        print(path)


if __name__ == "__main__":
    # Windows Python before 3.15 can send the local code page to PowerShell's UTF-8 pipes.
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    try:
        main()
    except (OSError, ValueError) as error:
        sys.exit(str(error))
