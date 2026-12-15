---
name: qmr-branch-context
description: 在 QMR Zed 开新分支开发、继续工作、补测、交接、提 PR、review 分支或 PR、准备合并或执行 merge 时主动使用。维护本地 BCD（Branch Context Doc），开发前记录用户意图，开发中记录 Agent 主要任务，合并前汇总测试和本地审查结果。仅讨论 Git 用法时不建档。
---

# 分支开发与本地 PR 审查

遵循仓库的 `AGENTS.md` 和 `.rules`。每个本地分支一份 Markdown，统一放在主工作区的 `docs/bcds/`，同一仓库的 worktree 共用。用 `show` 查看路径和内容，不提交、不上传 BCD。历史记录只作参考，以用户当前要求和实际代码为准，不记录凭据、完整对话或大段日志。

在仓库根目录运行 [bcd.py](scripts/bcd.py)。下文是 PowerShell 示例，按实际任务替换意图、记录和编号；有 Python 3.9+ 时也可用 `python -X utf8` 代替 `uv run --no-project`。默认操作当前分支，指定其他分支时在子命令后加 `--branch 分支名`。

```powershell
$bcd = Join-Path (git rev-parse --show-toplevel) '.agents/skills/qmr-branch-context/scripts/bcd.py'
```

## 开发前：记录用户意图

1. 用户要求开分支开发时，先用 `git status --short --branch` 检查工作区。对功能、修复和维护分支，执行 `git fetch origin dev`，成功后从最新的 `origin/dev` 建分支（`git switch --no-track -c $branch origin/dev`）。保留无关改动，必要时用独立 worktree。
2. **切到新分支后、第一次修改前**，立即用 `init` 写下用户想解决的问题、期望的效果和明确的边界。保留想法本身，不把 Agent 选定的实现方式写成用户要求。不确定的部分注明待确认。仅讨论方案时不擅自建分支。
3. 继续工作时先 `show`，对照当前提交、工作区和未解决的问题。旧分支缺 BCD 就按已知事实补建，无法确认原始意图时注明来源。重复 `init` 不覆盖历史，需求变化用 `record --intent` 补充。

```powershell
uv run --no-project $bcd init '修复 Windows 终端中文输入重复的问题，保留现有快捷键行为。'
uv run --no-project $bcd show
```

## 开发中：记录 Agent 的主要任务

每完成一项主要任务就用 `record --task` 追加摘要，不要等到准备合并才回忆。写清哪个 Agent 做了什么、影响哪些模块、关键决策和结果。暂停或交接前补上未完成的事项。按任务概括，不逐条抄录命令。

测试或审查有结果时，分别用 `--tests`、`--review` 记录到质量章节。用户提供或经授权创建本仓库 PR 后，用 `--link-pr` 关联已确认的编号，便于离线查找。

```powershell
uv run --no-project $bcd record --task 'Codex：定位到终端重复处理输入法提交事件，调整事件分发；快捷键还需回归验证。'
uv run --no-project $bcd record --link-pr 42
```

## 本地审查与合并前的质量记录

### 确定本地目标

- 指定分支就用 `scope --branch 分支名`，当前分支用 `scope`。只给 PR 号或链接时，确认属于 `trash-maker-2027/Qmr-Zed`，用 `scope --pr 42` 查本地关联。
- 基线默认用本地的 `refs/remotes/origin/dev`；目标不同（如发版到 main）用 `--base refs/remotes/origin/main` 指定。
- 旧 PR 没有关联记录，或已经合入基线导致差异为空时，查本地合并历史，例如 `git log refs/remotes/origin/dev --merges --format='%H %P %s' --grep='^Merge pull request #42 from trash-maker-2027/'`。若唯一匹配的合并提交有两个父提交，且第二个与对应本地分支顶端一致，用第一个父提交作基线：`scope --branch $branch --base $firstParent`。
- 不能唯一确定时请用户指明本地分支或基线。不要猜当前分支、改用远程分支或读取 GitHub diff 代替，也不要把空差异当作审查通过。

审查和合并前核对都先确定目标、读取 BCD。以下示例使用当前分支；根据上面的规则给 `scope` 加参数，后续沿用返回的分支和 SHA。若没有 BCD，先用 `init --branch $scope.branch '已知意图或来源说明'` 补建。

```powershell
$scope = uv run --no-project $bcd scope | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw '无法确定本地分支和基线' }
uv run --no-project $bcd show --branch $scope.branch
```

### 用户要求审查分支或 PR 时

审查共同祖先到本地分支顶端的实际差异，包括尚未推送的提交。查看受影响的调用方和测试，不能只看摘要或上次结论。

```powershell
git log --oneline "$($scope.base)..$($scope.head)" --
git diff --stat $scope.merge_base $scope.head --
git diff $scope.merge_base $scope.head --
```

用 `git show <head>:<路径>` 读取目标版本，别把当前目录当作另一个分支。若 `$scope.worktree` 存在，用 `git -C $scope.worktree status --short --untracked-files=all` 检查该工作区，并在同一目录核对 `git diff --cached`、`git diff` 和相关新文件。未提交的改动单独报告，不算进 PR；即使提交差异为空也要核对工作区。

需要单独测试该提交时，可在临时 worktree 检出固定的 SHA，结束后仅清理自己创建的干净 worktree。不要为审查切换或重置用户的分支，也不要暂存用户的改动。审查请求本身不授权修改代码、推送或向 GitHub 发布评论。

对照开发意图，优先报告可复现的问题，标明严重程度、文件与行号、触发条件、影响和修复建议。无发现也说明测试缺口。记录实际审查的基线、提交范围、测试和结论；复审时逐项注明已修复、仍存在或待验证。说明审查针对本地版本，不能据此断言远端状态。

```powershell
uv run --no-project $bcd record --branch $scope.branch --review "$($scope.base_ref) $($scope.base)，$($scope.merge_base)..$($scope.head)：…" --tests '…'
```

### 合并前：汇总实际验证结果

用户要求准备合并、判断能否合并或执行 merge 时，**在合并前**把核对结果写入待合并分支的 BCD，不要写到接收改动的 `dev` 或 `main` 分支。

- 对照待合并的提交和工作区，区分纯提交与含未提交改动的测试结果。代码有变化时，核查旧结果是否仍然适用，必要时补测。
- 用 `--tests` 记录实际运行的命令、环境、结果、覆盖场景与缺口。未运行的测试写明原因；只有实测才写覆盖率。
- 用 `--quality` 汇总构建、静态检查、手动验证、CI 和本地 PR 审查的已有结果，列明未解决的问题、未验证项与风险。不要把缺少记录当成通过。记录本身不执行合并。

```powershell
uv run --no-project $bcd record --branch $scope.branch --tests '…' --quality '…'
```

合并后即使本地分支已删除，仍可用 `show --branch 分支名` 或 `show --pr 编号` 读取历史记录。没有本地分支时不能据此继续审查或追加结果。
