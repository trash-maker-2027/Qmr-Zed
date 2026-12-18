# 本地审查与复审

## 主代理：确定要审查的版本

- 指定分支就用 `scope --branch <分支>`；当前分支可省略。指定 PR 时，先核实所属仓库，用 `scope --pr <编号>` 查本地关联。缺关联时按 PR 元数据和本地历史确认来源分支、基线及提交，不能用 GitHub diff 或远端分支代替本地版本。
- 已合并导致差异为空时，可查本地对应的合并提交。只有唯一匹配、两个父提交且第二个等于本地分支顶端时，才以第一父提交为基线重建原范围。无法确定就说明缺少的信息，不猜当前分支、不把空差异当作通过。
- 只读审查不切换或重置用户分支。若没有 BCD，主代理根据已知事实补建后重新取范围。只查未提交改动时，单独指定工作区、暂存区和新文件，报告范围，不把工作区结论记为提交审查通过。

下面的变量用当前任务的实际路径和分支替换。`$baseRef` 是核实过的本地完整引用或历史提交 SHA。

```powershell
$scope = uv run --no-project $bcd scope --branch $branch --base $baseRef | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw '无法确定本地审查范围' }
uv run --no-project $bcd show --branch $scope.branch
```

**使用实际的子代理工具**（如 `spawn_agent`，优先 `fork_turns: "none"`）委派给一名未参与实现的审查者。传递工作目录、技能路径、本轮 `scope` 完整 JSON、最新用户需求和限制、上轮发现及可复现步骤，不预设审查结论。等待它实际返回。复审可用 `followup_task` 交给同一名独立审查者；不可用时新建独立审查者。工具缺失或失败时，先尝试恢复，能自查就标明自查，不能将其记为独立通过。

## 子代理：只读审查职责

以下可直接作为委派说明，附上本轮具体输入。**不派生其他代理，不改代码、BCD、索引或分支，不推送、不向托管平台发消息。**

1. 读取项目规则和 `scope.bcd` 的开发意图、验收条件及历次更新。结合用户最新指示，分清有效目标、已撤销要求和实现选择。任务摘要只是线索，不能把它当成验收依据。若文档与用户要求冲突，指出差异。
2. 校验分支和固定 SHA。检查 `merge_base..head` 的**全部**差异，包括本地未推送提交、删除行、新文件、重命名、配置和测试。结合调用方、边界条件、错误路径与原行为确认回归。不要只过滤新增行、只读统计或最后一笔提交。输出被截断时按路径和区段读完，逐一核对文件清单；无法审查的部分明确列为缺口。
3. 用 `git show <head>:<路径>` 读取固定版本，不混入当前目录或并行修改。有对应工作区时，另查 `git -C <worktree> status --short --untracked-files=all`、`diff --cached`、`diff` 和相关新文件，即使提交差异为空也要检查。未提交改动单独报告，不计入 PR。
4. 对照每项验收条件给出满足、未满足或待验证及证据。检查未要求的行为变化和测试缺口。复审还要逐项核实旧问题的原触发路径，并对完整分支检查新的回归。需要会写入工作区的测试时交由主代理在隔离环境复现。
5. 返回实际审查的分支、基线、共同祖先、顶端 SHA、覆盖路径数和未查部分；逐项列出目标依据和旧问题状态。每个可操作问题说明 P0–P3、文件与行号、触发条件、影响及修复建议。区分本次引入、既有问题和纯偏好。结论用 `findings`（有待修问题）、`incomplete`（关键证据不足或审查未完成）或 `clean`（完整审查未发现待修问题）。无发现也列出未测项。

```powershell
git log --oneline "$($scope.base)..$($scope.head)" --
git diff --no-relative --no-ext-diff --no-renames --name-status --ignore-submodules=none $scope.merge_base $scope.head --
git diff --no-relative --no-ext-diff --no-textconv --ignore-submodules=none $scope.merge_base $scope.head --
```

## 主代理：记录结果并继续

核对返回版本、目标和文件覆盖是否完整，缺项请审查者补齐。用实际子代理标识和**派发时**的 `review_key` 记录，不要把旧结论套在新范围上。

```powershell
uv run --no-project $bcd review --branch $scope.branch --base $scope.base_ref --expect-scope $scope.review_key --reviewer $agentId --verdict $verdict --goals $goalEvidence --review $findings
```

`review` 只记录委派结果，不会启动子代理；本地脚本能验证版本，不能证明某位审查者确实执行过任务。`record --review` 仅作普通审查笔记。目标、基线或提交变化后必须重新取 `scope` 并委派，不能只刷新键值。用户只要求审查时，到报告结论为止。

完整开发中，有问题就由主代理修复、补测、提交、推送并再审。没有新提交但需要澄清时，先核对证据再复审，避免机械重复。最后用 `scope --branch $branch --base $baseRef --require-clean-review` 检验本轮记录；这不代表 CI 通过、远端一致或已获准合并。
