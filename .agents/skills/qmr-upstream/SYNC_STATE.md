# 上游跟进记录

## 当前状态

```text
last_reviewed_sha: 19a29e344f5a187606f8ee865563b26dd458bfc3
last_ported_sha: 3db79f291a3d326ab8589d1aa6a81f87300154bb
merge_base_sha: 26363aabdb31a0c016728634202e1ad5067033aa
updated_at: 2026-12-18
```

## 2026-12-18 双仓同步

以 `origin/dev@289aaa88d0` 为基线，连续核对至 [`19a29e344f`](https://github.com/zed-industries/zed/commit/19a29e344f5a187606f8ee865563b26dd458bfc3)。
[Zed 逐项记录](reviews/2026-12-18-19a29e344f.md) 覆盖 116 个新提交、16 个历史挂起项及另外 8 个前置提交。
新增范围移入 53 项，历史挂起中移入 14 项，连同前置共移入 75 个不同提交。最新移植为 #68360；
之后的 #68340 仅涉及已移除的 DAP。#67489 的服务端表已不在本项目，原挂起项只保留 #66287。

[GPUI 逐项记录](reviews/2026-12-18-gpui-d515a5c87e.md) 单列 263 项。
组织库 [PR #1](https://github.com/trash-maker-2027/Qmr-GPUI/pull/1) 已合并到 `dev` [`821ab22bd8`](https://github.com/trash-maker-2027/Qmr-GPUI/commit/821ab22bd870997e7f8a01543cd69d7872a7d77a)，包含上游 [`d515a5c87e`](https://github.com/zed-industries/gpui/commit/d515a5c87e7c46db8db2478ec22cfea301f6e549)。
8 个直接依赖及锁文件中 20 个包固定为 [`ccdcfdc600`](https://github.com/trash-maker-2027/Qmr-GPUI/commit/ccdcfdc6009be59bbf77ddb298525ede8421e07a)。原有键盘输入、窗口退出、
应用字体与旧按键别名继续使用。QMR 在 `eef3373d1f` 已移除通话与屏幕共享，旧的采集接口不再构成升级前置。

本轮保留 QMR 的逐屏终端通知、扩展独立授权和发布政策。Unix 远端命令改用一次性引用，
连接不支持该协议的服务端时需先升级。下方较早记录描述当时的仓库状态；同一 SHA 以最新条目为准。

## 2026-12-13 GPUI 拆分

本次以 `origin/dev@7341f6944480e3cd899c2a18e21376159815a13f` 为起点，仅同步拆分需要的改动。
`last_ported_sha` 记录最近移植的 Zed 提交 #68131。保留仓库中上次连续评审的
`last_reviewed_sha`，下次盘点仍从该处开始，避免遗漏这次未同步的编辑器改动。

| 仓库 | 基线与迁移结果 |
|---|---|
| Qmr-Zed | #68052、#68131 改用组织仓库，8 个直接依赖和锁文件中的 19 个包来自同一提交。`gpui_tokio`、`http_client_tls`、字体资源及 GitHub 下载仍在编辑器。 |
| Qmr-GPUI | [官方基线 `66c3bc717f`](https://github.com/zed-industries/gpui/commit/66c3bc717f3930b216031296cecaadd5b5f78767) → [组织版本 `1c184b4e7f`](https://github.com/trash-maker-2027/Qmr-GPUI/commit/1c184b4e7f071d0aa663066f82081a0603e6c9f8)。保留原生 Windows 输入、窗口退出时机、应用字体、逐字形颜色及测试隔离。 |

GPUI 单独跟进上游。这次没有合入 `b0c463b31c` 相对基线的 57 个后续提交；
其中 [GPUI #401](https://github.com/zed-industries/gpui/pull/401) 移除了协作仍需的屏幕共享接口。
后续更新先核对 `livekit_client` 和窗口共享入口，不要直接跟随 `main`。校验当前分支用
`python .agents/skills/qmr-upstream/scripts/upstream_status.py --mode gpui --target HEAD`。

本次已处理原有 34 个挂起项中的 18 项。下表保留历史判断，最新结果见同一 SHA 的后续记录；
尚未完成的 16 项列在[挂起](#挂起)。

### 拆分验证

- Qmr-GPUI：从组织分支单独检出，Windows 工作区 835 项测试、81 项文档测试通过。
  追踪状态与基准测试并发运行 35 轮，另用 20 个种子检查窗口与键盘输入。全特性 Clippy 通过。
- Qmr-Zed：在没有相邻 GPUI 仓库的检出中，用 `cargo build --locked` 构建 Windows
  编辑器、CLI 和远程服务，三者报告的提交一致。全工作区编译检查、`./script/clippy`、
  ConPTY 往返、字体覆盖、Markdown 预览和诊断块布局回归通过。项目与工作树集成测试通过 488 项。
- 在原 `origin/dev` 上复现了 7 个既有测试问题。单独调整了紧凑目录树的滚动前提、
  中文文案、模拟扩展安装和禁用内置 AI 的断言，未改变应用的语言和 AI 策略。
- Windows 上交叉检查了 Linux 编辑器和 CLI（GNU）、远程服务（musl）、GPUI 的
  X11、Wayland、Web 和 macOS 后端。X11 图标由构建脚本的生成函数单独生成；
  Apple 检查使用库自带的文档着色器占位文件。未在 Linux 或 macOS 上运行桌面应用，
  未实测 Metal、屏幕共享或 Nix 打包。

## 2026-12-06 同步范围

本轮已核对 `4a587c2f844b5c17722844412e7441d64ca085f4` 之后的 68 个提交，并复查历史挂起项。本次从 `origin/dev@d65e0fd08435df819dc0cc52dccea6a264a0d08f` 移植 20 项独立改动、27 项适配改动及 #67661 的标签复用，共 48 个不同的上游提交。#67872 已计入适配项。 [移植前逐项核对清单](reviews/2026-12-06-344bcda06a.md)

Windows 安装快捷方式和运行进程使用同一 QMR 渠道标识。ConPTY 构建与打包沿用 x86_64 发行入口，按宿主架构放置 OpenConsole。资源授权覆盖保留的 Node/npm、扩展、语言服务器、格式化与远程开发调用。异步创建窗口保留工作区终端逐屏通知及关闭时取消待建窗口的行为。

#67824 包含 #67659 中图片查看器的共享占用逻辑，图集分配与显存回收仍需跟进。#67860 借用了 #66287 的启动身份登记，工作区终端仍使用 QMR 的通知策略。基准通过 `gpui_platform` 的 `realistic_ui` 和 `dashboard_table` Cargo 入口运行。上游比较脚本还依赖 QMR 缺少的 `primitives` 基准和两份修订完全匹配的测试夹具。

## 2026-12-06 验证

RPC 认证的 4 项原有测试通过。用移植前的 `auth.rs` 与 `rsa 0.9.10`、移植后的实现与 `rsa 0.10.0` 编译独立兼容性程序，分别用两版交换编码公钥并验证 V0、V1 密文，旧加密新解密和新加密旧解密四种组合均通过。Windows 和 Linux x86_64 的编辑器正常依赖树均通过 `rpc` 使用 `rsa 0.10.0`。

| 核验范围 | 结果 |
|---|---|
| Windows 应用及 CLI | `cargo build --locked -p zed -p cli` 通过。单实例 IPC 转发文件夹而不代答打开偏好的回归通过。四个渠道的 AppUserModelID 与安装脚本逐一匹配。本地构建的 ConPTY DLL 和两个 OpenConsole 宿主均为 1.25.2611.09001。 |
| Windows 库测试 | 26 个 crate 合计 3,300 项通过、4 项按仓库标记忽略。初次整跑有两个主题测试错误地按绘制片段数量或裁剪宽度识别边框与滑块。按实际笔画和控件边界修正后，完整复跑 `ui`（94 项）和 `markdown_preview`（39 项）通过，合计数以各 crate 最终结果为准。 |
| 项目、远程与终端 | 搜索限额的两项集成回归通过。另有 9 项定向测试覆盖远端审批、持久化、队列和补全日志。终端的单屏与双屏通知撤回分别通过 20 个 GPUI 调度种子。WSL 与容器的授权弹窗标识目标环境。 |
| Linux、macOS、Web | Linux x86_64 虚拟机实际运行 10 项 Node 子进程测试，全部通过，使用模拟的 Node/npm 可执行文件。Linux musl 的 Wayland/X11 测试目标、WGPU 基准测试目标、macOS ARM64 的 Metal 基准测试目标及单线程 WebAssembly 后端编译通过。macOS 交叉检查使用了已有的 Metal 着色器输入。 |
| GPUI 基准与静态检查 | Windows release-fast 下运行 `realistic_ui`、`dashboard_table` 共 18 个场景，均通过冒烟验证。GPUI 开启 `bench-support` 的库测试 486 项通过、2 项忽略，并用 24 个测试线程完整复跑三次。仓库 `./script/clippy` 覆盖 52 个 crate，release、all-targets、all-features 全部通过。 |

本轮未制作安装包。安装后的任务栏实际分组、Metal/WGPU 的真机 GPU 计时仍待平台实测。全仓 `cargo fmt --all -- --check` 的剩余差异位于基线已有的 `editor/src/code_lens.rs` 与 `project_panel/src/project_panel.rs`。

## PR #24 审查修复

审查基线为 `adcc724619`。以下修复针对同步后的 fork 行为。

| 审查项 | fork 修订 | 回归覆盖 |
|---|---|---|
| 1. 单文件差异切换基准 | `034eb0cd8b`、`2158979fdd` | 唯一标签从未暂存切到已暂存，关闭时可以保存、放弃或取消。核对重新打开的内容、磁盘和 Git 索引，并覆盖普通编辑器共享缓冲区、外部删除文件后整窗关闭及批量放弃。 |
| 2. 冷启动权限解析 | `3d85e302e9`、`8aca408189`、`2c31fcad18` | 用户、全局与主机设置首次解析失败时，暂停命令执行及资源管理。有有效快照时沿用该快照，修复配置后恢复。回归检查获取次数、已安装资源的命令及修复后的执行结果。远程项目在首次握手检查服务端能力，并在重连后同步当前策略。 |
| 3. 持久化所选授权 | `8e60670714`、`4038728b8f`、`2ba3c6b19e` | 在目标设置文件内修改选中的资源或命令，保留基础管理策略、配置档、规则顺序、相邻规则的 JSONC 注释及未知字段。 |
| 4. SSH 授权弹窗 | `92862440e5`、`4d4fc00624` | 服务端发起审批时确认主机规则继承关系，桌面在显示和点击永久选项时检查当前配置。主机覆盖资源列表（含空数组）、配置层遮蔽规则或旧服务端未声明支持时，仅提供单次选择。 |
| 5. 关闭最后窗口时排队开窗 | `72ec53f4d8` | 关闭回调中排队创建替代窗口时等待创建结果。覆盖成功、创建失败、取消、显式退出模式及实际退出调用次数。 |

新服务端在收到桌面的首份设置快照前暂停受控操作。旧桌面如果始终未发送快照，操作会持续暂停。新桌面与旧服务端连接时，若桌面冷启动无法载入策略，握手会提示修复配置或升级服务端。

Windows 应用、CLI 和远程服务端均已构建。9 个相关 crate 的库测试共 1,303 项通过，4 项按仓库标记忽略。首次整跑发现远程搜索测试将主机排除规则写入桌面同步层，`e8746e7cd0` 改用实际的主机设置入口后，68 项远程服务端测试全部通过。6 项差异标签回归各通过 20 个调度种子，4 项窗口退出回归各通过 40 个种子。11 个相关 crate 的仓库 Clippy 检查通过。WebAssembly 单线程及多线程 GPUI 后端均通过编译检查。SSH 使用模拟传输和独立的桌面、服务端上下文验证，macOS 未进行原生窗口测试。

## 2026-12-03 核对与验证

上轮核对 `f126950f9d3b62666f97437ae5d4ccac2272c4db` 至 `4a587c2f844b5c17722844412e7441d64ca085f4`（不含起点），共 194 项。109 项已移植、1 项部分移植、1 项由后续实现覆盖、1 项已有等效行为、54 项不适用、28 项挂起。该范围内有 29 个待续 SHA，含部分移植的剩余工作。[逐项核对清单](reviews/2026-12-02-4a587c2f84.md)

fork 对照提交为 `437b5245a991c41f4ddcc5fc8e779863079815a9`。共同祖先至本轮起点共 555 个提交，历史记录映射了 117 条移植，其余未逐项核对。下表开头保留原种子记录。

### 验证结果

| 范围 | 验证结果 |
|---|---|
| Windows 应用及 CLI | `cargo check --locked -p zed -p cli` 通过。通过仓库的 `./script/clippy` 检查本批相关 crate，包括 release、全部 target 和 feature。构建脚本在 Clippy 输出目录中提示缺少 ConPTY 分发文件，本轮没有制作安装包。 |
| Windows 单元测试 | 30 个 crate 合计 4,231 项通过，4 项按仓库标记忽略。首次整跑发现两项测试夹具与 fork 不匹配。修正后完整复跑 `file_finder`（92 项）与 `git_ui`（192 项）均通过，计数以各 crate 最终结果为准。 |
| 远程开发、协作与数据库 | 项目和远程服务端的 11 项定向集成测试通过。运行协作服务端的 2 项 SQLite 事务回归测试和 `sqlez` 的 21 项单元测试，均通过。 |
| GPUI 跨平台检查 | Linux musl 的 Wayland/X11 与 WGPU、macOS ARM64 的 Apple 字体与运行时着色器、WebAssembly 单线程 Web 后端均通过编译检查。另执行 4 项 Naga 着色器验证。iOS 键盘交互、macOS 实机字体和 Linux GPU 显示尚未实测。 |

## PR #20 审查修复

| 上游改动 | fork 修订 | 回归覆盖 |
|---|---|---|
| #66953，Git blame | `694ffac052` | 未信任仓库读取原始 blob，工作树和指定版本的 blame 都禁用 textconv。受信任测试仓库继续验证转换后的行归属。 |
| #67539、#66470，GPUI 字体 | `7cfa8371b7` | 混合字体中的彩色和单色字形使用对应图集。Apple 和 Windows 仅为含 Tab 的文本缓存度量，最多各 256 项。 |
| #67315，开发容器 | `7e5a3aedaa` | 宿主机字符串初始化命令使用系统 shell，显式数组保留参数，非零退出阻止启动；容器内的字符串继续由 `/bin/sh` 执行。 |
| #67494，SQLite 降级 | `3b0b8e7928` | 用旧版插入语句验证新增可空列、默认值、必填列和 CHECK 约束，遇到无法确认兼容的列定义时触发原有回退。 |
| #61507，Git 面板 | `fb8df9ee84` | 采用 #67661 的分区多选修复。部分暂存文件的两行可分别打开对应 diff。 |
| #67428，vtsls 缩进 | `88e2d9b13f` | 工作区默认值应用根级通配规则。针对具体文件的查询使用其路径，覆盖同名文件例外和子目录设置。 |

修复后在 Windows 完成应用及 CLI 构建和 10 个相关 crate 的仓库 Clippy 检查。8 个 crate 的单元测试共 626 项通过，另有 4 项项目 blame 集成测试通过。Git 面板跨分区多选回归另以 20 个调度种子复测通过。Linux musl 和 macOS ARM64 的相关 GPUI 测试目标通过交叉编译，macOS 实机渲染未验证。Windows 构建仍有 ConPTY 文件复制警告，输出目录已有所需文件，本轮未验证全新安装包。

## 评审记录

| 日期 | 上游范围 / SHA | PR | 标题 | 决定 | fork 提交 | 备注 |
|---|---|---|---|---|---|---|
| 2026-12-02 | `f126950f9d` | #67336 | Stop two clients from fighting over one remote server | ported | `e9e564f7cd` | 种子基线（启发式探测） |
| 2026-12-02 | `merge-base..f126950f9d` 其余 | — | 未单独列出的提交 | 未评审 | — | 创建前无记录。其中 117 条已映射为 ported |
| 2026-12-03 | `f62114596325320f5af71399e441cdb76bb9473b` | #67212 | bedrock: Add support for Claude Sonnet 5.5 and Claude Haiku 5.5 | 不适用 | — | fork 无 `crates/bedrock`、`language_models` 及其注册入口。不适用于本版。 |
| 2026-12-03 | `9935ef714a27c00b1ae176b8bfdd896ece2867f0` | #66828 | gpui: Expose the desktop font scaling factor on Linux | 已移植 | `b5bf34d56b3387863d2a267168c6bb6e00f4a81b` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `b699054057010e445c419dcbd510dafa978ba13f` | #67246 | Preserve OpenAI-compatible chat completion errors | 不适用 | — | fork 无 `language_model_core::chat_completion::ResponseStreamError` 或对应聊天入口。仅改动该解析器。 |
| 2026-12-03 | `aee0381deea5ad12af534c8b57d80a55aec29437` | #67260 | copilot_chat: Offer the default model when none is marked for the picker | 不适用 | — | fork 无 `copilot_chat::get_models` 和模型选择器。缺少整个提供方。 |
| 2026-12-03 | `11c07191f2834df175c17b44fe61c1fb7b103d95` | #67259 | gpui_web: Fix keyboard occlusion and refocus on iOS | 已移植 | `9d26b7b8b3cad2df7a1a2f1b81b7e353df31634d`、`c7fb34ccf5fc8ffe02d1837c5a05f846a46c4626` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `d3bba51492c0d68d92de388204f6e257fd2b0740` | #67291 | Update ACP SDK to 5.5.1 and align Zed with schema 1.21.2 | 不适用 | — | fork 无 ACP SDK、`acp_thread` 或 v1/v2 适配器。公共侧栏的变更仅更新 ACP 表单测试，fork 侧栏测试覆盖项目和终端。无需恢复协议栈。 |
| 2026-12-03 | `2fc98e1e9b5b0fef381101f0fad2c811647c3e89` | #67306 | agent_ui: Render ACP v2 descriptions as Markdown | 不适用 | — | fork 无 `agent_ui`。公共 `CompletionDocumentation`、补全菜单和 Markdown 的新分支由 ACP 描述提供值，现有 LSP 文档仍用原有类型。无对应用户入口。 |
| 2026-12-03 | `d551a5fd50ebb12188b2b168423a0832b4d56ac6` | #67346 | Fix hashing of signed zero in Pixels, RenderGlyphParams and DocumentColor | 已移植 | `0ca0780ed12ebd92883da7d5f0cd95f17433c973`、`cd81cd126f71e734dc2049023a468857849f1dd1` | 适配 GPUI、project 的正负零键和 fork 测试夹具。 |
| 2026-12-03 | `9bf75d543485f1778362fedf27faf245146da531` | #63322 | git_ui: Preserve selected commit across graph refreshes | 已移植 | `ca52912c6f647d18da736a664aeec51f213ea63b` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `b77f61f3e39776e91b8bd723d73a5db19ea0b796` | #67229 | icons: Remove unused icons | 已移植 | `85e919cb0c91d57031102bfd05f9cb7d8780629b` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `9d1a1bf541baa812f83f6a23fe38c7e9c9228ab2` | #67315 | dev_container: Run initializeCommand when restarting a container | 已移植 | `2ef527b756b20e4b8f223ea889760ad3680c61e8` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `78edf1df9794e55b68aa1af98cd728102300859c` | #67317 | agent_ui: Search threads by their displayed title | 不适用 | — | fork 无 `agent_ui::threads_archive_view`。项目和终端的侧栏筛选未被补丁涉及。 |
| 2026-12-03 | `d5b6a7f1ec4610dd58ee71a199581eed3ac5ada0` | #67320 | git_ui: Match git graph selection colors | 已移植 | `ec9f55cfbd40a02ae22f235adba8ce45a8b17b73` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `ac22c37e8619a5b48e1b0b60822c63534c974cd0` | #67357 | agent_servers: Retry ACP initialization with v1 after a v2 decode failure | 不适用 | — | fork 无 `agent_servers::acp` 的初始化、调试日志或协议协商入口。 |
| 2026-12-03 | `c671f77ffdb5c2ad20246c72c4251ac65342827e` | #67332 | sum_tree: Insert keyed items in place | 已移植 | `c8a70ba03af12b3f9b96e844f88abd958d2777bb` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `f00a94318c059f03892e04f82343e899fbfaa844` | #67323 | gpui_wgpu: Fall back to textures on GL without shader storage | 已移植 | `fd6bce93e13663627703958cb9394aa724649716` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `3a5180211a79a6157bc774d966436c56d6c1781f` | #67115 | Bump Rust to version 1.100 | 挂起 | — | QMR 构建、协作镜像和 Nix 固定在 Rust 1.98.1。工具链升级需要独立验证整套发布构建。 |
| 2026-12-03 | `0ad670e6ea1f858b37a92c3c70f0487742d5cce5` | #67308 | ci: Use edge snapcraft version | 不适用 | — | fork 的 `qmr_release.yml` 发布 Linux tar.gz。遗留的发布工作流和 xtask 也未找到 Snap 发布步骤。此修复无对应产物。 |
| 2026-12-03 | `5dea5cab32286f8e19bd5e2894b974a36b3ed7d2` | #67360 | compliance: Explicity install default provider | 已移植 | `7b28edfd9c8d881538ba7fffb2e5e339dad30f5d` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `42033befe68c1a73378a3fc15b8680715232090b` | #67268 | Do not notify settings observers when removing a worktree without settings | 已移植 | `41591010b0235ed39d57a8244cc184c1dadc0060` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `de3827f6e91a44c52c9655e319f74e0cbea6f6eb` | #67269 | Keep local settings of remote worktrees on project updates | 已移植 | `98bba91d85b81c41c1d804e2100a63194d54aa63` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `10113795dffdde78b274c9455fc9c1f3234bf564` | #67365 | anthropic: Support per-message reasoning effort | 不适用 | — | fork 无 `anthropic`、`language_model_core`、`agent::thread` 请求链，补丁未改变普通编辑器逻辑。 |
| 2026-12-03 | `c31063a050c987da77bf48053132600b91d383b0` | #67367 | rust: Adopt `trim_{prefix,suffix}` | 挂起 | — | trim_prefix、trim_suffix 依赖 #67115 的 Rust 1.100。升级后只迁移保留的调用方。 |
| 2026-12-03 | `d9089f4eacb16779ff1aed0098c4af38bba49056` | #67261 | ui: Re-render spinner labels only as often as their glyph changes | 已移植 | `d486b868e1dc1808c27f9528de8e2e05feaca671` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `d46358213a6db8b2b45ea37f4cac8aae9e5d01ee` | #67370 | linux_sandbox: Fix network checks in sandbox | 不适用 | — | fork 缺少 `sandbox_linux/src/net.rs` 与端到端示例。其发行物中的 bubblewrap 与此独立网络实现不同。 |
| 2026-12-03 | `1a391ced25745cbc82de8169eddb0e5b36a83935` | #67277 | Fix remote completion trigger context and stale completion refreshes | 挂起 | — | 静态补丁可套用，但缺基线前 #66936（a701d985a8）的按语言服务器选择触发上下文及字符的实现。先适配多服务器逻辑，再验证远端 GetCompletions 与菜单的迟到响应。 |
| 2026-12-03 | `6501df15765d66d6c2a2b66b1eb22434ccef3f86` | #67368 | acp_thread: Normalize line endings in v2 terminal output | 不适用 | — | fork 无 ACP 终端生产入口。公共 `Terminal::replace_display_output` 调用 `write_raw_output`，并有测试约定原始 LF 的列语义。整包将改变该 API，应保留原始字节接口。 |
| 2026-12-03 | `5a63e1a9e336ed0b4c15d0215f1e7f05c6ba3dca` | #67376 | gpui: Fix unit tests building without test-support | 已移植 | `ef0c96be33e64c6b9a16ba830a0e09dbea0ddc71` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `5e407587312349c6554f28035be99eb0e85f3e90` | #66918 | sandbox: Use a native AppContainer sandbox on Windows | 不适用 | — | fork 无 `agent` 或 `sandbox` crate。CLI 是普通 qmrzed 启动入口。共享 `GrantedWritePath` 仍序列化 `on_windows_fs`，引入 CLI 启动分派或删字段均依赖恢复沙箱。打包的 Linux bwrap 是不同路径。 |
| 2026-12-03 | `a4227490e1ddd5846670e0347023c45c1d91eb61` | #67377 | gpui: Fix a panic when an animation chain gets shorter | 已移植 | `dc54d4a5a5aa4ff63ff417948d15de73f7156735` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `8057df9a20f588a7226b95223c35e07a734ac02d` | #67371 | gpui: Schedule chained animations by their own frame cap | 挂起 | — | 原补丁使用 #67261 的时限调度。该前置及 #67377 的边界修复已在本轮接入，下一批可检验动画交接、计时器替换和新段限帧。 |
| 2026-12-03 | `90549abcfd5520eaa58d135aaf97b76570a3e566` | #67222 | gpui: Keep layout nodes between frames | 挂起 | — | 恢复跨帧 Taffy 布局节点需保留 fork 的绝对坐标缓存和像素对齐，验证节点回收及祖先失效。 |
| 2026-12-03 | `e224d55b90b976b951e23e34fa1072dd7c0a839c` | #67247 | project: Fix stale completion position in remote projects | 挂起 | — | 依赖 #67277 的远程补全上下文。待协议与菜单适配后再用锚点和版本校验处理编辑期间返回的结果。 |
| 2026-12-03 | `4aa53044fd5c2e98058a8e5b893b58d34b069c70` | #67380 | ci: Build gpui unit tests without test-support | 不适用 | — | fork 的 `check_workspace_binaries` 可接入。现存 `run_tests.yml` 的 orchestrate 限定上游仓库所有者，直接移植不会在本 fork 触发该检查。与 #67376 配套。 |
| 2026-12-03 | `58fea3d33581871a2dbf94344261bea918ec6c65` | #66001 | gpui_windows: Avoid synchronous system font refresh on startup | 已移植 | `f20b68e48b5db18999d23ff0565dac9e17a6c699` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `831229fe70bbb126d49cde0b703ae6a8b25893d8` | #67403 | linux_sandbox: Allow lan connections | 不适用 | — | fork 无 `sandbox_linux::policy::NetRule` 或对应 `may_reach`，不能应用于现有代理或 bwrap 包装。 |
| 2026-12-03 | `990491f0ea12ceab57a6174436795f5819ed2c67` | #67404 | Remove vendor-specific driver version queries | 已移植 | `08566ed8c258d45808a68781fc35a18dc2026557` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `c506354e4cd62212e8f61754b9d210e0577592d0` | #67406 | Avoid packaged PowerShell in the Windows sandbox | 不适用 | — | 依赖 #66918 的 `windows_psec` 与 Agent 沙箱 shell 选择，两者均缺失。普通工作区终端的 PowerShell 发现与之独立（见 #66687）。 |
| 2026-12-03 | `168964ea32451900149b5c15ccb2d515e4ecb936` | #66869 | agent: Add thread-only picks for the model, profile and thinking effort | 不适用 | — | fork 无线程存储、模型注册和 Agent 面板。公共 visual_test_runner 修改是上游 Agent 线程夹具字段，fork 使用自己的项目/终端侧栏夹具。 |
| 2026-12-03 | `6837f17378d7aae0435f57d1acb2392be217b214` | #67390 | gpui: Apply deferred content masks during prepaint | 已移植 | `4505a58b4cb3709a6d7e9d34e7c4de2ce0446091`、`cd81cd126f71e734dc2049023a468857849f1dd1` | 沿用 fork 的延迟遍历与回归测试夹具。 |
| 2026-12-03 | `d990d327bcb2d1ea7649eb68dbc12a84e4acb59f` | #67388 | git_ui: Keep vertical padding in the wrapped panel header | 已移植 | `6b61314cb36b3b1ec209ff3893033736f35b1f93` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `79af38b26c7571fbbdf84b8dd1f19d4426e58df7` | #67223 | gpui: Keep measured layouts while their inputs are unchanged | 挂起 | — | 先接入 #67222，再按字体代际、缩放、样式及内容缓存测量并验证字形布局失效。 |
| 2026-12-03 | `90c27c388c23265be6d2fc8e62a4f8254d01707b` | #67418 | docs: Update Java requirements to JDK 25 | 已移植 | `a5b1058b062049d840a63cc9a2421d788db2a1a3` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `b67017634da06aff58bc39bbaa02e29da611e131` | #66853 | Student plan model access docs | 不适用 | — | fork 继承 `docs/src/account` 旧文案，但 README 明确主程序无内置 AI。文档补丁可应用，只适合作官方服务说明，不能作为 QMR 功能公告。 |
| 2026-12-03 | `17fe8c6117eff6078628bd703a1c4330ab4151d4` | #67414 | Bump cargo-shear to 1.14.1 | 不适用 | — | fork 的 xtask 和继承工作流仍固定 1.13.4，没有 `agent_ui_benchmarks`。可只取工具与生成工作流版本，仓库所有者过滤限制实际运行。 |
| 2026-12-03 | `2b248e607288f229695be89ca2e73face27e5c54` | #66890 | Update Student plan copy | 不适用 | — | fork 无 AI 入门、云模型提供方或 Git 面板生成提交信息入口，现有 GitPanel 处理手工提交。同名公共文件无此项增益。 |
| 2026-12-03 | `36acbc678fb90ba37f443697c26897e3262813f4` | #66797 | sandbox: Close protected-path bypasses on macOS | 不适用 | — | fork 缺少 `crates/sandbox/src/macos_seatbelt.rs` 和 Agent 沙箱策略生成器，普通终端没有对应入口。 |
| 2026-12-03 | `6673bb0138c4a4cbb3e16d62aff6a56a8ed46457` | #67382 | ci: Run sandbox tests on Windows 11 ARM | 不适用 | — | fork 无 #66918 的 sandbox crate、PSEC 分派和被测套件。现存 `run_tests.yml` 又有上游所有者限制。单移 CI 任务无法验证本版功能。 |
| 2026-12-03 | `3b6227877ba97e1a8fb1a9072b15fa9859caede0` | #67426 | Show a repository's closed checkouts in the worktree picker | 不适用 | — | fork 的 GitStore 已扫描 linked_worktrees，但 `git_ui_core` 无上游 worktree_picker，定制 `sidebar::Entry` 仅管理项目/终端。QMR 2026.12.2 主动移除了该选择器。此改动依赖 #67187。如引入需适配 Git 枚举和远程协议，单独接入现有项目菜单与窗口切换逻辑。 |
| 2026-12-03 | `05c93905c57a70f4177a59281dd096ddcaf4a3fd` | #67383 | workspace: Close multibuffers without closing their files | 已移植 | `03cdb50acdfd454aa853b3ef3cbf07c3bd51f02f`、`b69204b9f06f5a56005b83bb478fe1cd91e33688` | 单文件标签按项目路径跨窗格关闭。多缓冲区与仅有 abs_path 的 InvalidItemView 单独关闭。见对应回归测试及适配提交。 |
| 2026-12-03 | `67c513c8a17dc04f6b49f28c390305ea56fd2d8b` | #67389 | git_ui: Focus the panel when there is no repository | 已移植 | `55731395e4826f7bdcfef075952b1fc9d7338664` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `e7d533615846258688e6b8134f1f3916eb7eb7ac` | #67372 | sandbox: Let callers keep system network services out of the proxy sandbox | 不适用 | — | fork 无 `crates/sandbox` 的 Seatbelt 策略，也无 Agent/ACP 沙箱调用方，补丁中没有独立作用于普通终端的改动。 |
| 2026-12-03 | `f02fe65230545b75e18c5c36e7d6ac74ae0470e8` | #64642 | ollama: Add thinking level selection support | 不适用 | — | fork 无 `crates/ollama` 和 `language_models::provider::ollama`，没有模型选择或构造该请求的入口。 |
| 2026-12-03 | `b0e921dadc50f4030d035a3280cd8082d0be9adb` | #67424 | multi_buffer: Speed up edits in multibuffers with many files | 已移植 | `608e9221092d7fba7ada463e491c852357e20179` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `2acb26ac1acef02b535c7f64f5653439e1c747e2` | #67387 | gpui: Make frame and input latency telemetry consistent across platforms | 挂起 | — | GPU 动画帧依赖基线前 #66896。需协调各后端时钟、窗口可见状态和 fork 限帧接口后再比较延迟统计。 |
| 2026-12-03 | `aa06397a1d88189b779b3c781c3e6835aa0cb888` | #67431 | workspace: Keep pinned tabs when restoring past max_tabs | 已移植 | `0234ecb7671545d2a3bce0faaeac365c99d6960a` | 沿用 fork 的可选恢复任务，省略无对应功能的沙箱夹具。 |
| 2026-12-03 | `f614e6ed9ae658297be8d494e8a96b396a27d152` | #67374 | sum_tree: Build an empty tree in one pass when an edit fills it | 挂起 | — | 基于 #67332 的 SumTree 就地插入。本轮已移入前置，空树批量构造可在下一批验证删除项及重复键行为。 |
| 2026-12-03 | `c016f436e60bfa5105de53837935e9de94eb0867` | #67255 | markdown: Skip the window-wide refresh after parsing once the element is painted | 已移植 | `64b525c7055c32ff4b8312e6b25607d5ca2c34ed` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `0be6d5990f9f6e3917464603a99808502cc824af` | #67435 | Remove deprecated `package.authors` from Cargo manifests | 已移植 | `6a0766a05e2ccb12709c169f2a4da6324a54f015` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `335d29c6d93bccf0814e52dd1445e13c5b204e57` | #67437 | sandbox: Let embedders name the Windows sandbox launcher | 不适用 | — | fork 缺少 `sandbox::windows_psec` 和 launcher 入口，依赖上游 Windows AppContainer 实现 #66918。 |
| 2026-12-03 | `f98c2c100d217ace3ca99564cfc4573612d43d47` | #67319 | terminal: Highlight links on hover in mouse mode | 已移植 | `3ab035e2235a76502b58f5065484495d6ffb6213` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `2664a0aa1eae5dabf8f8273c03f88d53061ca7dc` | #67395 | agent: Speed up locating old text in large files | 不适用 | — | 改动限于 `agent/src/tools/edit_session/streaming_fuzzy_matcher.rs`。fork 已移除此工具，普通编辑器查找不经过该匹配器。 |
| 2026-12-03 | `fa6e2e98c703d6fa65aef299d4f07ddc28b8a466` | #67361 | gpui: Remove `.unwrap()` on every GPUI entity borrow | 挂起 | — | std::mem::DropGuard 依赖 #67115 的 Rust 1.100，当前 GpuiBorrow 仍使用 Option<Lease<T>>。 |
| 2026-12-03 | `77228009dd267dcf8ab9a20eef5802b2a8ea4afa` | #67443 | gpui: Add BoundsTree test suite | 挂起 | — | 需先适配 #66810 的 PrimitiveKind 绘制顺序，再将测试与后续 #67446 对齐并验证内阴影。 |
| 2026-12-03 | `ced6b5e2cd906fc432b98965572e2bac674647ab` | #67258 | bedrock: Rework the provider around run-time model discovery | 不适用 | — | fork 删除 Bedrock、language_models 和模型设置模块。Cargo 工作区与标明上游专属的 use-a-gateway 文档仍在，SDK/锁文件变化服务于被移除的 provider。 |
| 2026-12-03 | `f38d614b4b58bb44cc19d08ef5dd3efba918f9a3` | #67425 | Update Docker logo | 已移植 | `d4283c06936642750ffc37f25309a6ab81657b26` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `e84c6c61adb54bc6140a85b307d18cf970c24ab5` | #67457 | Document hosted Gemini 4 and GPT-6.2 models | 不适用 | — | fork 的 `docs/src/account/zed-hosted-models.md` 仍是较早的上游目录，未提供对应托管模型入口。只涉及参考文档，后续 #67660 又调整 Gemini 价格。 |
| 2026-12-03 | `cd585371e8bf275664f4ae3434bb1e0a7fe6b7e9` | #67423 | gpui: Bump resvg and usvg to 0.49 to fix an SVG filter crash | 已移植 | `c3d9b18e19da05f57f1dccdcccd124fc69558d9d` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `552644414c580ed540f027f6439881ea5c88d02a` | #67467 | Bump Zed to v1.32.0 | 不适用 | — | fork 在 `crates/zed/Cargo.toml` 使用日期版本 2026.12.2，直接移植会改变发行编号。上游在 #67747 又升至 1.33.0。 |
| 2026-12-03 | `65bbc884e995e9ad9fb0e768ead53e1bec638ed4` | #67394 | editor: Search full lines in Vim visual line selections | 已移植 | `8f9bceb151a4125d40b9a4e69f7944cd028e035f` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `4c29482f0a2c8a3011b2bd36fd2cfc8c988605e5` | #67474 | google_ai: Default citation_sources when Gemini omits it | 不适用 | — | fork 无 `crates/google_ai` 的响应结构及反序列化入口，普通项目引用和 LSP 功能不涉及此补丁。 |
| 2026-12-03 | `a6ade22288670bf8062677862da62edb839a46e6` | #67393 | file_finder: Skip the active file when matched by its directory | 已移植 | `f1e63b2bfa33692750e9950986fae4993b34a212`、`2a3982fea843f0dfaa85e671a94c7471940a5da2` | 文件选择器覆盖 fork 可产生的 History / Search 匹配。目录匹配当前文件时也能跳过。上游的 Absolute 分支返回 false，fork 目前无此匹配类型。 |
| 2026-12-03 | `32062546d514d3955939ae408ed5c3c75f2f2111` | #67440 | project: Drop per-buffer LSP data when a buffer is released | 已移植 | `580009fd8146206484899058b16cb3a5c50348fb` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `89722948b89b5c35bbf963721d5148384b75c712` | #67471 | terminal_view: Draw tab cells as spaces | 已移植 | `6a51b392887bd8f6bdd08078167d586f710ae6bc` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `aeabc0823d09452d4c06b4a8e6c64f86df0e0d63` | #67293 | fs: Reduce time spent matching event path ancestors in `watcher_ids_covering` | 已移植 | `3611c9a9e13390507db0b1c1d80e6d265ef27b51` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `dc1a4bfd0582ff16f8d45ea405185dec5ef3a751` | #67078 | trusted_worktrees: Fix case-sensitive path comparison on Windows | 已移植 | `e18bd066b38b48b1bcc5283c90e7842429e0a2a0` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `6ba65ce3be7fc08eec910088ea1472174aa4a002` | #67378 | crashes: Update crash-handler to fix child processes hanging on macOS | 已移植 | `3a9ce9e0957be521b505187f40b5adb0d419eb13` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `8aeb64f7444d25e91e3369bf7f4985d03bf336de` | #66071 | dev_container: Respect readonly mounts | 已移植 | `622654cb3a085223859d47a90c96bdfeb96c0551` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `a3ce8d5e88e35697b2ba1cf9cb3c6816089b8281` | #67470 | search: Replace from the editor while buffer search is open | 已移植 | `4696bbc3d13c7120933a758bcc9fdaab4fe7b866` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `fd0b7732b8da3ef65ea210fb8d6b2eb82857df1d` | #67493 | search: Align query input text with the filter inputs | 已移植 | `c19ef1a2afa6ed15b152849e023e85bf45debc97` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `e4fa16422543ab77b129d7f4ad825630b993ecdd` | #67356 | Keep FIFOs in a project from stalling the scanner and git jobs | 已移植 | `79ce4bac1afa8ec5a3e6a561f49076ba56d82fb2` | 移植普通文件检查至仍使用的扫描、Git 和设置路径。Agent 专属路径已移除。 |
| 2026-12-03 | `8202394e984087c42906aafbf44ff267ab8aff1e` | #67122 | path: Find the first differing byte in RelPath::cmp with XOR | 挂起 | — | 基线前 #67023 才引入 RelPath 分块比较。现有 components().cmp() 没有可替换的块级扫描。 |
| 2026-12-03 | `bbde02be430d018f2c590671d22f89304be03d8b` | #67392 | markdown: Select one line on triple-click in code blocks | 已移植 | `a669d0651920391fe46113379e23cd610c42c012` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `cd848a6671d5929eac22dd505a6ac90184cc906e` | #67477 | Update hosted Claude model references | 不适用 | — | fork 保留标注上游专属的 AI 隐私文档。新增 `docs/AGENTS.md` 规则默认向 main 提 PR，与 fork 只向 origin/dev 提 PR 冲突。参考文档更新可独立评估。 |
| 2026-12-03 | `9727b5a7f6ff3880b1addd537a603ae1809533da` | #67492 | devcontainer: Only set user with chown | 由后续实现覆盖 | — | 后继上传实现在创建目标文件时使用远程用户身份，省去事后修改用户和组。 见 #67528（9ef9e25b3f52）。 |
| 2026-12-03 | `03a874000c6e6c373a84797f0636019ce0c6f5cc` | #66581 | dev_container: Fall back to process environment for localEnv | 已移植 | `7fea1171ac37949c791a6b03195cc98b7780de46` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `be8084623bdee15143ea5d131476ec4685795e81` | #64025 | dev_container: Support array and numeric feature options (#63978) | 已移植 | `f1bef5f474cb0877bac7d45e2c08539004d2eea3` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `a0e666ae930a85ab38947e2d49222b0ea99f1c2f` | #67158 | vim: Show yank highlight in characterwise visual mode | 已移植 | `c888bbf8b83326dfed88b96ea946cc9181dac087` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `961ac220b8b65c293ceee59444ae0df7e2ff0708` | #67516 | outline_panel: Apply default expansion depth to outlines loaded later | 已移植 | `bbd3da678c4499d346a0ee389ed5bdb72b4b926e` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `150c2aaeca8778c2759bba92b19247b0901d536f` | #67508 | editor: Improve performance with many cursors | 已移植 | `4cb397a6456b7e11a16a62b9e372cf946bc55058` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `b47d9288336ac4a37d6365ca753ada32dde2b618` | #67156 | agent_ui: Fix subagent card staying failed after a successful retry | 不适用 | — | fork 缺少 `acp_thread`、Agent 会话模型和 `agent_ui/.../subagent_card.rs`，没有该状态恢复或展示入口。 |
| 2026-12-03 | `46375fbf64574f01dc08fd2d2998aa7bbb7f0377` | #66866 | gpui_linux: Fix X11 file drop position with display scaling | 已移植 | `b322e340054e2ecc147492dab965113fd9a64a6f` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `ae31872139cb5badeb879ded17ec0ac3eaf36354` | #63613 | remote: Fix switching git worktrees inside a dev container | 挂起 | — | 上游按每个 IO 任务回收 Docker 代理，同时把 DockerExecConnection::kill 改为空操作。fork 有模拟断开入口。需保留其行为或先决定取舍，并验证并行工作树关闭与真实重连。 |
| 2026-12-03 | `ed8dc1b6ca115f3ce70117ebb448dfb61ea030bf` | #65778 | Fix TCP-based debugging in dev containers | 不适用 | — | fork 已移除 dap、dap_adapters 和项目调试器。公共 Docker 传输、proto 与 remote_server 还在，`build_command` 仍忽略 port_forward。若只希望拒绝不支持的转发，可独立适配参数检查，完整功能缺调试调用端。 |
| 2026-12-03 | `da3a2740330a76c4c5985a4e34186962b5486db4` | #67486 | gpui_macos: Replace CAMetalDisplayLink with CADisplayLink | 不适用 | — | fork 的 `WindowFrameSource` 是每屏共享 CVDisplayLink，MetalRenderer 自行取 drawable，未引入 #65472 的 CAMetalDisplayLink。原故障路径不同。采用新后端需适配计时接口并保留旧系统订阅及释放保障。 |
| 2026-12-03 | `e5f67788a86a3b9981e3b26e4c29ae93060b3d9a` | #67528 | remote: Upload dev container files as the remote user | 已移植 | `9ef9e25b3f5234b0881c0606f4d5da1c2bcb0a22` | 使用最终的远程用户上传实现，取代 #67492 的中间 chown 方案。 |
| 2026-12-03 | `72bad71c4125e0d5ae84f03df91cb05f786501dd` | #67559 | editor: Improved performance of multi cursor edits within tsx/jsx files | 已移植 | `8b83ec3c8f849f0f3d77b35d6247b86300deed0e` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `11e4141daab052916566e2f617f128b15b5b7d1c` | #67549 | editor: Reduce frame time with many cursors | 已移植 | `abee96c554cdb2d65e359fb4540be0702e2703c6` | 保留独立的多光标渲染优化，按 fork 的滚动条实现适配覆盖。 |
| 2026-12-03 | `8795f8f3b0af7af6be60555314196c4bbe065ae3` | #67575 | Update `Pyrefly` documentation | 不适用 | — | `docs/src/languages/python.md` 没有 Pyrefly 小节，内置适配器 #44262 亦缺失。默认 Python 配置已显式排除 `!pyrefly`。待引入适配器后再采用内置使用说明。 |
| 2026-12-03 | `b0aa2a9a4104a5df9208b503dea19d1192cf55f7` | #67574 | editor: Sync git blame once per buffer in blame_for_rows | 已移植 | `067e803350a690c29e14be28c2152138490d2cbe` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `d1db0e7288eb1865d3a12e22f5a5342745b30c09` | #67570 | editor: Compute sort-lines keys once per line | 已移植 | `3234e84109b3612f78f2d9093950ecc95cadc24c` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `82f4d197c848804207c2850f6771f2cbe22aa888` | #67572 | worktree: Remove unused PathEntry::is_ignored | 已移植 | `e870d61f3bceacafa84416661fa6175e266fe2c4` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `f99301cdff929ec9f499e1dbd951e471d11e17f1` | #67568 | livekit_client: Reuse the pixel buffer pool for remote video frames | 已移植 | `06d82743b9ba95ef6ec55d39fd33b602594bb8f4` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `0f009536a0262b3c0e1e10d25ad87162bab43a7f` | #67573 | language_core: Break reference cycle in the text highlight cache | 已移植 | `784718b4f0b38d9519e8c98bbf71e4cd7ae888f7` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `ec7624f16526fe9756bcb9e097e6a38c4d919d23` | #67584 | editor: Improved responsiveness in large multibuffers | 已移植 | `9c849c3976f13009d4b92c664f41d2d33be3dd6d` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `1ee5d079e0c70319134f3579db345be210b808bb` | #67581 | settings_json: Fix panic removing first array element | 已移植 | `6e8b8f39319bcfb72d47d8c36ac6eb8b5277adbc`、`c826910671a094690dc4c2e8cab97ef9e77e61e0` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `9fa23a0cf0d173f29afc19998b029855ba298326` | #67593 | editor: Avoid unnecessary traversal in zero-column mapping and range summaries | 已移植 | `7ea8276598e272c4314d7b268160479d8e549372` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `fff0e178b4936f6753de84bff4213ad768ba6f22` | #67612 | editor: Improved performance by sharing display snapshots | 已移植 | `013d30a35681f0b1540284b767b8a084c1ecbc6b` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `06e8349f72605d35a4f21557638fe28c657a7e83` | #67555 | keymap: Make shift-escape close git and debug panels in JetBrains keymap | 已移植 | `19a3fb15ddfb6fea0db49a48dcc97a76342d329e` | 移植 Git 面板及对应键位，fork 无调试器面板。 |
| 2026-12-03 | `f83299f6a2b1054a5a432dac74053b721795221c` | #62271 | devcontainer: Fix postStartCommand shell escaping in marker script | 已移植 | `ae2621e308c8626db0f3599640eb4870b552ae80` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `a36d4850f3c087bfef8a3552e2e15d72d97efdf4` | #58500 | Relabel mounts for podman/buildkit cases, to account for SELinux | 已移植 | `e9c510bab91d04f73cbb5436f302004fa43139e7` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `7f4c39105c9384a212c0306d4f713eec2903eda6` | #67608 | dev_container: Fix empty image user fallback in dev containers | 已移植 | `bec52ee1c5c5266d50ac6c576d31119da306b292` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `008f850512daa8334231736c5230f27dbde3048b` | #67630 | Fix/linux resize cursor hitboxes | 已移植 | `0353f9a9337ca05c2721313cea124842b8090d4f` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `f62708284d890e7fed38ebb06e0a022e15d85158` | #55076 | editor: Fix half-scrolled sticky-scroll headers in transparent themes | 已移植 | `02eeea32b7b4e739e96e0e57c04594b4a71bf4a2` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `eadc1a4897a7939533982cfbb1d22e9436a82d94` | #67624 | open_router: Send "deny" for data_collection instead of "disallow" | 不适用 | — | 缺 `settings_content/src/language_model.rs` 和 OpenRouter 请求提供方，仅保留网关文档等资源。没有对应的内置请求需要修复。 |
| 2026-12-03 | `b2cff463b0e8e446165fef6d441270b2e1446aa9` | #67632 | git_panel: Always render the tab bar | 已移植 | `41c30d5c5ea74d2df3f6c59cc6e57800033665a3` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `b1139a1fd71931326a903ce486ebab8c6a9175c8` | #67626 | git_hosting_providers: Fix GitLab merge request link for commits with a body | 已移植 | `c824eee3d08fa9e51bbfc700aa0aab31243b418e` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `0087d6bdcdc15d3e01324b77c3a2e71c9dc9e62e` | #67592 | shell_command_parser: Slice command prefix display by char indices | 已移植 | `602ee7794ce6560e37ddac376a2c55900bea730c` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `eb18cb1e2e848baf8cd77778589fa68165d1bdb6` | #67625 | python: Inject SQL into the first statement of a block | 已移植 | `3b83338a0a5e4098cbf17a8a2bdfe59a7723113c` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `88190608971aeb627a0e573b05bc503b4c0cb30c` | #67638 | multi_buffer: Stop walking every excerpt on each frame | 已移植 | `beac36ae8fa374b99f6e5e58076fe086e4636e82` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `88e9dce0e4901a96f46b889925437b98f5acd11a` | #67607 | Prevent terminal text rendering jitter when resizing the panel | 已移植 | `83f8f8a5dd14079003909f18be6312ee309ac4e5` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `9c31b31d665a3f07972e1c3f0ec4fb2c9765b5ad` | #66930 | theme_selector: Add support for holding alt to preview original theme | 已移植 | `e8bc3772412403bf26c67dd3be1fc442b7f6bc75` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `42c776f3becac5f4f5f07643c8281accdf19b53e` | #67637 | Update community champion list | 不适用 | — | `.github/workflows/pr_issue_labeler.yml` 有此名单，但 job 条件限定 `github.repository == 'zed-industries/zed'`。对 fork 提交的 issue/PR 无运行效果。 |
| 2026-12-03 | `a6e2476913483d02a8ade0b411a6b9086346dc34` | #67514 | agent_ui: Keep terminal permission actions visible for long commands | 不适用 | — | 仅改 `agent_ui` 的会话视图及测试，fork 缺上述模块。工作区终端没有此授权卡片。 |
| 2026-12-03 | `9f2b32cf31cde408798e321fb0fcd48c47c61590` | #66282 | gpui: Preserve grapheme clusters when truncating text | 挂起 | — | 缺基线前 #64624 的字素簇测宽能力。待 LineWrapper 与补全菜单可按同一字素边界截断后验证。 |
| 2026-12-03 | `a733bee2450c64be92a98624aab0211795ceb3ab` | #67585 | gpui: Track entity update callers in GPUI borrow diagnostics | 已移植 | `6cce7bbdbf0738e31a2ddb33cb5a7955da84a7a1` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `e442ac5b7dd64dba7b898dcce325ec5ef79b0d11` | #67631 | gpui_web: Honor transparent window backgrounds on WebGPU | 挂起 | — | WebGPU 透明表面依赖上游 wgpu/naga 成对修订，需与 QMR 当前锁定版本及 Vulkan/WebGL 修复一并验证。 |
| 2026-12-03 | `60de3892e87860401b8a9340918d6ec1113f85c7` | #66287 | Use native notifications for agent and terminal threads | 挂起 | — | 工作区终端已有主屏、全屏幕分发和聚焦撤回策略。采用系统通知需要处理这些行为和 QMR 应用身份。 |
| 2026-12-03 | `66f903806ba73e19abe6a11333dd285bc6e8a124` | #67646 | sandbox_linux: Add negation patterns | 不适用 | — | 无 `crates/sandbox_linux`、路径策略解析器或 Agent 执行入口。仓内 bwrap 打包与测试脚本不消费该策略。 |
| 2026-12-03 | `1dcf2e7fab80f735a8601348e6410fc49fbe8298` | #67538 | Stop reporting every git failure as dubious ownership | 已移植 | `8234192cea5736389adc650dc7353ef99385f9f2` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `5e0441335b1c2f30a2473b77402b804de853559f` | #67494 | db: Detect databases migrated by a newer version of Zed | 已移植 | `5ec0e4382527457682bcbb16f37d3393f7602bd7` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `579a992fa05b4e28a3c76f503ba9bd8abc63808c` | #67636 | gpui: Reduce workspace dependencies | 挂起 | — | GPUI 依赖拆分、集合实现与 tracing 订阅有跨平台影响。先核对公共 API 和 test-support 构建图。 |
| 2026-12-03 | `7c1eaaa3677c91ea88af17b8d4700c7f02a7c01a` | #66470 | gpui: Use four-space tab intervals on Windows and Apple | 已移植 | `df45d87253bf7ac88497f12dd7f88e214ce7b30e`、`5beee7135c80557ea343f655bb3d8eb6d01cc94e` | 保留 fork DirectX 字体构造方式与现有字体降级逻辑。 |
| 2026-12-03 | `90044a96850417fc8ffa2c119d092f7e797f47c9` | #67654 | cloud_api_types: Add the Delta plans to `Plan` | 已移植 | `c2ecd5afa298d944cb3e1d5d184991ab39c72f24` | QMR 共享账号类型采用最终 Delta 枚举。与 #67662 合并，省去托管 AI 专属流程。 |
| 2026-12-03 | `cbe7f44373367c98f35bb944001f85cc074eb208` | #67511 | Apply settings profiles only on confirmation by default | 已移植 | `78ba0a3cd6fb32cbf48907756be2b73902119be2` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `7bd9ab53a1de034e8d086a332b7cd7feda17bfd6` | #67655 | gpui_wgpu: Fix panic on OOM during surface configuration | 已移植 | `7e815745b2b31aca36b7d5044813f8e9cf856361` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `7ac54b354902618be46dccf90c06edffdf0b87dd` | #61507 | git_ui: Show staged or unstaged diff in solo diff view | 已移植 | `a5a0801f232011513407ddd061201767d430b6f9`、`c188fe1bdf753cccdfc61ace1d53f6999d7bb6fe`、`48d079a9b31b2f3db99e6beda3cef6695f0816f1` | 选择器、标签与工具提示使用 QMR 的本地化入口。 |
| 2026-12-03 | `3ee90a227820625a1ab22dfb22b665a82dcf0d39` | #67657 | debugger: Keep Chrome open when debug targets exit | 不适用 | — | fork 缺 DAP 适配器、`project/src/debugger` 和 `debugger_ui`。补丁仅涉及这些路径，现有浏览器打开流程无此会话。 |
| 2026-12-03 | `b2b73317100f23c78037ccd072daeafea9b6d70b` | #67660 | Update Gemini 4 Argon hosted pricing | 不适用 | — | `docs/src/account/zed-hosted-models.md` 仅有旧表，缺 #67457 的 Argon 行，fork 无托管模型提供方。仅在维护上游产品参考文档时随 #67457 合并价格。 |
| 2026-12-03 | `eadffde6e96b08b7016f44cdaba81d62a91198f2` | #67664 | Remove dead code, orphaned files, and unused config entries | 挂起 | — | 上游删除的 move_to_project_path 仍被 fork 的 project_diff 调用。需逐个核对公共代码、配置与 fork 仓库规则。 |
| 2026-12-03 | `356a43efb8fcf49f9c22d81a5df5c47ba9f1f6db` | #67671 | gpui: Add App::set_restart_arguments | 已移植 | `9eb0bd940664fdc888ec86909bbe20cf30230f06` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `6a55b1cc65b3eadd6134174b4ab202b47bba0641` | #67673 | editor: Improve performance by sharing display snapshots with breakpoint indicators | 已移植 | `782db0386310a01c30dcf0915bcabf2ad31aa671` | 共享显示快照用于现有书签路径，已移除的断点 UI 无移植入口。 |
| 2026-12-03 | `9a1128236c49bf49e3e866be655f129838ab6e7c` | #67676 | Don't obtain an LLM token on the Zed Free plan | 不适用 | — | fork 缺 `client/src/llm_token.rs` 和云提供方。`UserStore` 仅保留 `edit_predictions_excluded_from_plan` 等套餐信息，目标后台请求不存在。 |
| 2026-12-03 | `48293a780e93c758b15fe947a6a8e235fa6bde91` | #67686 | gpui: Route mouse presses over native views by the usual hitbox rules | 挂起 | — | 缺 #67311、#67316 原生视图合成和事件分发前置。当前平台无相应的鼠标命中入口。 |
| 2026-12-03 | `55fd8046c71d7530c7038e1fefa82baf9ab8561a` | #67680 | Remove dead code, orphaned templates, and stale config | 挂起 | — | 先核对 fork 仍调用的 pane 搜索操作及 PaneDivRegistrar，再划出可以移除的孤立配置和文件。 |
| 2026-12-03 | `60852b679a20f70c0c0ab91286e7a7dce17452d6` | #66556 | gpui: Sync system window tab groups when a window becomes active | 已移植 | `e278ddd6d89b5aa519b7cacf4b851cbc4e3b24ee` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `824b0f182551f0f4020370a0114738cf35bd239e` | #66687 | Use MSIX PowerShell execution aliases for Windows shell discovery | 已移植 | `f5b81aaaaf8b43d6a3fc0deed2243b0b15e009b5` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `9375f21c2ddb534db23c98cfce98a1e04c2303a3` | #67683 | docs: Clarify diagnostics settings scope | 已移植 | `cbe23ef70804b5135d941ddc62798101f3cf8bb7` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `65ca41bc48871a96a76f59b4611c85852b6547f0` | #67678 | settings_json: Fix key_path shadowing for deeply nested short keys | 已移植 | `24d8ba677d3c20035a4444fd0b9d05dcb136c8f3` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `bedb37f6da7ee27b6d3021137eeecbb0b4a59748` | #67659 | Fix GPU sprite atlas memory leaks for images and animations | 挂起 | — | 需协调 App::drop_image、多窗口所有权与 Metal/WGPU/DirectX 图集回收，验证动画和关闭窗口后的显存。 |
| 2026-12-03 | `b9424ad2ec1bb7d4935d2a167312b91fdd17ab82` | #67667 | gpui: Place each glyph from an anchor when painting a line | 已移植 | `0bd464dcb51504d6d794587f901526c591f9c060` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `68f99572b04e14fa453793a1c3343a61f6ac0567` | #67696 | Fix Google AI response deserialization when role is missing | 不适用 | — | 补丁只改 `google_ai/src/google_ai.rs` 中的响应类型和测试。fork 已移除该 provider，没有对应的反序列化入口。 |
| 2026-12-03 | `6e4a512d3cca4af03edc71567625de66e04e8a01` | #67500 | outline_panel: Fix empty icon shown in place of chevron in directory entry | 已移植 | `aacecbe91a2939655c351651ea3cd4254ef06c80` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `73cbec34cbd4a78180aee019643da09ed401d5c9` | #67446 | gpui: Make BoundsTree self-balancing and take advantage of SIMD | 挂起 | — | BoundsTree 与绘制顺序依赖 #66810、#67443。fork 的内阴影单独计算边界，需验证批次重排。 |
| 2026-12-03 | `95d025b54fdadd69eec3f1d59ca170777d3c0620` | #67224 | editor: Measure auto-height editors only when their rows change | 挂起 | — | 自动高度编辑器依赖 #67222 和 #67223 提供的 request_keyed_measured_layout。 |
| 2026-12-03 | `b4f9ffe2bd0df5f90dd47ae2b3eb7e433734526d` | #67662 | cloud_api_types: Remove `delta_trial_started_at` from `PlanInfo` | 已移植 | `c2ecd5afa298d944cb3e1d5d184991ab39c72f24` | 与 #67654 同一整合提交采用最终字段集合，未引入早期试用时间戳。 |
| 2026-12-03 | `0f03b8cc58d15bcf617489822fa5840832258e06` | #67693 | gpui_windows: Allow cross-compiling Windows release builds with preco… | 已移植 | `c761ae5d1bbbf6204f91a16e0dcab190762abbc2` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `4310129d937c7b1eb40f0d47b626aa5fefc072b9` | #67540 | Update GPUI xtask to create a more detailed publishing plan | 不适用 | — | fork 的 `xtask gpui plan` 打印依赖顺序，`registry.rs` 缺失。依赖基线以前的 #67278 注册表客户端，且应单独确认 QMR 是否需要发布 GPUI crate。 |
| 2026-12-03 | `577a26b78aa5bc63b094eb4cec0506aa7c735608` | #67541 | Add GPUI xtask subcommand to modify crate TOML files | 不适用 | — | fork 的 `GpuiCommand` 只有 `Plan` 和 `Why`。需要 #67540 的发布计划结构，当前 QMR 应用打包流程没有调用这一命令。 |
| 2026-12-03 | `4a7dfe08d41f348bf56edca7a4671011101f35c2` | #67543 | xtask: Add GPUI publishing workflow | 不适用 | — | 新工作流限定 `zed-industries/zed` 的 `main`，使用上游组织身份、注册表凭据和目标仓库。fork 的 `qmr_release.yml` 发布应用及远程服务端，以 #67540/#67541 为基础的上游发包工作流不适用。 |
| 2026-12-03 | `9393b686a1839ca6037d566d288865c9901a265f` | #66681 | gpui: Fix tooltip appearing over the wrong element after scrolling | 已移植 | `be8f10fe1841ac9189da4f75efe0bd331cb1b3ef` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `cdabdc59858ee53d939a3315bc8e0db899ee192d` | #67692 | git_ui: Replace commit editor layout booleans with `CommitEditorLayout` | 已移植 | `bf6b5d5349abf474ef88e7ccd7100a3961ad6f22` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `1b88c16c8d6f57fb086ea5a19e833fea31e3df63` | #67265 | Fix inlay hints duplicating on language server restart | 已移植 | `92363e9782c28ab2672938ad17b94ef740d6267d` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `88ee8d15a145b630a6a671c5ac2d7ca9a95d2055` | #67266 | Stop endless `call_hierarchy` prepare requests after server progress | 已移植 | `7e1cd4b8940fff12c5c0bd64893cc40e18a1f80f`、`29171248b0bcc31d5126effd5e0b0f152d7cd926` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `788005751b11d03d95a8a60118bc964d22d49048` | #67428 | Respect indentation settings when organizing imports with vtsls | 已移植 | `56096a709b25a0a6f274543541d10f453a264a84` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `a446e3572e436b9ddb355c2b71d82be81612817f` | #67704 | linux_sandbox: Generate synthetic IPv6 addrs | 不适用 | — | fork 保留 Linux 发布包中的 `bwrap`，但缺 `sandbox_linux` 的 DNS、broker 和网络实现。发布二进制与此 DNS 路径不同，本项没有运行入口。 |
| 2026-12-03 | `c7bb7fe2f8138f8c5fc4cd09a780833530aaea44` | #67705 | audio: Close output stream after idle timeout | 已移植 | `8f491d3f072ef552c1795f742646bbc5fb1492c5` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `680376087671849ad3f9498fad9f7150fe39453f` | #67708 | Update async-tar to 0.7 | 已移植 | `19a73fd270b2487f9c0ff85f164cccc2cf77b662` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `c016feb790c1f1b4fa8a366d2ed5167b9e0876af` | #67710 | editor: Restore right-biased cursor movement for on-type formatting | 已移植 | `dd84f83c6d1650c687bec1ae24c7bae2e526f1dc` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `e09d1f018fca98faff8e8eb3c8beddf9d29e2231` | #67715 | Fix the community PR board for popular PRs (100+) | 已有等效行为 | — | 仅供上游组织使用的看板查询已取 __typename，fork 保留独立的 reaction 分页实现。 |
| 2026-12-03 | `5a182ce1a0a028381019250001fa11f9131d9f1b` | #67723 | sandbox: Skip PSEC-unsupported fixed drives on Windows | 不适用 | — | fork 缺 #66918 新增的 `sandbox/src/windows_psec.rs` 和 launcher 入口。补丁局限于该后端，对当前 Windows 终端无对应改动。 |
| 2026-12-03 | `bd9596a68254939c0329593d0987bd04c05712f2` | #67718 | collab: Use a project transaction for language server updates | 已移植 | `efc810b13f6bf453e90df6debd44911038be852c` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `383727c80abb64256aa8f933446b1f1c2018b75d` | #67513 | editor: Use selection start for go to definition when text is selected | 已移植 | `48a880db362648ee79f382d2dbfd5d113209addd` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `2a1fed50ce8dc9e662fd0035ec577481f90fba25` | #67733 | Optimize Windows time formatting | 已移植 | `d0d691956312eac1e3294ae1663faf44490589db` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `f0c12aa2b0ca863824f64ec64c00852835931458` | #67738 | gpui_windows: Post toast notifications outside the caller's app update | 已移植 | `d731fdc8db8917111c83fe01b6931a708e8958ff` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `1e928b8fb744dd1c66b30fa75bf3530b9c4b6457` | #67739 | file_finder: Fix absolute paths for Unix remotes on Windows | 部分移植 | `1f131897efa02915f8864e85cd53828509bea596`、`dbc230e22f4e461cc96cb922cc8341e2cc4a7359`、`63c733b2a3d46c1497c505c3f6895c994194665d` | Windows 客户端可以正确解析 Unix 远端工作树内的绝对路径。本地 Windows 路径处理沿用原逻辑。工作树外文件的显示与打开仍依赖基线前 #66227（483b746b56）的 Match::Absolute、选择器与工作区打开路径，需补齐后验证。 |
| 2026-12-03 | `ce4f6196546f5df075a4a82d6b4a7481c6e30f60` | #66680 | gpui_windows: Don't draw the system border around pop-up windows | 已移植 | `af1d6b8b0bee07b82748534adee0344dbe662cc5` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `a0fa6e1d385231fee87bf8bfa7f309f9b582008a` | #67737 | Fix searching for project-external files in agent completions | 不适用 | — | 修改只在 `agent_ui::completion_provider::search_files` 及测试。fork 已移除该 crate。通用 Ctrl+P 的路径问题另见 #67739。 |
| 2026-12-03 | `990565e563c9973425dac6dd72606b0d2dd9e21f` | #67539 | gpui: Detect color glyphs from font tables | 已移植 | `30e31e9d2aba92e10c63c38694ed9727dc77a242` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `1a3f9de444956e28a311aba3ed87ccc0086626eb` | #67329 | project: Reopen buffers in language servers when their worktree root moves | 已移植 | `5c47fae190709b5926f239b2cd3b98c599877905` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `f5644237bcfa1fae4e6f76734db22492127e78bd` | #67747 | Bump Zed to v1.33.0 | 不适用 | — | `crates/zed/Cargo.toml` 为 `2026.12.2`，QMR 发布脚本要求日期版本、锁文件和远程服务端标签一致。与 #67467 一样跳过上游版本号。 |
| 2026-12-03 | `c7f714d9e4f417b0d8481d830a3c8fccfe8e4e25` | #67735 | Document how to remove an external agent | 不适用 | — | `docs/src/ai/external-agents.md` 是遗留页面。fork 没有对应的 `agent::OpenSettings` 操作入口。套用文档会指向不可操作的界面。 |
| 2026-12-03 | `1b4de943e03e6df1dc55863902ae11cb7d18cbd3` | #67748 | languages: Exclude Pyrefly from the "..." language server wildcard | 不适用 | — | fork 有 `is_opt_in_for` 和默认的 `!pyrefly`，但 `languages/src/lib.rs` 未注册内置 Pyrefly 适配器。上游入口来自基线以前的 #44262。引入该适配器时才需这条规则。 |
| 2026-12-03 | `ac5625d58169cdafb176c7f37427a89dbe6abd34` | #67202 | Add macOS Quick Look to the Project Panel | 挂起 | — | macOS Quick Look 依赖 PlatformWindow 预览接口及原生事件桥接，需适配菜单、本地化和空格快捷键。 |
| 2026-12-03 | `1dc3387568519e65b46b550ce50ecdce9558037c` | #66953 | git: Fix blame for files in non-UTF-8 encodings | 已移植 | `ad0eda19c85aee4c4f396d2df3f2cdd56783b484` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `a95b361b224c3066dedbe6a08a55de2807076af7` | #67666 | Retry ChatGPT Subscription model discovery after network failures | 不适用 | — | 补丁只改 `openai_subscribed/src/openai_subscribed.rs`。fork 无该 provider 和订阅模型发现入口。 |
| 2026-12-03 | `aa63306ff9f090a8fe2c8c046a9c9b3462021629` | #67464 | tab_switcher: Fix open in active pane when file is opened in a multibuffer as well | 挂起 | — | 依赖 #67383 的 single_file_project_path。本轮已移入前置，下一批需验证 TabSwitcher 去重和在活动窗格打开时的行为。 |
| 2026-12-03 | `27c23f82fff819c5084677e3a6c4fbd526b3c35c` | #66932 | git_ui: Show additional Git graph references when space permits | 已移植 | `636f59d24c1b8b23b45ee587482381651d2b4955`、`7145bf443d2a358329c44f79689f3851db77fad5` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `80d66a3b035207e37ec72aed8c86143bcddfd366` | #67695 | Isolate Git panel list keybindings from picker input | 挂起 | — | 需要适配 fork 的 Git 面板焦点和嵌套菜单上下文，略去不存在的 #66482 分支模式并调整键位测试。 |
| 2026-12-03 | `0c0ff0988182a63fdb393835503f442ad5b3f604` | #67600 | gpui_apple: Reuse sized CTFonts across layout_line calls | 已移植 | `6947aceb4a77993bc216da1b91c152b66a1a2c3b` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `14f6074079fc621e2612dba255f17324be2c9761` | #67751 | remote: Detect a missing server binary when SSH reports exit status 0 | 已移植 | `d60faa0c883ee2c3890c834b32f26b7b31ffeb41` | 见对应 fork 提交及逐项核对清单。 |
| 2026-12-03 | `c991672024ecefcf99e9b6ac552e8b6a9eadf0be` | #66816 | task: Fix launch.json imports with trailing commas | 不适用 | — | fork 的 `crates/task` 及内置调试器已移除，未保留 `VsCodeDebugTaskFile` 入口。工作区终端不读取这类 launch 配置。 |
| 2026-12-03 | `0ad6d70f1b520918cffe20dd1a4816a10a702023` | #67752 | editor: Keep hunk controls off the cursor line | 挂起 | — | 现有 Git hunk 绘制接口要求返回控件。需在单栏、分栏和已暂存视图共同接入可选控件与光标位置。 |
| 2026-12-03 | `4a587c2f844b5c17722844412e7441d64ca085f4` | #67281 | gpui_windows: Fix reversed RTL text in DirectWrite glyph runs | 挂起 | — | DirectWrite 双向字形需统一 ShapedGlyphs、基线与跨后端索引约定，单改 Windows 回调无法保证样式段顺序。 |
| 2026-12-03 | `cebf2de43bfb71cbc8ef1127b523216a788e3d58` | #67661 | git_ui: Improve tab reuse and multi-selection in file diffs | 部分移植（审查补充） | `fb8df9ee849cc73cdaf363dc716cbf82ab1aacae` | 跨暂存分区多选时按行打开 diff。此提交在连续核对范围之外，切换比较基准时复用标签页的改动留待后续跟进。 |
| 2026-12-06 | `e1b99f8dbfb1327cbbc136697a6aa725c97ae309` | #67776 | multi_buffer: Snapshot each buffer once per sync | 已移植 | `c4e0d8d8e8` | 多缓冲区同步时，每个发生编辑的缓冲区只取一次快照，复用于各个摘录。 |
| 2026-12-06 | `a8e937e5eee7de6dd4f5c8763c21899332474921` | #67767 | search: Fix the Focus Editor shortcut in buffer search | 已移植 | `6ef22454de` | 为缓冲区搜索栏接上「聚焦编辑器」动作，执行快捷键后搜索栏仍保持打开。 |
| 2026-12-06 | `c11a2c0207e855674966318d9603342b7d420fa5` | #67775 | Fix retained workspaces after project removal | 已规避 | — | QMR 的侧栏选择是行号，订阅移除事件后用弱侧栏句柄排队，执行时从当前工作区重建条目。上游修的 `active_entry` 和捕获旧工作区列表两处持有关系均不存在。 |
| 2026-12-06 | `7030decbf6a4e3f62c78a0ef3fa30aac6d5f6fe3` | #67774 | editor: Use the filtering query to rank snippet completions | 已移植 | `366206b8b3` | 按每个候选实际使用的过滤串给代码片段排序，例如输入 `\a` 时，小写精确匹配排在 `\A` 前。 |
| 2026-12-06 | `95da82609153baead930e68fd862219dccc39dc1` | #67732 | Fix project search seed from focused split diff selection | 已移植 | `0e2c399dac` | 从 Git 分栏差异发起项目搜索时，读取当前聚焦一侧的选区，也覆盖统一视图中的已删除文字。 |
| 2026-12-06 | `6fef48b848b4e63b3bbbe2efd25647c30fc443b8` | #67784 | Stop previewing outline items on hover | 已移植 | `729359ef8d` | 鼠标悬停大纲条目时保持当前选中项，避免意外滚动或高亮编辑器。 |
| 2026-12-06 | `55ace1b0813cef85153b945bfb0226fb721e9e1a` | #67790 | Fix Anthropic system update ordering after interrupted thinking | 不适用 | — | 补丁只改 Anthropic 请求转换器。QMR 没有该 provider 和消息序列化入口。 |
| 2026-12-06 | `cebf2de43bfb71cbc8ef1127b523216a788e3d58` | #67661 | git_ui: Improve tab reuse and multi-selection in file diffs | 已移植 | `f67127bc8a` | 本次补齐切换比较基准时的标签复用。多选部分已在 fb8df9ee84 完成。 |
| 2026-12-06 | `971f1868e3adc136f29a993e2f2a740bc6eee93e` | #67761 | Batch out-of-range completion logs per response | 已移植 | `be0c992f9d`、`ab27c5382f` | 把一次 LSP 补全响应中越界的编辑汇总成一条日志，保留数量和样例。 |
| 2026-12-06 | `08e8710c4f748e4cc7744d24ba0c2627f3af807c` | #67793 | agent_servers: Sync session titles with ACP agents | 不适用 | — | QMR 的侧栏重命名面向工作区终端，由 `TerminalMetadataStore` 保存。公共侧栏差异围绕 Agent 线程、远端会话与标题任务，未改变普通终端重命名的持久化机制。 |
| 2026-12-06 | `73f0086d72cd97c026e3afcdcbac8860366050bd` | #67795 | editor: Respect `scrollbar.cursors` in auto mode | 已移植 | `db1f9a2af0` | 自动滚动条模式下关闭 `scrollbar.cursors` 后，视口外光标不再单独触发滚动条。 |
| 2026-12-06 | `00ef90f87aada637ab6f4a9029aecef2f90af4cf` | #67791 | editor: Stop language action checks from scanning all buffers each frame | 已移植 | `f48121b0ca` | clangd 和 rust-analyzer 的动作检查先判断服务器是否运行，再惰性扫描缓冲区语言。 |
| 2026-12-06 | `59a866484576182a4af3b8b1d42dbb5b2fa70b27` | #67796 | editor: Skip unused fold checks for gutter rows | 已移植 | `28b618de8f` | 未折叠、无光标且边栏未被悬停的行跳过折叠按钮探测，无尾标时也跳过折叠状态查询。 |
| 2026-12-06 | `0df3247a974614936f54feb8eab682ba61ced894` | #62956 | agent: Make terminal_tool output limit configurable | 不适用 | — | 改动的默认设置、设置 UI 和文档都由 `agent::terminal_tool` 消费。QMR 工作区终端用常规 PTY 与回滚缓冲区，没有该工具出口。 |
| 2026-12-06 | `524469cb86b716157e21c858c8028f146b607a02` | #67753 | gpui: Make system opens and URL scheme registration test-safe | 已移植 | `52ef8b03e5` | GPUI 测试平台记录系统打开的路径，注册 URL scheme 时返回成功，让测试可以检查这两个动作。 |
| 2026-12-06 | `700f256ee20d1766bcd03c8b7a3887ab98dd0bf5` | #67805 | editor: Skip whitespace markers when nothing is selected | 已移植 | `6b848fc566` | 仅显示选区空白标记的模式下，空选区跳过整行空白字符定位。 |
| 2026-12-06 | `ca7fc917fb20e0d292f40d0bcaeb326129972ad6` | #67804 | workspace: Scan pane items only when a tab menu opens | 已移植 | `0096b14bb5` | 把「关闭多缓冲区」「关闭已保存标签」所需的扫描推迟到打开标签菜单时。 |
| 2026-12-06 | `f685a8b36469fd45ae958387024e42961b1c3573` | #67248 | editor: Fix cut on the last line of the buffer | 已移植 | `f1ade7270e` | 无选区时剪切末行会删除前一个换行符，剪贴板按整行写入，空末行也能剪掉。 |
| 2026-12-06 | `9790dd1aee86f8dd2caf07fbeaa3233e759aaaa7` | #67771 | gpui: Update taffy to version 0.16 | 挂起 | — | QMR 固定 0.13.0，测量回调签名更旧，还有设备像素对齐逻辑。先适配 #65950 的 0.15 回调，再升级并联验 #67848、#67865 的控件高度。 |
| 2026-12-06 | `6bf2ec8c2d547ffc92451c4eb79de12b3b3b0610` | #67810 | search: Set buffer search placeholders once | 已移植 | `6c5a117e40` | 在创建查找与替换输入框时各设置一次占位文字，避免绘制期间反复构造占位缓冲区。 |
| 2026-12-06 | `777e652d95a4bb5172a5e038d74e8dc47e525054` | #67812 | agent_ui: Fix memory leak from accepted inline assists | 不适用 | — | QMR 没有 `agent_ui::InlineAssistant` 或 `confirmed_assists`。后续 #67832 修改同一文件的流式更新与测试，两项都限于内联助手。 |
| 2026-12-06 | `0c0ee2bec512cfeff3a97c1587e6968fd1223a4c` | #67813 | git_ui: Fix leak when closing a window with View Commit open | 已移植 | `9d9780fec5` | Git「查看提交」选择器用弱引用持有工作区，关闭窗口时可释放项目。 |
| 2026-12-06 | `3992a65599b58004e176bdbad1916e6c2f30fdda` | #67779 | markdown_preview: Use the selected theme for all Markdown styling | 已移植 | `22627880bb`、`56e555fa77`、`209c4474a7` | Markdown 预览选定的主题同时用于表格、提示引用、代码块控件和滚动条，避免深浅主题混用。 |
| 2026-12-06 | `cb37971dd1078d76cd88710157f78aab4415df4c` | #67817 | git_ui: Fix Git panel leak when closing its window | 已移植 | `dcab6b4985` | Git 提交分裂按钮的菜单构建器改为弱引用，关闭窗口后面板及项目可释放。 |
| 2026-12-06 | `eb3737285791766b16fa2f66735fc993ac9b5c15` | #67818 | notifications: Fix memory leak from status toasts | 已移植 | `7d255b5ca4` | 状态提示以弱引用触发自己的关闭事件，释放提示时也释放动作闭包。 |
| 2026-12-06 | `0b8441ede10b8d5ca5b074dbe8f18333185b4512` | #67781 | sidebar: Add an action to open the thread import modal | 不适用 | — | QMR 的侧栏切换器处理项目终端，没有线程历史与导入模态窗口。`MultiWorkspace` 和动作声明的变化只用于转发此功能。 |
| 2026-12-06 | `2b74b9c8a9a1914da98688b66b24541c4cf4f182` | #67822 | git_ui: Skip scanning expanded flat lists on redraw | 已移植 | `5004507ad6` | Git 平铺列表所有分区展开时直接使用 `entries` 的长度与行号，省去整表索引扫描。 |
| 2026-12-06 | `e0c88ef2133859cfe0259df9db2b80570588cda4` | #67825 | repl: Build the kernel picker when its menu opens | 已移植 | `6532dad5b4` | Jupyter 仅在用户打开内核菜单时才构造选择器、查询框和初始选项。 |
| 2026-12-06 | `cbe8228fc696f69a39b13e707e0f9dde6f3ac0e7` | #67827 | Don't save CLI open behavior when opening a folder with Zed.exe on Windows | 已移植 | `426a6bfd33`、`3a17cc5724` | Windows 图形程序将打开文件夹的请求交给已运行实例时，关闭无终端可应答的请求通道，避免代用户保存 CLI 偏好。 |
| 2026-12-06 | `fb729041c3c245389e60482d67f5340388aea396` | #66886 | scheduler: Fix lock order inversion deadlock in TestScheduler::block_until | 已移植 | `6bfc195d78` | 测试调度器先取出超时范围并释放状态锁，再抽取随机数，消除跨线程调度与限时阻塞之间的锁序反转。 |
| 2026-12-06 | `869f7de07c6d9e2b1d4cac60ddb40f7d0fd85b1e` | #67847 | gpui_windows: Fix native window teardown ordering | 已移植 | `def197e5d1` | Windows 接受关闭请求后由 GPUI 统一销毁窗口，先从垂直同步列表注销句柄。GPU 恢复通知移到 UI 线程，派发时释放注册表锁。 |
| 2026-12-06 | `7961eb5d2d5b0ad69295872b97cd293e66fd59b3` | #67089 | scheduler: Use SystemTime instead of chrono for Clock::utc_now | 已移植 | `5329fdd616` | 调度器 UTC 时钟改用 `web_time::SystemTime`，GPUI 无障碍调试时间戳用 jiff 格式化。 |
| 2026-12-06 | `70e11fd508df8a1935da6525e7a4ee485788682a` | #67843 | gpui: Simplify sum tree usage in lists | 已移植 | `1862b05607` | 变高列表按最终尺寸提示一次建树，简化单项查找和范围替换，省掉节点摘要中的已测量和未测量计数。 |
| 2026-12-06 | `17f31e432f1b933ff1e1cbcc71b009896a8788b3` | #67848 | platform_title_bar: Fix Windows caption button height | 挂起 | — | QMR 的按钮行仍以相同的最小、最大高度约束，布局引擎为 0.13。文本检查通过，适宜与 #67771 联验标题栏拖动区、系统按钮和菜单分隔线。 |
| 2026-12-06 | `445c08aa996fbb8adb5c94d682c19f62dc078690` | #67489 | collab: Store the current extension description | 挂起 | — | QMR 目前只在版本表保存描述。原补丁可套用，但只附测试 schema，上游生产迁移在独立仓库。部署 fork 服务端前需确认目标库已加列，或提供对应迁移。 |
| 2026-12-06 | `0b7235f50f1d2284a2799a8c6c8873a5e6a46909` | #67850 | sandbox: Allow /dev/ssh control on mac | 不适用 | — | 补丁仅改 Agent 沙箱的 Seatbelt 配置。QMR 的 SSH 远程开发使用独立传输实现，未经过这个模块。 |
| 2026-12-06 | `2ef6b6b415f0c2c76484b4b08fd54501533432e0` | #67831 | gpui: Count app-level action handlers in Window::is_action_available | 已移植 | `cc3451a2ff` | 窗口查询动作可用性时也检查应用级处理器。指定焦点若未绘制则返回不可用。 |
| 2026-12-06 | `22b21bde6b7ad47cd3b737d16f2591cc05ca43e3` | #67853 | sandbox: Mac sandbox API for direct last-rule-wins ordering | 不适用 | — | 补丁只触及上游 `sandbox` 的公共沙箱 API 与 Seatbelt 后端。QMR 不含这套 Agent 沙箱，随 Linux 发行的 bwrap 使用不同路径。 |
| 2026-12-06 | `3cf88a828b8948aad01881a19fd7b5993d8816c9` | #66991 | project: Introduce a system for managing resources | 已移植 QMR 适用部分 | `573261b64c`、`50febc1b7b`、`44ab236fd8` | 引入 `managed_resources`，首先为 Node/npm 获取与执行接入权限、设置和远端请求。默认管理策略为自动，命令默认允许。 |
| 2026-12-06 | `fff0cda0b944f191c9fa7eac981e00e45ae581ba` | #67720 | project: Cap matches collected per buffer in project search | 已移植 QMR 适用部分 | `3847ea1571` | 项目搜索每个缓冲区最多收集 10,001 个匹配，用多出的一项标记超过 10,000 上限，避免巨量分配。 |
| 2026-12-06 | `f6b2faf8e992b85ded26be61797fd3e86beacaf8` | #67844 | Compile tree-sitter queries in parallel | 已移植 | `6c7e9cd7be`、`ca4bcc7f8e` | 并行编译同一语言的 Tree-sitter 查询，再按原顺序应用结果，减少首个缓冲区等待高亮的时间。 |
| 2026-12-06 | `b072420167828aed5432cf6bb5d4d612da63b89d` | #67860 | Fix taskbar grouping for pinned Zed shortcuts on Windows | 已移植 | `944d7cfd9f` | 让 Windows 进程的 AppUserModelID 与同发布渠道的安装快捷方式一致，修复固定图标分组。 |
| 2026-12-06 | `bbe809954bc3af6cd90af1c115025d1d57c03568` | #67815 | editor: Skip unneeded per-frame work in layout | 已移植 | `7b780338cd` | 无差异块时提早退出逐词差异布局，并直接借用缩进引导线，省掉每帧一次克隆。 |
| 2026-12-06 | `d5223e3f345381e4fb9a7c087f2bd56c2b4567f4` | #67865 | Fix elements that stopped filling their row after Taffy 0.16 | 挂起 | — | QMR 保留三个界面。原补丁可套用，但触发回归的布局升级 #67771 尚待适配，应在升级时一起验证。 |
| 2026-12-06 | `b4711d491ef1b0e67d3b0a7fe36fb3d9ed5b24df` | #67832 | agent_ui: Rebuild deleted-line blocks only when they change | 不适用 | — | 代码与继承自 #67812 的回归测试均在 `agent_ui::InlineAssistant`。QMR 的 Git 差异控件使用独立实现。 |
| 2026-12-06 | `2593960ff06b1f3e6ad5338b607400621e523d49` | #66285 | gpui: Make window creation asynchronous | 已移植 | `edbd8efebb`、`df9ab09f94` | `App::open_window` 改为返回任务，排队创建窗口，支持取消尚未执行的请求。依赖单例窗口的调用方须跟踪正在进行的打开操作。 |
| 2026-12-06 | `d21ee128d0220ded9d88b66ebe783b3950dcb89a` | #67826 | editor: Resolve only visible runnables for run indicators | 不适用 | — | QMR 已在 `c272d48d44` 移除 `editor::runnables` 与任务栏指示器。工作区终端和 Jupyter 都不消费这份行索引。后续 #67877 优化同一模块。 |
| 2026-12-06 | `1a851b9fd32756e5652e08bbdf3677bc96ee58c0` | #67824 | acp_thread: Fix memory leak from images in agent threads | 已移植 QMR 适用部分 | `4c509458f8`、`3b07f5a8bb` | 用共享计数管理 Agent 线程和图片查看器对解码图像的占用，并在移除待加载资源时唤醒等待视图。 |
| 2026-12-06 | `b4936249a84b108eb641d059ed808ca8c50a5d79` | #67792 | xtask: Resolve git dependencies with existing forks during publishing | 不适用 | — | QMR 的 xtask 有旧的本地发布计划代码，缺上游的 `gpui/release.rs` 及 `publish_gpui.yml`。唯一发布工作流构建 QMR 应用和远程服务，没有 GPUI crate 发包阶段。 |
| 2026-12-06 | `76de8c16600ce7f21da4f74d3b6ac05ef759a08e` | #67816 | markdown: Make mermaid code selectable and keep diagram placeholders out of copied text | 已移植 | `41ec222d1c`、`3e2737f288` | Mermaid 源码视图接入 Markdown 文本选择，跨图复制及输入法取文时跳过不可见的零宽锚点。 |
| 2026-12-06 | `1ea0c46595f24351cf461419e81367b8371133fe` | #67868 | gpui_platform: Add realistic_ui and dashboard_table benchmarks | 已移植 | `a4ae21d607`、`58e11de107` | 新增工作区交互和仪表板表格两个 GPUI 基准，支持加载真实字体与图标，Linux 无头基准直接构造文字系统。 |
| 2026-12-06 | `c486b4eb19163ba5718b8062cf1b2926adb55fec` | #67872 | Update Rust crate rsa to 0.10 [SECURITY] | 已移植 | `a405a431aa` | RPC 将 RustCrypto `rsa` 升至 0.10.0 并使用系统随机源，保留 V0（PKCS#1 v1.5）与 V1（OAEP-SHA256）的密文格式。 |
| 2026-12-06 | `0b8d056a5f11bb26f25ab3370523102612b20d84` | #67878 | gpui_macos: Rebuild the view's display link when a window becomes visible | 不适用 | — | 触发条件来自 #67486 的视图级显示链路。QMR 使用按显示器共享的 `CVDisplayLink`，没有 `FrameSource::View`。这次修复没有对应调用点。 |
| 2026-12-06 | `36c5ebed81ffafb8593696b29364ec3daaf1ade5` | #67876 | text: Skip fragments before the range in ranged edit queries | 已移植 | `4aeb218656` | 范围内编辑查询按片段最大 ID 跳过起点以前的整棵子树，加速同文件多摘录编辑和项目搜索全部替换。 |
| 2026-12-06 | `9ad6cc90cd3f943561d02b7221e1ccd1321a97a6` | #67885 | gpui_d3d11: Extract the GPUI D3D11 renderer into its own crate | 已移植 | `433f4f0d2b`、`58e11de107` | 把 Direct3D 11 渲染、图集、设备恢复及 HLSL 构建从 `gpui_windows` 抽到独立 crate。 |
| 2026-12-06 | `56c528cfb6dbde41ff0f84bc202c18ce2b33dac1` | #67877 | editor: List tasks once per buffer and language when refreshing runnables | 不适用 | — | 补丁只改 `editor/src/runnables.rs`，QMR 已移除该模块和任务清单。保留的语言服务和 Jupyter 均未调用 `runnable_rows`。 |
| 2026-12-06 | `1cb7fa678005406068c89fec64bece391960b15b` | #67744 | terminal_view: Add action to open terminal output in a buffer | 已移植 | `0358cbff3c`、`52fb0e9c67` | 为终端增加两个动作，将完整输出（含回滚历史）或选区写入新的未命名编辑器，只在有选区时显示选区菜单项。 |
| 2026-12-06 | `58980fdf5e00bceff462c4e6422c51abdfa50564` | #67882 | rust: Fix doc test runnables matching unrelated items | 不适用 | — | QMR 保留 Rust 高亮与大纲语法，已移除 `runnables.scm` 和运行指示器。补丁的语法和测试只用于生成运行任务。 |
| 2026-12-06 | `7c643f4538453dab53a963456a0eed06f12fc8c2` | #67896 | terminal: Build the selection text on demand | 已移植 | `481dcf0eeb` | 把终端选区文本改为每次同步后首次读取时生成并缓存，避免每次绘制都复制整段回滚历史。 |
| 2026-12-06 | `ce8287d2db6a529656c58b26161187b499652caf` | #66396 | gpui: Add GPU measurements to benchmarks | 已移植 | `a5d418c0e6`、`58e11de107`、`9133dacb22` | GPUI 基准在计时区间外收集 GPU 帧时长、超预算帧数，以及受支持的 WGPU 着色器调用次数。 |
| 2026-12-06 | `b21f7e9d6703ae971b8c253ccfbbf349ac377089` | #67922 | sandbox: Use Git Bash as the agent's shell when possible | 已移植 QMR 适用部分 | `0d31732ae4` | Windows Agent 沙箱在满足版本条件时可使用 Git Bash，同一提交也修复本地构建 ConPTY 的包版本、目标架构和宿主程序目录。 |
| 2026-12-06 | `a89384d877a4d89096de0b44895799154bebea01` | #67907 | text: Fix fragment IDs growing with every backward edit | 已移植 | `f28ec0d8ad` | 向后编辑文本时，片段 ID 的剩余间隔足够就先占相邻空位，避免按住退格或逆序合并行时 ID 不断变长。 |
| 2026-12-06 | `2a9371cbfc3b2a16b0eaa0e943355cd467336680` | #67908 | editor: Skip the block map sync when unfolding buffers that aren't folded | 已移植 | `5dc0ea9b2e` | 展开本未折叠的缓冲区时，跳过对应行的 block map 同步，避免普通输入重建所有摘录映射。 |
| 2026-12-06 | `4934a63c0a0bfb0bd84981a46fcb67fd26cdeff8` | #67866 | gpui: Fix local anchored elements jumping when switching anchors | 已移植 | `cfef51ca68`、`d2cc505dcb` | GPUI 的局部定位元素切换锚角时先转换为窗口坐标，避免在窗口边缘跳到左上角。 |
| 2026-12-06 | `f721a93a71ff682ce3a183e5c6967d3235a1a251` | #67870 | quick_action_bar: Attach code actions menu to its button | 已移植 | `0e9cc6665f` | 把工具栏代码操作菜单固定在按钮右下角，并留 8 像素窗口边距。 |
| 2026-12-06 | `288137fe58bfb84f320720a321fb31de04c4ebcc` | #67926 | gpui_d3d11: Always compile shaders at build time | 挂起 | — | 前置 #67885 已在本轮完成。后续可在 gpui_d3d11/build.rs 适配调试构建、彩色字形 HLSL 与交叉构建输入，再验证 .cso 在异机可用。 |
| 2026-12-06 | `a8167781ba7d1da68baa180feb89355b3c532f0a` | #67871 | gpui_windows: Apply mouse wheel setting changes without restarting | 已移植 | `37e2f83ed6` | Windows 鼠标滚轮行数和横滚字符数改变时立即刷新，无需重启。 |
| 2026-12-06 | `344bcda06a42124147911e689684d48a8853ef6b` | #67919 | context_server: Send notifications/cancelled when request times out | 不适用 | — | 补丁只改 `context_server::Client::request_with`。QMR 缺少该 MCP 客户端和注册入口，保留的语言服务器请求走另一套 LSP 实现。 |
| 2026-12-13 | `febcb5bb99dce23384fe298be340cfebf8667788` | #65821 | Bump proptest | 适配移植 | `27e23148c7` | 统一属性测试库来源，避免宏和调用方使用不同版本。 |
| 2026-12-13 | `e39fb7c2e0560d013df0e77bce1922bf5cce1ad9` | #65805 | gpui: Rename `ScrollWheelEvent` to `ScrollEvent` and add trackpad scrolling on iOS | 适配移植 | `27e23148c7` | 切换滚动事件类型、回调和测试输入来源。 |
| 2026-12-13 | `b488c4e81451f2042d5f47d93f6158732ac28212` | #65950 | gpui: Update Taffy 0.13 to 0.15 | 适配移植 | `794ec0e1d3` | Markdown 列表按可用宽度收缩。恢复诊断信息实际布局行数与文本行数的一致性。 |
| 2026-12-13 | `389c22e1c747d1a433c3b51c176936166c9cc1cf` | #65970 | gpui: Make `Modifiers::secondary` web platform aware | 适配移植 | `27e23148c7` | 按宿主系统解析按键与修饰键，保留 QMR Windows 原生输入。 |
| 2026-12-13 | `772a8a91006db1c44171545cb7ba2d4c23d3e4cb` | #66147 | gpui: Remove synchronization from window text layout | 适配移植 | `27e23148c7` | 窗口文字布局改用 Rc。 |
| 2026-12-13 | `1808df02c0ff7e12f2fa3bcd46b69fa8f5d485c7` | #65942 | Remove `block` dependency from the tree | 适配移植 | `27e23148c7` | 对齐屏幕共享依赖 zed-scap。 |
| 2026-12-13 | `dde76a1dca5305607a940309ada0568350d1aac6` | #66156 | gpui: Some gpui cleanups | 适配移植 | `27e23148c7` | 适配按键映射错误类型。 |
| 2026-12-13 | `02d47bf64fcece0edc5b849d25e3a60a67d01c83` | #66048 | http_client: Unify asset downloading logic | 适配移植 | `8a66029980` | GitHub 下载与资源授权留在编辑器，公共 HTTP 接口由 GPUI 提供。 |
| 2026-12-13 | `f0210f1621c6be9df4510a4356fa5049680e1c01` | #64624 | gpui: Use UAX #14 line breaking for text wrapping | 适配移植 | `a63e6d49a0` | 按 Unicode 换行边界检查折叠行，并确认下一行的函数名仍有高亮。 |
| 2026-12-13 | `f73feed9de36c5e3eb82aa89baa8eaef5ffc9c98` | #66430 | http_client: Remove anyhow reexports | 适配移植 | `27e23148c7` | 开发容器直接从 anyhow 导入错误类型。 |
| 2026-12-13 | `7bb5656e63eff51f232982854c240c4593ab5b39` | #66614 | gpui: Implement `Along` for `Edges` | 适配移植 | `27e23148c7` | 适配滚动条沿轴变换的闭包。 |
| 2026-12-13 | `39467cf4b1b9db03d180312a0ae681f59f85fe08` | #64864 | gpui: Remove hand-written IntoElement impls for elements | 适配移植 | `27e23148c7` | 移除与 GPUI 通用实现冲突的 IntoElement 实现。 |
| 2026-12-13 | `64ef8026c7bc3b29b53c57ebcd6e67a0d9a63ef0` | #61459 | gpui: Resolve window placement from active window | 适配移植 | `27e23148c7` | 按活动显示器居中创建窗口，保留异步打开与取消。 |
| 2026-12-13 | `ffe0fa29e41ee16c948ccbc312edd304b9bf7a3f` | #66809 | gpui: Improve path rendering | 适配移植 | `27e23148c7` | 协作标题栏色带使用 PathBuilder。 |
| 2026-12-13 | `1d8eda94bd4d9bb8cbbfcfacdd3d25d8b96efc31` | #66810 | gpui: Improve primitive batching | 适配移植 | `27e23148c7` | 更新编辑器和 Git 提交图的绘制图层，保留固定标题的裁剪。 |
| 2026-12-13 | `4fd48c02acb46500b832a3a90f89ceea4735f9f8` | #66901 | Miscellaneous improvements to prepare for Rust 1.100 | 适配移植 | `eeaf191b96` | 只处理保留模块的 Rust 1.100 编译及 Clippy 诊断。 |
| 2026-12-13 | `a68d67e0580460cc8806cc7d27b6e1adbc29f27c` | #67228 | Remove write-only fields and dead test plumbing | 适配移植 | `9257b1e42b` | 仅适配扩展建议测试：先建监听目录，由假 HTTP 客户端明确返回错误。 |
| 2026-12-13 | `3a5180211a79a6157bc774d966436c56d6c1781f` | #67115 | Bump Rust to version 1.100 | 适配移植 | `5375ccb9d4` | 统一编辑器、协作镜像和 Nix 的 Rust 1.100.0 工具链。 |
| 2026-12-13 | `8057df9a20f588a7226b95223c35e07a734ac02d` | #67371 | gpui: Schedule chained animations by their own frame cap | 随库引入 | [GPUI `0a01f7b0`](https://github.com/trash-maker-2027/Qmr-GPUI/commit/0a01f7b0) | 链式动画各自遵守帧率上限。 |
| 2026-12-13 | `90549abcfd5520eaa58d135aaf97b76570a3e566` | #67222 | gpui: Keep layout nodes between frames | 随库引入 | [GPUI `21b2b301`](https://github.com/trash-maker-2027/Qmr-GPUI/commit/21b2b301) | 跨帧保留布局节点，基准和布局实现改由 GPUI 仓库维护。 |
| 2026-12-13 | `79af38b26c7571fbbdf84b8dd1f19d4426e58df7` | #67223 | gpui: Keep measured layouts while their inputs are unchanged | 随库引入 | [GPUI `4b685d67`](https://github.com/trash-maker-2027/Qmr-GPUI/commit/4b685d67) | 保留输入不变的测量结果。编辑器按行数缓存高度的优化仍见 #67224。 |
| 2026-12-13 | `f614e6ed9ae658297be8d494e8a96b396a27d152` | #67374 | sum_tree: Build an empty tree in one pass when an edit fills it | 随库引入 | [GPUI `58889d8c`](https://github.com/trash-maker-2027/Qmr-GPUI/commit/58889d8c) | 空 SumTree 批量填充走单次构造。 |
| 2026-12-13 | `fa6e2e98c703d6fa65aef299d4f07ddc28b8a466` | #67361 | gpui: Remove `.unwrap()` on every GPUI entity borrow | 随库引入 | [GPUI `46322363`](https://github.com/trash-maker-2027/Qmr-GPUI/commit/46322363) | 借用实体时用作用域守卫维护状态。 |
| 2026-12-13 | `77228009dd267dcf8ab9a20eef5802b2a8ea4afa` | #67443 | gpui: Add BoundsTree test suite | 随库引入 | [GPUI `fb771c6b`](https://github.com/trash-maker-2027/Qmr-GPUI/commit/fb771c6b) | 包含 BoundsTree 绘制顺序回归测试。 |
| 2026-12-13 | `9f2b32cf31cde408798e321fb0fcd48c47c61590` | #66282 | gpui: Preserve grapheme clusters when truncating text | 适配移植 | `27e23148c7` | 代码操作菜单使用字素簇感知的截断范围。 |
| 2026-12-13 | `e442ac5b7dd64dba7b898dcce325ec5ef79b0d11` | #67631 | gpui_web: Honor transparent window backgrounds on WebGPU | 随库引入 | [GPUI `ce5d8852`](https://github.com/trash-maker-2027/Qmr-GPUI/commit/ce5d8852) | WebGPU 支持透明窗口。已交叉检查 Web 后端，未做浏览器实机验证。 |
| 2026-12-13 | `579a992fa05b4e28a3c76f503ba9bd8abc63808c` | #67636 | gpui: Reduce workspace dependencies | 适配移植 | `00a5b3af94` | 复用 gpui_util 的集合别名，避免两套定义。 |
| 2026-12-13 | `48293a780e93c758b15fe947a6a8e235fa6bde91` | #67686 | gpui: Route mouse presses over native views by the usual hitbox rules | 随库引入 | [GPUI `fb6d7cd9`](https://github.com/trash-maker-2027/Qmr-GPUI/commit/fb6d7cd9) | 原生视图上的鼠标按下按命中区域分发。 |
| 2026-12-13 | `bedb37f6da7ee27b6d3021137eeecbb0b4a59748` | #67659 | Fix GPU sprite atlas memory leaks for images and animations | 随库引入 | [GPUI `1fab41c0`](https://github.com/trash-maker-2027/Qmr-GPUI/commit/1fab41c0) | 图集回收实现随库引入，编辑器保留 #67824 的共享图片计数。未做实机显存测量。 |
| 2026-12-13 | `73cbec34cbd4a78180aee019643da09ed401d5c9` | #67446 | gpui: Make BoundsTree self-balancing and take advantage of SIMD | 随库引入 | [GPUI `1b1bc257`](https://github.com/trash-maker-2027/Qmr-GPUI/commit/1b1bc257) | BoundsTree 引入自平衡及 SIMD 路径。 |
| 2026-12-13 | `4a587c2f844b5c17722844412e7441d64ca085f4` | #67281 | gpui_windows: Fix reversed RTL text in DirectWrite glyph runs | 随库引入 | [GPUI `255ba81f`](https://github.com/trash-maker-2027/Qmr-GPUI/commit/255ba81f) | DirectWrite 按正确顺序处理从右向左书写的字形。 |
| 2026-12-13 | `9790dd1aee86f8dd2caf07fbeaa3233e759aaaa7` | #67771 | gpui: Update taffy to version 0.16 (#67771) | 随库引入 | [GPUI `adb074c8`](https://github.com/trash-maker-2027/Qmr-GPUI/commit/adb074c8) | 布局引擎更新至 Taffy 0.16.1，配合 #67848、#67865。 |
| 2026-12-13 | `3992a65599b58004e176bdbad1916e6c2f30fdda` | #67779 | markdown_preview: Use the selected theme for all Markdown styling | 适配移植 | `9f02da373c` | 按新版图元可见区域检查 Markdown 边框和滚动条，保留预览主题断言。 |
| 2026-12-13 | `17f31e432f1b933ff1e1cbcc71b009896a8788b3` | #67848 | platform_title_bar: Fix Windows caption button height | 适配移植 | `27e23148c7` | Windows 标题栏和拆分按钮设置明确高度。 |
| 2026-12-13 | `d5223e3f345381e4fb9a7c087f2bd56c2b4567f4` | #67865 | Fix elements that stopped filling their row after Taffy 0.16 | 适配移植 | `27e23148c7` | 快捷键输入框、笔记本边栏和数字输入框在行内拉伸。 |
| 2026-12-13 | `288137fe58bfb84f320720a321fb31de04c4ebcc` | #67926 | gpui_d3d11: Always compile shaders at build time (#67926) | 随库引入 | [GPUI `8bf847d5`](https://github.com/trash-maker-2027/Qmr-GPUI/commit/8bf847d5) | D3D11 着色器在独立库构建时生成。 |
| 2026-12-13 | `7cf61283a2e82ae62502233bb95b206b18eea586` | #67955 | Use the async-task 4.8 release | 适配移植 | `27e23148c7` | 统一到已发布的 async-task 4.8，去掉旧补丁。 |
| 2026-12-13 | `2b464f8cac9596dbcd4179fdca4b08b61b1c5040` | #68052 | gpui: Use GPUI from the zed-industries/gpui repository | 适配移植 | `27e23148c7` | 改用组织内 GPUI 仓库；编辑器不再维护库的发布与 Web 示例工具。 |
| 2026-12-13 | `fa851cb00024c339db871f2231833117fbfa2b45` | #68085 | editor: Fix panic when soft wrap splits an unmeasured fold placeholder | 已移植 | `c6bbd6af30` | 软换行时不拆开尚未测量的折叠占位符。 |
| 2026-12-13 | `954db7a35d0bb4a94def7d26c0e6d2282707d6fd` | #68131 | Bump gpui to latest | 适配移植 | `27e23148c7` | 以 Zed 使用的独立库版本为基线，适配包名、显示服务、测试日志及绝对路径。 |
| 2026-12-18 | `b21a93769673ef009ef3ca6ff12ca48c9587275e` | #67754 | project: Keep the cursor line's indentation when on-type formatting strips it | 直接移植 | `4bdcb98083` | QMR 的 lsp_command 与 lsp_store 仍处理这种编辑，补入编辑器及项目集成测试。 |
| 2026-12-18 | `f75f0d5f5008a654213d25511ebade1ecabf090f` | #67801 | Support preselected LSP completions | 适配移植 | `cbdb312b32` | code_context_menus 共用已有排序层级，保留 QMR 的标签、代码片段和分批补全。 |
| 2026-12-18 | `91d08a079b952cce7d44d57e0ad1a861adaf5360` | #67364 | sqlez: Reset `Statement` even if callback panics | 直接移植 | `a4d1e535c4` | sqlez 的 Statement 复用路径相同，加入展开调用栈后的复用回归。 |
| 2026-12-18 | `dd6fe73c1887fb363bbd71c72c3e1cac523fda03` | #61894 | language: Fix block auto-indent when the pasted block starts with a blank line | 直接移植 | `074f9e0f2f` | language::Buffer 与 Vim 粘贴都保留，覆盖空行和缩进的组合。 |
| 2026-12-18 | `7b60a6b30f77d62c47625c3e2cfe6e9e6cf62dfa` | #67354 | agent_ui: Skip hidden link destinations in thread search | 不适用 | — | agent_ui 已删除；markdown_preview_view 中已有 filter_non_rendered_matches。为不存在的第二个调用方改共享解析方式没有收益。 |
| 2026-12-18 | `16e3b7d3fe1ef7df93e462624ac1d917f89ca2f3` | #67957 | Use the canonical GLSL grammar repository | 不适用 | — | 仓库没有 extensions/glsl/extension.toml；扩展市场的外部清单不由本仓库维护。 |
| 2026-12-18 | `20c548677bb9bbeb63d9682454df13a1f0299b47` | #61368 | gpui: Fix compositor-assigned Wayland layer-shell dimensions | 随库 | GPUI `ccdcfdc600` | 拆分前已在 GPUI 7e34f825 引入，06475145 还区分了请求尺寸与合成器配置，不能用早期补丁覆盖。 |
| 2026-12-18 | `fdba18ab532257537baac90f61c48dffdcbf0aa8` | #67972 | gpui_windows: Record the current Arabic combining mark offset | 随库 | GPUI `ccdcfdc600` | GPUI dd9a3520 已修复 Windows 文本布局；编辑器没有独立 DirectWrite 实现。 |
| 2026-12-18 | `67a9611f289a406fe04d65d9dabfbe71e621c009` | #67967 | vim: Use the published nvim-rs 0.9.2 release | 直接移植 | `eff29c16fe` | 开发依赖仍指向 Git 修订，切换为发布版并同步锁文件，不改 Vim 行为。 |
| 2026-12-18 | `ad561e3eb4cfb32c7d1de8ca38b437f9b8e9a5e8` | #67963 | Use the published YAML grammar | 直接移植 | `a47a5a3e9a` | Cargo 清单和锁文件切到 0.7.2，保留现有 YAML 查询与语言注册。 |
| 2026-12-18 | `0b1f17d4ee072b1acd566896d8eeda89373049d4` | #67964 | Use upstream Python Environment Tools | 适配移植 | `92acac541f` | 合并 PET 来源、工作区依赖和锁文件，保留 QMR 现有 Python 工具链选择入口。 |
| 2026-12-18 | `5e09df0f8a9901d3a73bb32a91873c5103d2d6ef` | #67961 | Use the published HEEx grammar in language tests | 直接移植 | `8932d9232e` | 测试依赖更新到 tree-sitter-heex 0.8.1，不改变用户安装扩展的方式。 |
| 2026-12-18 | `d036a8a6875102db5e5e3d217f753b8bb8447bd8` | #67956 | Use CPAL 0.18.2 from crates.io | 适配移植 | `92acac541f` | 保留所需音频依赖，和 PET、语法及 Wasmtime 一次更新 Cargo.lock，未恢复通话。 |
| 2026-12-18 | `02ca32e83cf35cf412dba615b9de773c137c7ae7` | #60933 | Fix centered number field overflow | 直接移植 | `bb8077fdde` | editor::element 中将居中偏移下限设为零，保留短行的正常居中。 |
| 2026-12-18 | `a17a89be9de583ff59e6ef603d7a3d3e411f6df9` | #67965 | Drop the local scratch crate patch | 适配移植 | `3a3b11ade2` | QMR 已不使用原 WebRTC 链，移除残留补丁目录和 Nix 构建覆盖，保持独立 GPUI 来源。 |
| 2026-12-18 | `0b4d57c2d5c9dc3a57c4200ad9a203ceb19db469` | #65704 | tests: Ignore tabs_separate_rows_and_keep_footer_visible test in release mode | 直接移植 | `db3fbc73ee` | watcher_debug 的测试在调试构建继续执行，仅调整 release 标记。 |
| 2026-12-18 | `7cf61283a2e82ae62502233bb95b206b18eea586` | #67955 | Use the async-task 4.8 release | 已有 | — | 原 Cargo.lock 已解析到 4.8.0；REPL 配合新 GPUI 改用执行器接口，无须再加 Git 补丁。 |
| 2026-12-18 | `5c1065061f35ed3761fcc1338fbad0a07047aa9d` | #67960 | Use the oo7 0.7 release for Linux credentials | 已有 | — | 编辑器与 GPUI 的旧锁文件已经是 0.7.3，本轮保留该版本。 |
| 2026-12-18 | `ee81223d903a756a4b815a463bfc27bc18a0c9bd` | #67920 | Render all Mermaid diagram families with the editor theme | 适配移植 | `1a19b0bd05` | 补齐 #66874 的渲染接口，升级 merman 到 0.12.2，并与 GPUI 对齐 usvg 0.51 和应用字体。 |
| 2026-12-18 | `1734436932805c50e79f7961661ca4add705f3ab` | #67917 | gpui: Add per-window glyph cache | 随库 | GPUI `ccdcfdc600` | GPUI 48f1a25e 已含缓存；新窗口生命周期和文字缓存继续在独立库维护。 |
| 2026-12-18 | `283998a867daa1bb5b817221de6c6e1105d5a1c2` | #67966 | gpui_wgpu: Use the wgpu and Naga 31.0.1 releases | 随库 | GPUI `ccdcfdc600` | GPUI 9de60b30 已引入，两边锁文件都解析至 31.0.1，无需编辑器补丁。 |
| 2026-12-18 | `a0ff17c7fc123215fd9d2af191ba678755f99ffe` | #67979 | Restore public system Node discovery | 直接移植 | `b624bd77b6` | node_runtime 公开 SystemNode 与 NodeDiscoveryError，运行时仍按 QMR 授权策略使用 Node。 |
| 2026-12-18 | `fb4fcc2084f0fe9015d68f2abac6b162c85bfd93` | #67975 | gpui_macos: End IME composition on mouse down | 随库 | GPUI `ccdcfdc600` | 独立 GPUI 的 19950869 已处理原生事件，不改编辑器的文本输入。 |
| 2026-12-18 | `278361180c07efbbe137a99321888c3c5a014aa4` | #67984 | xtask: Plan releases from the standalone GPUI repository | 不适用 | — | QMR 的两个仓库分别管理 dev，编辑器的 qmr_release 不运行上游 xtask 发版流程。 |
| 2026-12-18 | `b918b8eb8585e6bde4576d3ccbc18537355f1e73` | #67417 | gpui_linux: Highlight active IME segment and move cursor to it on Wayland | 随库 | GPUI `ccdcfdc600` | GPUI 90d82f93 已接入 Wayland 输入法处理，不重复创建平台代码。 |
| 2026-12-18 | `7db02c06faffa9fbbaf92eb127d329b46f493e67` | #68012 | Remove unused language model helpers and file-edit intents | 不适用 | — | language_model 与模型请求类型已从 QMR 移除，不存在需保留的调用者。 |
| 2026-12-18 | `7abc5cfe5bdc22a4a980a98c75e14449cb1291de` | #68004 | Update to ACP SDK 5.7.0 and enable stable auth status | 不适用 | — | Cargo 清单无 ACP SDK，也没有外部助手连接与认证界面。 |
| 2026-12-18 | `bfd215d8096f3d7fbcceb0e3e370b0781bc0bf85` | #68011 | Remove unused AI extension host hooks | 适配移植 | `1fbd4f1e6a` | QMR 已删除模型代理，但 Extension、WasmHost 与测试替身仍有残余接口。清除这些入口，保留客体 WIT、市场元数据和 QMR 资源授权。 |
| 2026-12-18 | `8cfe0494c9c6352eed6865dceb3d6321f5c42ac4` | #68008 | gpui: Limit image bytes read from files and URLs | 随库 | GPUI `ccdcfdc600` | GPUI 24084dc6 已有字节限制；编辑器按新图像加载接口接入，不额外实现同一限制。 |
| 2026-12-18 | `56a9b857580e74df3411d63afd608fd2dab34d7d` | #68013 | Open the legacy Rules Library only during migration | 不适用 | — | sidebar 和 visual_test_runner 均无 prompt_store 初始化，QMR 不带此迁移入口。 |
| 2026-12-18 | `a8c488e54e7864f748b83728bd5e5684602c2d2e` | #68016 | rope: Skip empty pushes before updating the tree | 直接移植 | `9a84751103` | rope 仍为底层文本存储，保留非空追加行为，空串直接返回。 |
| 2026-12-18 | `6f7e232ea02dc46923c552e28fabb6b896bba0ad` | #67991 | language_model: Support provider tool search for deferred tools | 不适用 | — | agent、language_model 和各提供商请求链已删除，不涉及项目文件搜索。 |
| 2026-12-18 | `dae18d9b7141c2860032fcdd03e1221b0771da8e` | #68027 | sandbox_linux: Security review | 不适用 | — | 没有 sandbox_linux、broker 或 supervisor；QMR 的扩展资源授权使用另一套实现，不能直接套用。 |
| 2026-12-18 | `9c4be0217f90527a842a388200f8ef0bd88dacdd` | #68028 | Prevent a panic on non-object Tailwind settings | 直接移植 | `66e116b522` | QMR 保留 Tailwind 的语言配置处理，直接采用类型检查和回归用例。 |
| 2026-12-18 | `c6e642ca02a6442954dfb352d7b23ea243aa257b` | #68029 | gpui_web: Honor request timeouts and abort dropped Fetch requests | 随库 | GPUI `ccdcfdc600` | GPUI 2383c131 已在 Web 平台实现；编辑器没有同一浏览器后端。 |
| 2026-12-18 | `5e63e6da9fbb768b526ba1262f9be2281275f6b3` | #68053 | Account for GPUI move in GPUI automation | 不适用 | — | QMR 没有 publish_gpui 工作流或对应 xtask；不引入官方发布账号。 |
| 2026-12-18 | `2b464f8cac9596dbcd4179fdca4b08b61b1c5040` | #68052 | gpui: Use GPUI from the zed-industries/gpui repository | 已有 | `27e23148c7` | 27e23148c7 已完成组织仓库拆分，保留 gpui_tokio、TLS、Maple 字体和 ConPTY。版本更新另见 #68187、#68274。 |
| 2026-12-18 | `4541b987dfe3f1b9f26a101f17b190b6dd306b9e` | #68058 | Simplify GPUI release planning | 不适用 | — | fork 的 qmr_release 使用自己的版本和标签，不运行 GPUI 发布计划。 |
| 2026-12-18 | `58e0af4de4c7afbb90857dc927184b238b6d2ca3` | #68060 | Add a dry run to the GPUI release workflow | 不适用 | — | QMR 没有官方库上传脚本或凭据，不引入发布入口。 |
| 2026-12-18 | `0e7e2d57b34ec0c743f2badf7b095dbf5727ecc0` | #68059 | Bump Zed to v1.34.0 | 不适用 | — | crates/zed/Cargo.toml 采用 QMR 日期版号，保留自己的发布周期。 |
| 2026-12-18 | `e5d5c7a0643ec3beccb254182f54491b4e697f34` | #68066 | Fix zed-scap publish in the GPUI release workflow | 不适用 | — | fork 不发布 zed-scap；屏幕共享的历史调用已随协作功能移除。 |
| 2026-12-18 | `d68056de83980c92283bc9db0479ab0576e06b15` | #68032 | Remove the Inline Assistant | 适配移植 | `552a046967` | QMR 已移除助手 UI，但残留终端滚动偏移和菜单配置。按现有单菜单与工作区终端简化布局，保留旧键位迁移逻辑和终端原生输入。 |
| 2026-12-18 | `16c77d8d8390221b0ddb24199de746143cf8cbf9` | #68076 | Update chacha20 to 0.10.2 to fix illegal instruction crash on Linux | 直接移植 | `fa444e8386` | 编辑器锁文件仍为 0.10.1，更新到与独立库相同的修订。 |
| 2026-12-18 | `e6da2954a9bac53642aaf11bc142ff621d024a83` | #68077 | Remove GPUI release note filtering | 不适用 | — | QMR 没有 draft-release-notes 脚本，说明由本项目发版流程编写。 |
| 2026-12-18 | `1ca4abb38f24eff690db1e896ed4df6d9ffd041d` | #67978 | Start wednesday release process on a schedule | 不适用 | — | qmr_release 由 fork 自己触发，不能导入官方定时任务。 |
| 2026-12-18 | `9b1c33735d465c2e521d5a65199a9db3087d5cf5` | #68081 | Improve GPUI release workflow | 不适用 | — | 没有上游 publish_plan、CODEOWNERS 和 crates.io 发布职责，不更改仓库权限。 |
| 2026-12-18 | `f556ceff869b3b4b21a36eb2732c4ca189b999a3` | #68078 | agent_servers: Fork external agent threads with ACP session/fork | 不适用 | — | 外部助手和对话线程均已删除，与 Git 分支和分屏终端无关。 |
| 2026-12-18 | `fa851cb00024c339db871f2231833117fbfa2b45` | #68085 | editor: Fix panic when soft wrap splits an unmeasured fold placeholder | 已有 | `c6bbd6af30` | QMR c6bbd6af30 已移植 wrap_map 和相应用例，核对实际逻辑后不重复提交。 |
| 2026-12-18 | `a663519dcc94edc84c340ea7f4601cee219d54b6` | #68099 | Update to ACP SDK 5.8.0 | 不适用 | — | QMR 的 sidebar 已无 ACP 线程及实验标记，工作区也未依赖该 SDK。 |
| 2026-12-18 | `f15d484002262ecfe82c9c801a99a37d0dd0abd4` | #66511 | project: Discard pending conflict parses when conflict status clears | 适配移植 | `8d2e19ee1e` | 在现有 git_store 的状态更新处取消任务并补竞态测试，不替换 QMR 仓库监听方式。 |
| 2026-12-18 | `9d8742092a526bc4ed23267ffca6d72cbbd701bf` | #56000 | debugger_ui: Fix invisible session menu when docked to the side and wrap controls in narrow pane | 不适用 | — | debugger_ui 与 debugger_panel 已删除，终端布局不使用该控件。 |
| 2026-12-18 | `1e20d4d9d8384613cd0245463ba6576b79ba1c37` | #68113 | open_ai: Drop prior thinking from Chat Completions requests without interleaved reasoning | 不适用 | — | OpenAI 请求适配器已删除，不涉及语言服务器补全。 |
| 2026-12-18 | `4c7c109a8b3eb03130dec51199edb0cdecf6d723` | #68122 | Cleanup development infrastructure | 已有 | — | 六个目标文件在 QMR 都不存在；开发容器和 SSH 入口与这些脚本独立。 |
| 2026-12-18 | `7195139d1d1d4f67f8a0e7d893b9f009fcb3016f` | #63391 | dev_container: Fix string-form initializeCommand on Windows hosts | 适配移植 | `84a7c8a70b` | QMR 已区分字符串与参数数组。增加 cmd 引号和数组直传用例，保留 PowerShell 偏好及容器内的 /bin/sh。 |
| 2026-12-18 | `3d441af761a4d5c31d92e38c08fd87ab64035648` | #68119 | git: Reject commit references that start with a dash | 直接移植 | `dccc424c36` | git::repository 和 open_listener 都接受修订名，两处同时检查；链接文档另改用 QMR 协议。 |
| 2026-12-18 | `954db7a35d0bb4a94def7d26c0e6d2282707d6fd` | #68131 | Bump gpui to latest | 已有 | `27e23148c7` | 上次 27e23148c7 已适配到组织库的 1c184b4e，后续更新以此为起点，不切回官方依赖。 |
| 2026-12-18 | `58c721ddd0da6f43b1949ca4fb7d1df6694c0a44` | #68123 | git: Reject branch names and revisions that start with a dash | 直接移植 | `28047fdea2` | 保留的 Git 图、推送目标、搜索、重置和分支比较共用 repository 校验逻辑。 |
| 2026-12-18 | `7a4505974c05f34cd65e91d4fc1c87cb2462d4bd` | #68130 | zed: Decode the revision in commit links | 直接移植 | `0ed578bc81`、`e534f0a7d4` | open_listener 解码后按 #68119 校验，补入 qmrzed:// 示例和旧协议回归，避免编码后的短横线绕过检查。 |
| 2026-12-18 | `4617e17e05838f2de6d9977400ec56096be5d760` | #66919 | languages: Highlight builtin types in C++ functional casts | 适配移植 | `84826a6090`、`ef309e745d` | 调整 cpp/highlights.scm，匹配当前语法树，测试沿用 QMR 高亮初始化方式。 |
| 2026-12-18 | `002a87ba0982b2112a7afdd6afa9e3b03d25e83a` | #68141 | Ask for worktree trust before opening dev containers | 适配移植 | `2ba8d37e49` | 使用实际容器目录和现有 security_modal，覆盖最近项目与远程入口；未获信任不启动，保留 QMR 的资源授权。 |
| 2026-12-18 | `84fc9dfd5544452651cd795c448e6ab23719661d` | #68159 | Document self-serve billing email updates | 不适用 | — | QMR 没有官方账号、计费服务或 docs/src/account/billing.md。 |
| 2026-12-18 | `3eac46f51dbe8de1931d2d6a617278879551c5fd` | #68158 | Clean up docs instructions, brand-writer skill, and agent system prompt | 不适用 | — | docs/AGENTS.md 已含 QMR 专节，官方指令涉及其站点、品牌和发布分支；保留现有仓库规则，不恢复助手。 |
| 2026-12-18 | `3e2624fd97a3af7744eb4413d8ebbc8598662722` | #68055 | Add link to snap in Linux installation docs | 不适用 | — | 该商店条目安装的是上游 Zed。QMR 提供自己的 tar.gz，不能把用户引到另一产品。 |
| 2026-12-18 | `7d0c075aec33f8adcf0dd800eaf02e3ab7d1a586` | #68166 | Add a screenshot of Zed to the README | 不适用 | — | README 首段和功能说明属于 QMR，上游截图与当前界面、已移除的功能不符。 |
| 2026-12-18 | `07bdb60c87f89c437caf2064da241397e8ed1c3a` | #68170 | workspace: Fix error when dropping a directory onto a pane | 直接移植 | `bf04cf5fd7` | workspace::Pane 仍有这条拖放路径；保留单文件拖放与分栏操作。 |
| 2026-12-18 | `7257a97d6b22b1f1c3776c5c7f1348bce1b1fcf9` | #68180 | Improve and simplify Windows installer | 适配移植 | `3a617cfc6e` | 142 个扩展名与 fork 一致，安装和取消选择共用清单。新助手仅处理本渠道和安装目录，保留双语、QMR 图标、协议归属、独立菜单选项及未签名时的经典菜单。没有官方更新对话框。 |
| 2026-12-18 | `e67381a803f66c832951f40a3b1759c3d5e7e59e` | #68179 | editor: Fix uncommenting after multibyte characters | 直接移植 | `a798565e0b` | editor::input 仍有相同分支，加入多字节文本回归，适用于中文。 |
| 2026-12-18 | `42fb30949a644b13e03fd6bf3fa611c8e98c09e0` | #68178 | lsp: Declare gopls's semantic token modifiers in client capabilities | 直接移植 | `e6b6ac1662` | lsp 的语义标记能力由保留的语言服务器共用，无需恢复助手。 |
| 2026-12-18 | `4e097e741f72836636768e2e17d3e634610e5b54` | #68197 | collab: Match connection server ids in room and project lookups | 不适用 | — | 没有 collab 数据库或跨服务器房间查询；SSH 连接走独立的远程协议。 |
| 2026-12-18 | `3c13985892fd12d6d262cc60500da974f4240baa` | #68205 | Document GPT-6.3 Astra as a Zed-hosted model | 不适用 | — | QMR 没有托管模型选择或该账号文档。 |
| 2026-12-18 | `c83be5b12dd520ce67c7ce22b5e53ebb2ee7ab0b` | #65262 | llama_cpp: Respect the agent thinking toggle | 不适用 | — | language_models/provider/llama_cpp 已删除。 |
| 2026-12-18 | `605464ec86683de35b4ec26c4e86986530584f52` | #68193 | Replace scoped background execution with owned GPUI tasks | 适配移植 | `c205320dd8` | 补齐 #66747 和 #66982，迁移模糊匹配、搜索、补全和工作树扫描；保留中文检索、硬链接、Maple 字体及现有基准。 |
| 2026-12-18 | `2d4d2e4497364379f9a520375ca99a6df76917e5` | #66887 | Don't request single-thread execution when debug stepping | 不适用 | — | 没有调试会话或 DAP 单步请求，远程终端不发送该字段。 |
| 2026-12-18 | `aacbe9b0f4100aae57d2cd870d367d819b109ce3` | #68227 | project: Extract managed npm installation for registry servers | 不适用 | — | QMR 不含 LocalRegistryNpxAgent 或 MCP 注册表，已有 npm 资源授权并非该调用方。 |
| 2026-12-18 | `66b1db5cb282432f1b7862d88245615e5ccab405` | #68228 | project: Extract versioned archive installation for registry servers | 适配移植 | `474c8d02e8` | 仅移植仍在使用的 github_releases 层，保留摘要校验和暂存目录，下载前拒绝把路径当文件名。无 ACP 安装器。 |
| 2026-12-18 | `b1984ab992c2821bbb820698257427d582f7b727` | #68230 | agent_ui: Extract shared registry UI components from the ACP registry | 不适用 | — | 没有 agent_ui 或其注册表页面；扩展市场不是同一套组件。 |
| 2026-12-18 | `142e32cc8affac66a028902c76e6fd3d2fcb2740` | #68079 | remote: Stage Unix remote commands over RPC instead of launcher argv | 适配移植 | `9fbec36d52` | 适配终端和 Vim 的 shell 调用，限制暂存量、校验同用户并在退出时释放。旧 Unix 服务端提示升级，不退回明文参数；Windows 远端保留原路径。 |
| 2026-12-18 | `ac62a72ccaca2d3f70a52c56cfb4929ab128dc03` | #68107 | language_models: Update OpenAI models | 不适用 | — | QMR 不带 OpenAI 提供商和模型列表。 |
| 2026-12-18 | `f02543d50dbbe430514cdde20d29979d2af93af5` | #68189 | Handle fonts without a lowercase m glyph | 直接移植 | `9e31e01575` | 编辑器、Markdown 自动滚动和终端都依赖这些宽度；结合 GPUI 的回退字体测试验证。 |
| 2026-12-18 | `daca364c57608774074806fa17312c4aa4163a23` | #68151 | Move screen capture from GPUI into a Zed crate | 适配移植 | `1a19b0bd05` | eef3373d1f 已删除通话和共享。移除无调用方的采集依赖及特性，不移回 screen_capture 和 LiveKit。 |
| 2026-12-18 | `8effd6096fada62fd9016ede0fda52918dbc1265` | #68187 | Bump gpui to latest | 适配移植 | `1a19b0bd05` | cli 通过管道取得服务进程 ID，windows_only_instance 处理现有实例。保留 QMR 互斥体、协议与原生输入。 |
| 2026-12-18 | `b30d01564ebc2dc6bdd6811d83fbe847e53d4289` | #68237 | rpc: Bound RPC message decompression | 不适用 | — | QMR 的 rpc 已没有 message_stream.rs 或该 WebSocket 解压入口；SSH 的标准输入输出帧不使用此压缩格式。 |
| 2026-12-18 | `75db2194d57508d9feedd6ecba76f6349dc26360` | #68095 | collab: Reject requests from guests to restore trashed entries | 适配移植 | `626580635a` | 无协作访客，但本地和 SSH 项目仍可共享同一个文件系统回收站。在 Worktree::restore_entry 先检查归属，不消耗其他工作树的记录。 |
| 2026-12-18 | `890f6d5bb5294ecccbaa0967872fcda7afa15a80` | #67909 | sidebar: Show the full thread title in a tooltip on hover | 不适用 | — | 目标 ui/components/ai/thread_item 已删除，工作区终端列表不是对话线程。 |
| 2026-12-18 | `635c316ad0416d98d06e4d6f2262bb8b85fc6e43` | #68244 | sandbox_linux: Broker futimens and legacy utime syscalls | 不适用 | — | 仓库没有 sandbox_linux 及其系统调用代理，不调整普通终端权限。 |
| 2026-12-18 | `1d956f3a7bbf4c3cb781751631774b95bd1e5970` | #68259 | rpc: Remove the PKCS#1 v1.5 fallback for access tokens | 已有 | — | rpc/src/auth.rs 和账号令牌握手已移除，Cargo 不再为此启用 RSA；SSH 认证不走该实现。 |
| 2026-12-18 | `6bc3a7c384fa7d639a694c73f2418e7ee4010b2f` | #68274 | Bump GPUI to ae352876 | 适配移植 | `1a19b0bd05`、`9fbec36d52`、`68a57b438b` | QMR 的 GPUI 已覆盖该修订并继续跟到 d515a5c8。八项直接依赖和锁文件统一指向组织库，保留旧键位名、窗口退出与字体约定。 |
| 2026-12-18 | `85a4de32bf20bbf35627644980dc8ac6e9bbc220` | #68283 | sandbox: Debug mac seatbelt configs | 不适用 | — | 无 sandbox/src/macos_seatbelt.rs，不向终端注入 Delta 调试变量。 |
| 2026-12-18 | `7adfdaddfeb3c7231d047707796563e5f32f9974` | #68224 | agent: Skip symlinks in project-wide grep searches | 不适用 | — | 上游仅在 agent/tools/grep_tool 请求 skip_symlinks；普通搜索的默认值仍为 false。QMR 没有该助手调用，不改变用户选择的扫描策略。 |
| 2026-12-18 | `329ef4875474f3074993e546f7f64034836ef073` | #68065 | Require worktree trust to open Markdown preview links | 适配移植 | `2ba8d37e49` | 复用 security_modal，检查来源而非只看目标路径。未授权时普通链接、加载失败的图片链接和隐藏工作树均不能直接跳转。 |
| 2026-12-18 | `e54bdaf07fefc7d263736e1a83fba32b43296fd5` | #68215 | cpp: put name first in C and C++ completions and type after | 适配移植 | `ef309e745d` | 调整 languages/c.rs 的标签、过滤范围和高亮偏移，保留 QMR 已用的语法接口。 |
| 2026-12-18 | `617112c2a4a9a00037640d758179c4c8f223012e` | #68294 | Fix a crash during incremental JSON parsing | 适配移植 | `92acac541f` | 从 0.27 升至修复版本 0.28，补入 #66185 的查询与扩展语法内存接口，加入 syntax_map 回归。 |
| 2026-12-18 | `71c3c746abc944c0f6d4913f30475d51dc117f20` | #68221 | fs: Open worktree handles on the background executor | 直接移植 | `cbe5442341` | fs 的真实句柄与集成测试路径均保留；仍按原逻辑处理模拟文件系统。 |
| 2026-12-18 | `db0cc69ec88580378734c3e869c4cf404a32ea32` | #68235 | agent_ui: Improve safeguards for prompts imported via deeplinks | 不适用 | — | QMR 无 agent_panel 或提示词导入入口；不为官方助手链接增设处理器。 |
| 2026-12-18 | `56fe3b83ad355691f8b891ad5dda83c0ea615547` | #68302 | Update to ACP SDK 5.9.0 and fix forking without history replay | 不适用 | — | 没有 ACP 协议栈、会话恢复或相关 SDK 依赖。 |
| 2026-12-18 | `04053f427af87860e905853da35869d640669094` | #68262 | copilot: Fix invalid anchor panic after edits with no net text change | 不适用 | — | crates/copilot 已删除；普通 LSP 补全的锚点另见 #67247。 |
| 2026-12-18 | `94963a084a8d8af389f44932d9ae0f967212548b` | #68289 | dev_container: Fail startup when initializeCommand exits non-zero | 适配移植 | `24077c2bdc` | 在 dev_container 处理单个和多个命令的结果，等全部并行命令结束，按稳定顺序汇报错误，不提前启动容器。 |
| 2026-12-18 | `65ac535d8a1cc1f6170dccb74dd6b16625d2df1d` | #68309 | util: Allow callers to set a child process signal mask on macOS | 直接移植 | `fb6420f436` | util::command::darwin 接入可选设置，不改其他系统的默认行为。 |
| 2026-12-18 | `2a8cadb1810dcad67712ddf3503324cc4cb377d7` | #68314 | Bump Zed to v1.35.0 | 不适用 | — | 保留 QMR 的日期版号和现有发版流程，与 #68059 相同。 |
| 2026-12-18 | `2d6ca04bffad7e77b9596c20194eefaf0e5834f8` | #68315 | open_ai: Report Responses cache-write tokens | 不适用 | — | 没有 open_ai 请求及模型计费统计。 |
| 2026-12-18 | `c4c3537ecba7e15fde897dcbda5587f3070f5090` | #68316 | ui: Enable chrono's clock feature | 适配移植 | `58d0f6b026` | 在 ui/Cargo.toml 中明确声明所需特性，沿用工作区版本。 |
| 2026-12-18 | `1cab1cb9ebe027150c744a112051e60916659a4b` | #67985 | Update Wasmtime to 48.0.11 | 适配移植 | `92acac541f` | 扩展宿主原锁定 48.0.7；同步关联运行时和编译器依赖，不改变扩展的网络及资源权限。 |
| 2026-12-18 | `7de85334f17d1260bd7b1ab88657028a2973f9d9` | #68307 | Support session rewind for ACP v2 agents | 不适用 | — | 没有 acp_thread 的会话与重放状态机；与编辑器撤销命令无关。 |
| 2026-12-18 | `d4b102c50767f554c14c0744eb3b71f249d33d3a` | #68330 | dev_container: Quote feature option values in devcontainer-features.env | 直接移植 | `027cf63974` | 采用 features 和 devcontainer_manifest 的序列化改动及回归。 |
| 2026-12-18 | `71f1c50f1c1986e252728e8a2151b97be1a2dd68` | #67002 | repl: Honor kernelspec environment variables for local Python environments | 适配移植 | `80ad7a468f` | 本地环境按内核配置展开变量，保留 QMR 的依赖与文档链接。Windows 的 NUL 以读到 EOF 验证，不假设终端标志。 |
| 2026-12-18 | `8670954e482a0dd1718129db65e17374db697c40` | #68312 | Respect GPUI publish settings and use per-minor release branches | 不适用 | — | 不移植官方 publish_gpui 和分支自动化，组织库按 dev 提交锁定。 |
| 2026-12-18 | `9ebc3feecb79e900b67a577dab38eec35f4b5433` | #68129 | Fix host library search in snap | 适配移植 | `f81a918770` | 只更新本地 script/snap-build 及模板，补 #66941 的 Core 26 依赖；保留 QMR tar.gz 地址、桌面标识与 qmrzed-editor，未添加商店发布任务。 |
| 2026-12-18 | `153e5d35993894a81706a7b4d70db13d21ec1727` | #68336 | cloud_api_types: Rename Delta plans | 不适用 | — | cloud_api_types 与付费状态均已移除，QMR onboarding 不读取 Plan。 |
| 2026-12-18 | `729ff577c89b4a54253cd8cde5fa253e7a0c6c88` | #68319 | collab: Prevent project-defined MCP servers from running on guests | 不适用 | — | 无协作访客、context_server_store 或 MCP 运行入口。普通 SSH 项目仍执行独立的扩展权限协商。 |
| 2026-12-18 | `856708cfac338492c57521653b22585a462ccdc1` | #68344 | sandbox_linux: Reference docs and related tests | 不适用 | — | 没有对应沙箱模块及规则解释器，无法套用其测试。 |
| 2026-12-18 | `11f973cc2d2beaa15fd5f9eeffedd231446927f3` | #68111 | Fix relative line numbers across folded excerpts | 直接移植 | `313228b3c6` | editor::display_map、block_map 与行号显示仍使用该映射，保留折叠布局回归。 |
| 2026-12-18 | `e3fce01cb7a888311cad4489cbbac16914189b7c` | #68358 | agent: Protect project `.zed` and `.agents/skills` folders in the sandbox | 不适用 | — | 没有助手沙箱或 ACP 终端；不能把仅针对助手的限制强加给交互式终端。 |
| 2026-12-18 | `f01b078c08c0df933fc647acdee4cb23ce20977b` | #68347 | Fix SSH process outliving Zed | 适配移植 | `c6345b4829` | 保留关闭订阅直至断开完成；Windows 使用作业对象，Linux 使用父进程退出信号。未依赖已删除的协作客户端。 |
| 2026-12-18 | `b43872e6e7de06c5ec12ea23542b12ad81715baf` | #68137 | remote: Validate paths before SSH uploads | 适配移植 | `caa52c6eb2` | 在启动子进程前拒绝不合法的操作数，保留 fork 的服务端路径和扩展打包流程，补 Windows 模拟文件系统用例。 |
| 2026-12-18 | `3db79f291a3d326ab8589d1aa6a81f87300154bb` | #68360 | docs: Update Ruby `language_servers` example for opt-in servers | 直接移植 | `9743d7ad25` | 更新保留的 configuring-languages.md，与现有按需启用的行为一致。 |
| 2026-12-18 | `19a29e344f5a187606f8ee865563b26dd458bfc3` | #68340 | dap: Report download complete only after the adapter is downloaded | 不适用 | — | 没有 crates/dap/src/adapters.rs 或调试器下载状态，不能套用到语言服务器。 |
| 2026-12-18 | `c31063a050c987da77bf48053132600b91d383b0` | #67367 | rust: Adopt `trim_{prefix,suffix}` | 适配移植 | `371a6c74c3` | 复查：Rust 1.100 已满足。移入 23 个保留文件，不引回任务、云端克隆、频道或官方首页标题。 |
| 2026-12-18 | `1a391ced25745cbc82de8169eddb0e5b36a83935` | #67277 | Fix remote completion trigger context and stale completion refreshes | 直接移植 | `9a3bdea27e` | 复查：先引入 #66936 的逐服务器触发上下文，再移植 GetCompletions 和响应刷新处理。 |
| 2026-12-18 | `e224d55b90b976b951e23e34fa1072dd7c0a839c` | #67247 | project: Fix stale completion position in remote projects | 适配移植 | `ad8f50593b` | 复查：沿用 #67277 的协议和菜单，保留 QMR 批量诊断及显式补全范围的处理。 |
| 2026-12-18 | `2acb26ac1acef02b535c7f64f5653439e1c747e2` | #67387 | gpui: Make frame and input latency telemetry consistent across platforms | 适配移植 | `f18d8dae5a`、`4ead5eda2d` | 复查：GPUI 已有计时逻辑；本地报告增加 0–1、1–2、2–4 毫秒三档及计数回归，不发送遥测。 |
| 2026-12-18 | `8202394e984087c42906aafbf44ff267ab8aff1e` | #67122 | path: Find the first differing byte in RelPath::cmp with XOR | 直接移植 | `aee46b82bd` | 复查：先补入 #67023 的分块比较，再更新 RelPath::cmp，保留路径分隔符排序语义。 |
| 2026-12-18 | `ae31872139cb5badeb879ded17ec0ac3eaf36354` | #63613 | remote: Fix switching git worktrees inside a dev container | 适配移植 | `2fa23647a6` | 复查：每个传输任务管理自己的代理进程，保留 Docker 与 Podman 的模拟断开和重连，验证共享连接的两端互不影响。 |
| 2026-12-18 | `60de3892e87860401b8a9340918d6ec1113f85c7` | #66287 | Use native notifications for agent and terminal threads | 挂起 | `944d7cfd9f` | 复查：944d7cfd9f 已设置应用身份。更换后端会改变 workspace_terminal_panel 的逐屏分发和聚焦撤回；本轮保留 QMR 行为，待有等价实现或明确选择替换。 |
| 2026-12-18 | `eadffde6e96b08b7016f44cdaba81d62a91198f2` | #67664 | Remove dead code, orphaned files, and unused config entries | 适配移植 | `4a5cf9343d`、`9bb9b9188c` | 复查：清理废弃监视器、适配器、Vim 夹具及旧依赖。project_diff 仍调用 move_to_project_path，保留两层实现以及仓库规则。 |
| 2026-12-18 | `55fd8046c71d7530c7038e1fefa82baf9ab8561a` | #67680 | Remove dead code, orphaned templates, and stale config | 适配移植 | `71aec0c9f6` | 复查：仅移除通用 DivRegistrar，保留主程序实际使用的 PaneDivRegistrar、register_pane_search_actions 和反序列化仍用的 deserialize_selection。 |
| 2026-12-18 | `95d025b54fdadd69eec3f1d59ca170777d3c0620` | #67224 | editor: Measure auto-height editors only when their rows change | 直接移植 | `ff3a2196bf` | 复查：独立 GPUI 已能复用测量结果；编辑器改用行数及布局条件失效，覆盖换行变化。 |
| 2026-12-18 | `1e928b8fb744dd1c66b30fa75bf3530b9c4b6457` | #67739 | file_finder: Fix absolute paths for Unix remotes on Windows | 适配移植 | `385ff38035` | 复查：补齐 #66227 的工作树外 Match::Absolute、预览、历史与打开流程。保留已有工作树内修复，分别验证 Windows 本地与 Unix 远端。 |
| 2026-12-18 | `ac5625d58169cdafb176c7f37427a89dbe6abd34` | #67202 | Add macOS Quick Look to the Project Panel | 适配移植 | `5a3c94a2c1`、`b57b35dd04` | 复查：接入独立 GPUI 的预览接口，只允许合适的本地文件；增加中英文标签，文件夹仍用空格展开。 |
| 2026-12-18 | `aa63306ff9f090a8fe2c8c046a9c9b3462021629` | #67464 | tab_switcher: Fix open in active pane when file is opened in a multibuffer as well | 适配移植 | `08f40e9bdd` | 复查：使用已有 single_file_project_path 只对普通文件去重，保留当前预览行为，不依赖上游的额外设置。 |
| 2026-12-18 | `80d66a3b035207e37ec72aed8c86143bcddfd366` | #67695 | Isolate Git panel list keybindings from picker input | 适配移植 | `b657fdf846` | 复查：按显示目标解析菜单快捷键，不回退到其他焦点。覆盖 QMR 分支选择器、提交输入框、历史列表及菜单首帧，不引入模型选择和分支比较模式。 |
| 2026-12-18 | `0ad6d70f1b520918cffe20dd1a4816a10a702023` | #67752 | editor: Keep hunk controls off the cursor line | 适配移植 | `78e5ab78a9` | 复查：单栏、分栏与已暂存和未暂存视图共用可选控件布局，保留中文按钮，不恢复协作跟随模式。 |
| 2026-12-18 | `445c08aa996fbb8adb5c94d682c19f62dc078690` | #67489 | collab: Store the current extension description | 不适用 | — | 复查：eef3373d1f 已删除 collab 服务及其数据库迁移，本仓库不再部署该表，原迁移前置不再适用。 |
| 2026-12-18 | `e30095febcfd25ae81d52e59d7d80c2bd21830c6` | #66185 | Update Tree-sitter and extension grammar memory imports | 适配移植 | `ff7067f750` | 前置：#68294 需要新的语法接口。只改保留的捕获点与编译路径，沿用本项目 WASI 工具链。 |
| 2026-12-18 | `483b746b568256e125538769ce5474a5347069a3` | #66227 | Support opening files by abs path in the file finder | 适配移植 | `385ff38035` | 前置：为 #67739 补齐打开链路。保持临时工作树的生命周期，不引入频道结果，切换预览来源时取消未完成加载。 |
| 2026-12-18 | `1b93c47b17db258955e2a833144fed5ebf5f694a` | #66747 | fuzzy_nucleo: Add `StringMatchOptions` and `PathMatchOptions` | 适配移植 | `a820538d40` | 前置：为 #68193 迁移候选集及其调用方，保留现有选择器和基准。 |
| 2026-12-18 | `78a8526196a11eb7c9b63069777fb416876a88f0` | #66874 | Update merman to 0.9.3 | 适配移植 | `1a19b0bd05` | 前置：作为 #67920 的升级前置，合并迁移到最终版本，避免锁文件停留在 0.9.3。 |
| 2026-12-18 | `5f27a0a02ab0f66755a15871b55f2cd8069325e0` | #66982 | fuzzy: Move segment results instead of cloning them | 直接移植 | `9aaee33e5f` | 前置：与 #66747 和 #68193 配套，减少合并候选项的复制。 |
| 2026-12-18 | `a701d985a8caac9c26f33e61afff4e102a32b303` | #66936 | Fix missing Vue prop completions when Emmet is enabled | 直接移植 | `37ee3a6065` | 前置：为 #67277 补齐按服务器选择请求上下文的前置。 |
| 2026-12-18 | `96362135eb98a011ac17b56a5c90cf77f9f597f1` | #67023 | path: Compare RelPaths without splitting them into components | 直接移植 | `747c437a4d` | 前置：为 #67122 提供成块比较的实现和对照测试。 |
| 2026-12-18 | `8c514d28edaf0454f50cc1f2ca62c90711d56d52` | #66941 | Add official Snap package for Linux | 适配移植 | `f81a918770` | 前置：只采用 #68129 需要的基础镜像与库；QMR 保留原有手动打包接口，不引入官方商店或定时发布流程。 |

## 挂起

| SHA | PR | 标题 | 原因及待验证项 | 日期 |
|---|---|---|---|---|
| `60de3892e87860401b8a9340918d6ec1113f85c7` | #66287 | Use native notifications for agent and terminal threads | 启动身份已登记。工作区终端仍按屏幕分发通知，聚焦时撤回各屏通知；系统通知无法直接保留这两项行为。待验证等价实现，或明确选择改为系统通知。 | 2026-12-18 |
