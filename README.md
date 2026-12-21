> [!IMPORTANT]
> Remove this line to confirm you've reviewed this PR before submitting.
# QMR Zed

[![QMR Zed release](https://github.com/trash-maker-2027/Qmr-Zed/actions/workflows/qmr_release.yml/badge.svg)](https://github.com/trash-maker-2027/Qmr-Zed/actions/workflows/qmr_release.yml)

QMR Zed is an independent fork of [Zed](https://github.com/zed-industries/zed),
originally developed by Zed Industries. This fork focuses on software
development without built-in AI. Projects and terminal sessions use the
independent [workspace sidebar](docs/src/workspace-terminals.md).
The project row shows its active Git branch. Run builds and tests in a workspace
terminal, or execute notebook cells with Jupyter. The editor includes language
servers, Git and remote development (SSH, WSL and development containers).
It does not connect to Zed accounts or collaboration services. At startup it
installs the HTML extension if missing and checks installed marketplace extensions
for updates. Extensions can use the network, npm and external programs by default,
including extensions installed before this change. Language extensions and their
dependencies sync automatically to remote workspaces. See [extension settings](docs/src/extensions/installing-extensions.md),
[privacy and network access](docs/src/privacy.md) and [installation](docs/src/installation.md).

本项目不提供 Zed 账号登录、频道、语音通话、屏幕共享或在线协作，不向 Zed 发送遥测或崩溃报告。
启动时，QMR Zed 默认会安装缺少的 HTML 扩展，并检查和更新已安装的市场扩展。
新旧扩展默认都可以联网、下载文件、使用 npm 和运行外部程序，无需重新安装或逐项授权。
打开远程项目时，编辑器会自动同步语言扩展及其依赖，包括开发中的扩展。
可在 **设置 → 常规 → 扩展** 中配置自动安装、自动更新和扩展能力，
在 **托管工具权限** 中设置 npm 操作是否需要确认。项目的工作树信任设置仍然有效。

项目行显示当前 Git 分支。窗口顶栏右侧固定显示文件树、Git 面板和工作区终端按钮，
大纲、搜索和项目诊断位于“更多”。构建和测试可在所属项目的终端中运行。

QMR Zed defaults to Simplified Chinese. Switch between **简体中文** and **English**
in **Settings → General → Display Language** (设置 → 常规 → 界面语言), then restart
to apply the change. The JSON setting is `"display_language": "zh-CN"` or `"en"`.
Changing it in `settings.json` also shows a restart notification.

The regular, italic, bold, and bold italic faces of **Maple Mono NF CN** are bundled.
Other requested weights use the nearest available face. Release builds compress
these four faces together without removing Chinese glyphs, Nerd Font icons, or ligatures.
The interface and editor use this family by default, and terminals inherit the
editor font unless overridden. Custom font settings remain supported. The
original [font license](assets/fonts/maple-mono-nf-cn/LICENSE.txt) is included.

### QMR Zed 与 QMR GPUI

界面框架在组织内的 [Qmr-GPUI](https://github.com/trash-maker-2027/Qmr-GPUI) 仓库维护。
普通构建只需检出 Qmr-Zed。Cargo 按 [Cargo.toml](Cargo.toml) 和
[Cargo.lock](Cargo.lock) 中的完整提交 SHA 下载 GPUI，无需手动克隆第二个仓库。

| 仓库 | 维护内容 |
| --- | --- |
| Qmr-Zed | 编辑器、终端协议、远程开发、字体文件、GitHub 发布包下载与应用打包 |
| Qmr-GPUI | 窗口生命周期、平台输入、文字和图形渲染、公共 HTTP 接口与调度器 |

两边都从各自的 `origin/dev` 开分支，PR 目标均为所在仓库的 `dev`。跨仓库修改先在
Qmr-GPUI 验证并推送分支，再把本仓库 8 个 GPUI 依赖的 `rev` 一起改为同一个完整
SHA。用 `cargo tree -p zed -i gpui --depth 1` 刷新锁文件，提交后验证：

```powershell
python .agents/skills/qmr-upstream/scripts/upstream_status.py --mode gpui --target HEAD
cargo check --locked --workspace --all-targets
```

先合并 GPUI，再合并编辑器。如果压缩合并或变基改变了 GPUI 的提交 SHA，先改为
`Qmr-GPUI/dev` 中可获取的提交，重新生成锁文件并复测，再删除 GPUI 开发分支。
需要回退时，先在编辑器仓库一起还原依赖、锁文件和调用代码。首次拆分还要恢复
原工作区中的库和构建配置。不要重写 GPUI 历史，旧版仍需按原 SHA 构建。

### QMR Zed releases

QMR Zed publishes x86_64 builds for Linux and Windows.

| Platform | Editor package | Remote server |
| --- | --- | --- |
| Linux x86_64 | `zed-linux-x86_64.tar.gz` | `zed-remote-server-linux-x86_64.gz` |
| Windows x86_64 | `QMRZed-x86_64.exe` (Inno Setup) | `zed-remote-server-windows-x86_64.zip` |

Each release also includes the Linux sandbox binary (`bwrap-linux-x86_64.gz`),
a JSON metadata file for each remote server, and `SHA256SUMS.txt`.

The Windows editor is installed as `QMRZed.exe`, with the `qmrzed` command in
its `bin` directory. The installed application uses its own install location, file
associations, and `%APPDATA%\QMRZed` / `%LOCALAPPDATA%\QMRZed` data directories,
separate from official Zed. The Linux installer uses `~/.local/qmrzed.app` and
`~/.local/bin/qmrzed` for stable builds.

Stable and preview builds check this fork's [releases](https://github.com/trash-maker-2027/Qmr-Zed/releases)
at startup and hourly. QMR Zed downloads newer packages in the background,
checks their SHA-256 hashes and asks before installing. Choose a channel or
turn off background checks and downloads in **Settings → General → Application Updates**.
See [Update QMR Zed](docs/src/update.md) for manual checks and configuration.

正式版和预发布版（pre）默认在启动时检查更新，之后每小时检查一次。
新版会在后台下载，通过 SHA-256 校验后由你确认安装。
在 **设置 → 常规 → 应用更新** 中可以切换更新渠道或关闭自动更新。
关闭后仍可点击 **立即检查**。两个渠道分别安装，切换渠道不会自动降级。

Windows SmartScreen may display a warning for the unsigned installer. The
installer enables "Open with QMR Zed" for files, folders, folder
backgrounds, and drives by default. On Windows 11, these entries are available
under **Show more options** even when the unsigned Explorer package cannot
register. File and folder context menus can be disabled separately during setup.

To build a release package locally, run the bundler on an x86_64 host for that
platform. Set `ZED_RELEASE_CHANNEL` to `stable`, `preview`, `nightly`, or
`dev`. By default, the scripts use `crates/zed/RELEASE_CHANNEL`.

```powershell
$env:ZED_RELEASE_CHANNEL = 'stable'
pwsh -File script/bundle-windows.ps1 -Architecture x86_64
```

```bash
export ZED_RELEASE_CHANNEL=stable
./script/bundle-linux
```

Windows needs PowerShell 7, the MSVC Rust toolchain, Visual Studio C++ and
CMake, the Windows SDK, and Inno Setup 6. The Chinese messages match 6.7.
For a portable installation, set `QMR_ISCC` to the full path to `ISCC.exe`.
Linux needs the packages installed by `script/linux`, including LLD 12 or newer.

SSH, WSL, and dev-container connections download matching remote servers from
this fork's GitHub Release. Stable releases use `YYYY.M.D`. Starting with
`2026.12.19pre1`, previews use `YYYY.M.DpreN` for the displayed version and
`vYYYY.M.DpreN` for the Git tag. Cargo and the remote server protocol keep
`YYYY.M.D-pre.N` so the version remains valid SemVer. For example, the
`zed` package in `crates/zed/Cargo.toml` and `Cargo.lock` uses `2026.12.19-pre.1`
for tag `v2026.12.19pre1`. The **QMR Zed release** workflow builds both
editor packages and their remote servers from the same
commit. A separate Linux job builds static `bwrap`. The workflow validates all
assets before publishing. Linux servers are static musl binaries. A release
version and its tag must never be reused for different source code. The
`stable` and `test` Git tags point to published commits, not to separate
download pages. Use the versioned release for downloads.

The workflow also supports a manual run against an existing tag and checks the
remote tag against the built commit before publishing. It requires no upstream
credentials or private runners. A locally built client needs the matching fork
Release before its first remote connection can download the server. The client
reports an error when the matching fork Release is missing.

### QMR Zed 发版流程

两个渠道都提供 Linux x86_64 和 Windows x86_64 的客户端、远程服务器及校验文件。

| 渠道标签 | 发版 PR 合入 | 不可变版本标签 | 构建渠道 | 发布结果 |
| --- | --- | --- | --- | --- |
| [`test`](https://github.com/trash-maker-2027/Qmr-Zed/tree/test) 测试版 | `dev` | `vYYYY.M.DpreN` | `preview` | GitHub Pre-release，不替换 Latest，不改动 `main` |
| [`stable`](https://github.com/trash-maker-2027/Qmr-Zed/tree/stable) 稳定版 | `main` | `vYYYY.M.D` | `stable` | GitHub 正式版，设为 Latest，发布后同步回 `dev` |

测试版在 Windows 上显示为 **QMR Zed Preview**，Linux 压缩包解压为 `qmrzed-preview.app`。两种版本默认共用用户配置；如需隔离，启动测试版时加上 `--user-data-dir <独立目录>`。

发布工作流使用预编译的 `cargo-about` 生成许可证清单。升级时，更新
[`script/licenses/cargo-about-version`](script/licenses/cargo-about-version) 和
[工作流](.github/workflows/qmr_release.yml) 中 Windows、Linux 两个压缩包的 `cargo_about_sha256`。
本地脚本在找不到对应版本时会用 Cargo 安装。

1. **准备版本。** 日常开发从最新的 `origin/dev` 开分支，通过 PR 合回 `dev`。发版时从选定的 `dev` 提交开 `release/<公开版本号>` 分支。预览版从 `2026.12.19pre1` 起使用 `YYYY.M.DpreN`，日期不补零，`N` 从 1 开始，同日递增，最大为 65535。以 `2026.12.19pre1` 为例，分支为 `release/2026.12.19pre1`，标签为 `v2026.12.19pre1`，公告为 `release-notes/v2026.12.19pre1.md`。`crates/zed/Cargo.toml` 和 `Cargo.lock` 里的 `zed` 版本以及远程服务器的版本校验仍用 `2026.12.19-pre.1`。转为稳定版时另开正式发版 PR，使用不带后缀的版本，重新构建；不移动已有版本标签。
2. **撰写公告。** 准备发版 PR 的助手对照上一版标签，写入 `release-notes/v<公开版本号>.md`。稳定版对比上一稳定版，测试版对比最近一次测试版或其后发布的稳定版。使用 `## New Feats` 和 `## Bug Fix`，每条用一句中文说明用户能看到的变化，省略没有内容的栏目。[公告示例](release-notes/v2026.12.2.md)
3. **合并和打标签。** 运行下方检查，通过 PR 合入表中指定的分支并保留合并提交。拉取最新远程分支，在合并提交上创建 `check-version` 输出的版本标签；`check-tag` 会校验版本、锁文件、标签提交和目标分支的第一父提交历史。仅推送这个版本标签到 `origin`。

```bash
# 发版 PR 合并前
python script/qmr-release.py check-version
python script/qmr-release.py check-notes
python script/test-qmr-release.py

# 合并后，将 MERGE_COMMIT 设为发版 PR 的合并提交
git fetch --no-tags origin dev main
git switch --detach "$MERGE_COMMIT"
tag=$(python script/qmr-release.py check-version)
git tag -a "$tag" -m "QMR Zed $tag"
python script/qmr-release.py check-tag --tag "$tag" && git push origin "refs/tags/$tag"
```

4. **发布。** 工作流验证客户端、远程服务器和校验文件后发布 Release，再将对应的渠道标签更新到这次发布的提交。`stable` 和 `test` 不触发构建，不要手动移动它们。下载请使用[版本发布页](https://github.com/trash-maker-2027/Qmr-Zed/releases)。Windows 安装包显示公开版本号，文件版本用第四段数字记录预览序号（例如 `2026.12.19.1`）。
5. **重试与同步。** 构建中断时，在原工作流重跑失败任务；若源码要改，用新版本号。发布后只有渠道标签更新失败时，单独重跑 `update-channel`。正式版发布后，`sync-dev` 优先快进，期间有新开发时保留双方提交。遇到冲突，从最新 `dev` 开同步分支，合入已发布标签并解决冲突，再通过 PR 合回 `dev`。若推送时 `dev` 刚有更新，可重跑同步任务。

### Help and contributions

- [Download QMR Zed and read release notes](https://github.com/trash-maker-2027/Qmr-Zed/releases)
- [Report a problem or request a feature](https://github.com/trash-maker-2027/Qmr-Zed/issues/new/choose)
- [Contribute to QMR Zed](CONTRIBUTING.md)

The [upstream Zed documentation](https://zed.dev/docs) is a reference for
shared editor features. Use this repository's instructions for installation,
updates, configuration paths and supported features. Zed's hosted plans,
built-in AI and support channels do not describe QMR Zed.

### Licensing

QMR Zed retains the upstream [GPL-3.0-or-later](LICENSE-GPL) and
[Apache-2.0](LICENSE-APACHE) licenses. See the individual packages for their licenses.

License information for third party dependencies must be correctly provided for CI to pass.

We use [`cargo-about`](https://github.com/EmbarkStudios/cargo-about) to automatically comply with open source licenses. If CI is failing, check the following:

- Is it showing a `no license specified` error for a crate you've created? If so, add `publish = false` under `[package]` in your crate's Cargo.toml.
- Is the error `failed to satisfy license requirements` for a dependency? If so, first determine what license the project has and whether this system is sufficient to comply with this license's requirements. If you're unsure, ask a lawyer. Once you've verified that this system is acceptable add the license's SPDX identifier to the `accepted` array in `script/licenses/zed-licenses.toml`.
- Is `cargo-about` unable to find the license for a dependency? If so, add a clarification field at the end of `script/licenses/zed-licenses.toml`, as specified in the [cargo-about book](https://embarkstudios.github.io/cargo-about/cli/generate/config.html#crate-configuration).
