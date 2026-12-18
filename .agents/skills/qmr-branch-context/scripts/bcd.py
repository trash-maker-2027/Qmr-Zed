"""管理 docs/bcds/ 下的本地分支记录，不切换分支、不访问远端。"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path
from time import gmtime, strftime

INTENT = "开发意图"
TASKS = "Agent 任务记录"
QUALITY = "合并前质量记录"


def project() -> dict:
    path = Path(__file__).resolve().parents[1] / "project.json"
    if not path.exists():
        return {}
    settings = json.loads(path.read_text(encoding="utf-8-sig"))
    if not isinstance(settings, dict) or any(
        not isinstance(settings.get(key), str) or not settings[key].strip()
        for key in ("base", "repository")
    ):
        raise ValueError("project.json 需要指定 repository 和 base。")
    return settings


def git(*args: str) -> str:
    result = subprocess.run(["git", *args], check=False, capture_output=True, encoding="utf-8")
    if result.returncode:
        raise ValueError(result.stderr.strip() or f"git {' '.join(args)} 失败")
    return result.stdout.rstrip("\r\n")


def document_directory() -> Path:
    # Git lists the main worktree first. Keep notes there even if a temporary worktree is removed.
    primary = git("worktree", "list", "--porcelain", "-z").partition("\0\0")[0].split("\0")
    root = primary[0].removeprefix("worktree ")
    if "bare" in primary:
        root = git("rev-parse", "--show-toplevel")
    directory = Path(root) / "docs" / "bcds"
    if directory.resolve() != Path(root).resolve() / "docs" / "bcds":
        raise ValueError("docs/bcds 指向其他位置，请核对实际目录。")
    return directory


def document(directory: Path, branch: str) -> Path:
    # Slashes and case-insensitive filesystems make a readable prefix alone ambiguous.
    prefix = re.sub(r"[^\w-]+", "-", branch)[:48].strip("-") or "branch"
    digest = hashlib.sha256(branch.encode()).hexdigest()[:16]
    return directory / f"{prefix}-{digest}.md"


def ensure_private(path: Path) -> None:
    # A generic checkout may have neither the skill nor ignore rules on its main branch.
    root = path.parents[2]
    relative = path.relative_to(root).as_posix()
    names = [relative, relative + ".lock"]
    if git("-C", str(root), "ls-files", "--", *names):
        raise ValueError("BCD 或锁文件已被 Git 跟踪，不能写入本地记录。")

    # A tracked .gitignore can disappear on checkout. Keep exact rules in the shared
    # Git directory even when the current branch already ignores these files.
    exclude = Path(
        git("-C", str(root), "rev-parse", "--path-format=absolute", "--git-path", "info/exclude")
    )
    if exclude.is_symlink():
        raise ValueError("Git 的本地排除文件是符号链接，请先核对。")
    rules = exclude.read_bytes().splitlines() if exclude.exists() else []
    expected = [f"/{name}".encode() for name in names]
    missing = [rule for rule in expected if rule not in rules]
    if missing:
        exclude.parent.mkdir(parents=True, exist_ok=True)
        with exclude.open("ab") as stream:
            stream.write(b"\n" + b"\n".join(missing) + b"\n")
    path.parent.mkdir(parents=True, exist_ok=True)
    result = subprocess.run(
        ["git", "-C", str(root), "check-ignore", "-z", "--stdin"],
        check=False,
        input="\0".join(names) + "\0",
        capture_output=True,
        encoding="utf-8",
    )
    if result.returncode or result.stdout.split("\0") != [*names, ""]:
        raise ValueError(result.stderr.strip() or "未能保护 BCD 或锁文件，未写入记录。")


def read_document(path: Path, branch: str) -> str:
    if path.is_symlink():
        raise ValueError("BCD 是符号链接，请核对目标文件。")
    text = path.read_text(encoding="utf-8-sig")
    if not text.startswith(f"# BCD: {branch}\n"):
        raise ValueError("BCD 与目标分支不符，请核对文档。")
    return text


def pr_number(value: str) -> int:
    number = value.removeprefix("#")
    if not re.fullmatch("[1-9][0-9]*", number):
        raise argparse.ArgumentTypeError("PR 编号必须是正整数。")
    return int(number)


def branch_for_pr(directory: Path, number: int) -> str:
    matches = []
    for path in directory.glob("*-????????????????.md"):
        if path.is_symlink() or not path.is_file():
            continue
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


def changed_path_count(merge_base: str, head: str) -> int:
    changes = git(
        "diff",
        "--no-relative",
        "--no-ext-diff",
        "--no-renames",
        "--name-only",
        "-z",
        "--ignore-submodules=none",
        merge_base,
        head,
        "--",
    )
    return changes.count("\0")


def review_scope(
    branch: str, head: str, worktree: str, path: Path, base_ref: str | None, text: str
) -> dict:
    if base_ref is None:
        base_ref = "refs/remotes/origin/" + project().get("base", "HEAD")
    if not base_ref.strip():
        raise ValueError("请指定有效的审查基线。")
    base = git("rev-parse", "--verify", "--end-of-options", f"{base_ref}^{{commit}}")
    merge_base = git("merge-base", base, head)
    count = changed_path_count(merge_base, head)
    # Tasks, tests and delivery notes can arrive while a reviewer is working. A changed
    # requirement, on the other hand, invalidates the review even if the code didn't move.
    intent = text.partition(f"\n## {INTENT}\n")[2].partition("\n## ")[0].strip()
    identity = json.dumps([branch, base_ref, base, merge_base, head, intent]).encode()
    key = hashlib.sha256(identity).hexdigest()
    verdict = "unreviewed"
    for line in reversed(text.splitlines()):
        if line.startswith("- 本地 PR 审查："):
            break
        match = re.fullmatch(
            r"- 独立审查结果：(clean|findings|incomplete) · ([0-9a-f]{64}) · (.+)", line
        )
        if match:
            verdict = match[1] if match[2] == key else "stale"
            break
    return {
        "branch": branch,
        "head": head,
        "base_ref": base_ref,
        "base": base,
        "merge_base": merge_base,
        "worktree": worktree or None,
        "bcd": str(path),
        "changed_files": count,
        "review_key": key if intent else None,
        "review_status": verdict if count else "empty",
    }


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    target = argparse.ArgumentParser(add_help=False)
    selection = target.add_mutually_exclusive_group()
    selection.add_argument("--branch", help="本地分支名，默认当前分支")
    selection.add_argument("--pr", type=pr_number, help="从已有 BCD 查找 PR 编号对应的本地分支")
    commands.add_parser("show", parents=[target], help="读取 BCD")
    comparison = argparse.ArgumentParser(add_help=False, parents=[target])
    comparison.add_argument("--base", help="基线引用或 SHA，默认用项目配置或 origin/HEAD")
    scope = commands.add_parser("scope", parents=[comparison], help="确定本地审查范围，输出 JSON")
    scope.add_argument(
        "--require-clean-review", action="store_true", help="需要当前范围的独立审查通过记录"
    )
    review = commands.add_parser(
        "review", parents=[comparison], help="主代理记录独立子代理实际返回的审查结果"
    )
    review.add_argument("--expect-scope", required=True, help="派发审查时 scope 返回的 review_key")
    review.add_argument("--reviewer", required=True, help="独立审查子代理的标识")
    review.add_argument("--verdict", required=True, choices=["clean", "findings", "incomplete"])
    review.add_argument("--goals", required=True, help="各验收项的结论和依据")
    review.add_argument("--review", required=True, help="完整差异、回归、旧问题处理状态和未测项")
    init = commands.add_parser("init", help="新建 BCD，不覆盖已有记录")
    init.set_defaults(pr=None)
    init.add_argument("--branch")
    init.add_argument("intent", help="用户想解决的问题和期望结果，不预设实现方式")
    record = commands.add_parser("record", parents=[target], help="按阶段追加分支记录")
    record.add_argument("--expect-head", help="提交 SHA 不符时不写入")
    record.add_argument("--intent", help="补充或更正意图")
    record.add_argument("--acceptance", help="可验证的验收条件和明确排除项")
    record.add_argument("--task", "--change", help="Agent 本轮完成的主要任务、决策和遗留问题")
    record.add_argument("--commit", help="已完成的提交及摘要")
    record.add_argument("--push", help="推送目标和远端核对结果")
    record.add_argument("--pr-update", help="创建或更新 PR 的结果")
    record.add_argument("--tests", help="命令、结果、覆盖范围和缺口")
    record.add_argument("--ci", help="CI 检查和远端反馈")
    record.add_argument("--review", help="一般审查笔记，不代替独立审查")
    record.add_argument("--quality", help="合并前核对测试、构建、审查结果和剩余风险")
    record.add_argument("--link-pr", type=pr_number, help="关联本仓库 PR 编号")
    return parser.parse_args()


def append_records(text: str, heading: str, args: argparse.Namespace) -> str:
    updates: dict[str, list[str]] = {}
    if args.link_pr is not None and f"- PR: #{args.link_pr}" not in text.splitlines():
        updates[QUALITY] = [f"- PR: #{args.link_pr}"]
    for section, label, value in [
        (INTENT, "意图更新", args.intent),
        (INTENT, "验收条件", args.acceptance),
        (TASKS, "主要任务", args.task),
        (TASKS, "提交", args.commit),
        (TASKS, "推送", args.push),
        (TASKS, "PR 进展", args.pr_update),
        (QUALITY, "测试覆盖", args.tests),
        (QUALITY, "CI", args.ci),
        (QUALITY, "本地 PR 审查", args.review),
        (QUALITY, "合并前核对", args.quality),
    ]:
        if value and value.strip():
            updates.setdefault(section, []).append(note(label, value))
    if not updates and args.link_pr is None:
        raise ValueError("请提供要追加的记录。")
    return append_sections(text, heading, updates)


def append_sections(text: str, heading: str, updates: dict[str, list[str]]) -> str:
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


def append_review(text: str, heading: str, scope: dict, args: argparse.Namespace) -> str:
    if not scope["review_key"] or scope["review_key"] != args.expect_scope:
        raise ValueError("目标、基线或分支提交已变化，不能沿用这轮审查。")
    reviewer = args.reviewer.strip()
    if (
        not reviewer
        or len(reviewer.splitlines()) != 1
        or reviewer.lower() in {"self", "main", "/root", "主代理"}
    ):
        raise ValueError("请填写实际参与审查的独立子代理标识。")
    if not args.goals.strip() or not args.review.strip():
        raise ValueError("请记录目标核对依据和审查结论。")
    if not scope["changed_files"] and args.verdict == "clean":
        raise ValueError("提交差异为空，不能记录独立审查通过。")
    summary = (
        f"{scope['base_ref']} {scope['base']}，{scope['merge_base']}..{scope['head']}，"
        f"{scope['changed_files']} 个路径：{args.review}"
    )
    return append_sections(
        text,
        heading,
        {
            QUALITY: [
                note("目标核对", args.goals),
                note("本地 PR 审查", summary),
                note("独立审查结果", f"{args.verdict} · {args.expect_scope} · {reviewer}"),
            ]
        },
    )


def write_entry(path: Path, branch: str, head: str, args: argparse.Namespace) -> None:
    timestamp = strftime("%Y-%m-%d %H:%M:%S UTC", gmtime())
    heading = f"### {timestamp} · 分支提交 `{head}`\n\n"
    if args.command == "init":
        if not args.intent.strip():
            raise ValueError("请写明开发意图。")
        ensure_private(path)
        with path.open("x", encoding="utf-8") as file:
            file.write(
                f"# BCD: {branch}\n\n## {INTENT}\n\n{heading}"
                f"{note('目标', args.intent)}\n\n## {TASKS}\n\n## {QUALITY}\n"
            )
        return

    if not path.is_file():
        raise ValueError("尚未建档，请先用 init 记录开发意图。")
    if args.command == "record" and args.expect_head is not None and args.expect_head != head:
        raise ValueError(f"分支 {branch} 的提交已变化，请重新核对。")
    ensure_private(path)
    # Updating a section rewrites the file; don't let two worktrees lose each other's entries.
    pending = path.with_suffix(".md.lock")
    stream = pending.open("x", encoding="utf-8")
    try:
        with stream:
            text = read_document(path, branch)
            if args.command == "review":
                scope = review_scope(branch, head, "", path, args.base, text)
                stream.write(append_review(text, heading, scope, args))
            else:
                stream.write(append_records(text, heading, args))
            if local_branch(branch)[0] != head:
                raise ValueError("记录期间分支提交有变，请重新核对。")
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
        text = read_document(path, branch) if path.is_file() else ""
        scope = review_scope(branch, head, worktree, path, args.base, text)
        if args.require_clean_review and scope["review_status"] != "clean":
            raise ValueError(f"当前范围没有通过独立审查：{scope['review_status']}")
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
