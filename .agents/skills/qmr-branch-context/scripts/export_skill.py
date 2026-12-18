"""将项目内的公共流程导出为独立的 branch-workflow，不复制项目配置和本地记录。"""

import argparse
import sys
from pathlib import Path

SOURCE = Path(__file__).resolve().parents[1]
FILES = (
    "SKILL.md",
    "agents/openai.yaml",
    "references/delivery.md",
    "references/review.md",
    "scripts/bcd.py",
    "scripts/github_pr.py",
)


def portable(path: str) -> str:
    text = (SOURCE / path).read_text(encoding="utf-8")
    if path == "SKILL.md":
        return text.replace("name: qmr-branch-context\n", "name: branch-workflow\n", 1)
    if path == "agents/openai.yaml":
        return text.replace('display_name: "QMR ', 'display_name: "', 1)
    return text


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="目标 skills 目录，不覆盖已有安装")
    parser.add_argument("--check", action="store_true", help="只核对已导出的内容")
    args = parser.parse_args()
    target = args.directory / "branch-workflow"
    contents = {name: portable(name) for name in FILES}
    if args.check:
        if (target / "project.json").exists():
            raise ValueError("通用版不应带有项目配置。")
        for name, content in contents.items():
            if (target / name).read_text(encoding="utf-8") != content:
                raise ValueError(f"通用版内容不一致：{name}")
    else:
        target.mkdir(parents=True, exist_ok=False)
        for name, content in contents.items():
            path = target / name
            path.parent.mkdir(exist_ok=True)
            with path.open("x", encoding="utf-8", newline="\n") as file:
                file.write(content)
    print(target)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    try:
        main()
    except (OSError, ValueError) as error:
        sys.exit(str(error))
