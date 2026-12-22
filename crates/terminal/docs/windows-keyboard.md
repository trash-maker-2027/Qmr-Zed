# Windows 键盘输入设计

**已在 Windows 本地 ConPTY 会话中默认启用。** 代码基线为 `origin/dev@5665ec5001`。目标是：在相同键盘布局、修饰键、终端模式和事件顺序下，QMR 向本地 Windows 终端写入的按键数据与 [Windows Terminal 1.25.3131.0][release] 一致。对照数据见 [Windows Terminal 控件实测样例](windows-keyboard-cases.json)。

## 1. 用户会看到什么

**默认传递真实按键。** 不要求修改 Codex、PowerShell 配置或安装 Windows Terminal，不识别进程名，不用备用屏幕、括号粘贴或标题判断当前程序。Shift+Enter 不再与 Ctrl+J 合并，也不强制所有程序把它解释为换行。

| 场景 | 目标行为 |
| --- | --- |
| 原生 Windows `pwsh → codex` | 默认快捷键下，Shift+Enter 换行、Enter 提交。用 `/keymap debug` 验证 `shift-enter`、`enter`、`ctrl-j`、`ctrl-enter` 可区分。`--no-alt-screen` 同样适用。 |
| PowerShell + PSReadLine | Shift+Enter 交给当前的 `AddLine` 或用户自定义绑定。正常退出 Codex 后不重启终端也能继续使用。Ctrl+G 外部编辑器交接的例外见第 7 节。 |
| CMD、未加载 PSReadLine 的 PowerShell | **Shift+Enter 可能执行当前命令。** 这是选择原生语义的明确代价。上线前告知用户，不为 CMD 暗中改发 Ctrl+J。 |
| WSL、SSH、其他读取 VT 字节的程序 | 与相同连接方式下的 Windows Terminal 对照。未协商增强键盘协议时，应用可能只收到 CR，不能保证所有程序都能区分 Shift+Enter。 |
| QMR 工作区快捷键、搜索、复制、终端 vi 模式 | 仍由 QMR 先处理。只对齐转交给终端的输入，不照搬 Windows Terminal 的应用快捷键，例如 [Alt+Enter 切换全屏][defaults]。 |

**按连接划分范围。** Windows 客户端通过 [`open_pty`](../src/alacritty.rs) 创建的 ConPTY 使用这条路径，包括随包分发和系统回退的 ConPTY，也包括在本地 ConPTY 中启动的 `wsl.exe`、`ssh.exe` 和交互式任务。[远程项目可以先创建本地连接命令](../../project/src/terminals.rs)，因此 `is_remote_terminal` 不能决定编码方式。直接连接的字节流、`DisplayOnly`、`no_pty` 子进程和其他操作系统不启用此能力。不改渲染器、滚动历史、远程传输或编辑器的快捷键体系。

## 2. 对齐哪一层

旧版 [`to_esc_str`](../src/mappings/keys.rs) 把 Shift+Enter 和 Ctrl+J 都映射为 `0A`。本机 ConPTY 从该字节还原出 `VK_RETURN + Ctrl`，Codex 因此识别为 Ctrl+Enter。收到首条 Win32 记录后，[ConPTY 的输入解析器][conpty-received] 还会改变 [Esc 分包处理][conpty-esc] 和 [F3 与光标位置报告的区分方式][conpty-f3]。只改一个按键会令后续传统序列产生歧义。关闭输出侧的 9001 模式也不能清除这段输入历史。

采用 **Windows Terminal 的按键与字符分流、协议选择和编码算法**，在 Rust 中实现，按微软控件的实际输出验收。沿用现有 GPUI、Alacritty 和 ConPTY。微软的 [TerminalInput 是内部静态库][input-lib]；[控件的 C 接口][control-exports] 则会[创建子窗口、渲染器和另一份终端状态][control-init]。把它嵌入产品仅用于取字节，会产生两份屏幕和协议状态。官方控件只用来生成对照数据，不作为安装依赖。

```text
ConPTY 输出 → VTE 解析器 → 更新当前 PTY 的模式
                             ↓
Windows 消息 → GPUI 分发 → 键盘编码器 ───┐
终端查询回复 ────────────────────────────┤
输入法提交、粘贴、显式文本、脚本、鼠标 ──┴→ 有序写队列 → ConPTY
```

| 所属模块 | 负责 | 不负责 |
| --- | --- | --- |
| [`gpui_platform_windows`](https://github.com/trash-maker-2027/Qmr-GPUI/blob/1c184b4e7f071d0aa663066f82081a0603e6c9f8/crates/gpui_platform_windows/src/events.rs) | 采集 Win32 消息、键盘布局、修饰键、字符及输入法状态，决定是否调用 `TranslateMessage` | 识别 ConPTY 或拼转义序列 |
| [`gpui::Window`](https://github.com/trash-maker-2027/Qmr-GPUI/blob/1c184b4e7f071d0aa663066f82081a0603e6c9f8/crates/gpui/src/window.rs) | 在普通快捷键分发、等待多键快捷键、回放时保留事件来源及接收者 | 持有终端模式或依赖 `terminal` |
| [`terminal_view`](../../terminal_view/src/terminal_view.rs) | 处理焦点、只读、选择、vi、按键转交、粘贴等动作 | 引入 Alacritty 类型或自行判断编码协议 |
| [`terminal`](../src/terminal.rs) | 维护会话、转换按键、区分用户操作与协议回复、统一排队写入 | 根据应用名称修补按键 |
| [`terminal::alacritty`](../src/alacritty.rs) 及解析器 | 解析模式、维护屏幕相关状态、生成或转交查询回复 | 依靠最近一次绘制的快照选择键盘协议 |

## 3. 每个 PTY 的协议状态

ConPTY [在启动时向终端输出 `CSI ? 9001 h`][startup]。方向是 **ConPTY → QMR**；QMR 不往输入管道发送这个启用请求。收到后也不必另发确认，只有显式查询才回复。下文 `CSI` 默认是 `ESC [`，参数间的空格仅为便于阅读。

遵循 [Windows Terminal 的默认设置][ms-settings]：不强制传统 VT，允许 Kitty 键盘协议。`win32_requested`、活动屏幕的 Kitty 标志和最终所用编码是三个不同概念。**每次实际编码时**按以下顺序选择：

1. 当前屏幕的 Kitty 标志非零：走 [Kitty 处理][handle-key]。某个键不使用扩展表示时，按微软的常规 VT 规则处理该键，不退回 Win32。
2. 否则，`win32_requested` 为真：所有转交的按键，包括修饰键、重复和松开，都用 Win32 记录。不能只给有歧义的键换编码。
3. 否则走 Windows Terminal 的传统 VT 编码。尚未收到请求时不抢先启用 9001，也不等待指定毫秒数。这里 Shift+Enter 通常为 CR，Ctrl+J 为 LF，不能直接复用 QMR 的旧映射。

| 输出中的操作 | 状态或回复 |
| --- | --- |
| 新 PTY；`CSI ? 9001 h / l` | 新建时关闭；之后分别置位或清除。切换主屏和备用屏不改变 9001。 |
| `CSI ? 9001 $ p` | 已开启回 `CSI ? 9001 ; 1 $ y`，支持但关闭回 `CSI ? 9001 ; 2 $ y`。即使 Kitty 暂时优先，仍报告 9001 本身的状态。旧实现不支持时才回 0。 |
| `CSI ? 2004 h / l`、`CSI ? 2004 $ p` | 括号粘贴独立维护、独立回复。Codex 会同时查询 2004 和 9001，必须按收到的顺序各回复一次。[Codex 的 Windows 协商][codex-modes] |
| `CSI > f u`、`CSI < n u`、`CSI = f ; m u`、`CSI ? u` | 依次为压栈、弹栈、修改栈顶、查询。只保留低 5 位。`m` 缺省或 1 替换，2 按位添加，3 按位清除，其他值不修改。`n` 省略为 1，显式 0 不弹栈。查询回 `CSI ? f u`。 |
| `CSI ? 1049 h / l` | [两套 Kitty 栈][kitty-state]，每套深度 8，满时丢最早一项。返回主屏时清空备用屏栈，恢复主屏栈。栈顶显式 0 时仍能使用 Win32。 |
| `CSI ! p`（软复位）、`ESC c`（硬复位） | [软复位][resets]重置光标键和数字键盘模式，保留 9001 和 Kitty；硬复位恢复初态。若 ConPTY 随后[补发 9001 请求][reassert]，照序重新应用。清空显示、重绘、设置更新不是硬复位。 |
| 其他编码状态 | 覆盖光标键 `?1`、ANSI/VT52 `?2` 与 `ESC <`、自动重复 `?8`、小键盘 `?66` 与 `ESC = / >`、退格 `?67`、换行 `20`、焦点 `?1004` 和 `ESC SP F/G` 的 7/8 位控制符。按[稳定版功能开关][keypad-feature]核对小键盘行为，不能以开发版推断。 |

**按下时确定接收者，不锁定整次按键的编码协议。** 例如按下 Enter 后、`WM_CHAR` 前应用启用了 Kitty，则字符用 Kitty 编码；松开前弹栈恢复 Win32，则松开按 Win32 编码。这和只为 Shift+Enter 人为切换编码不同。见 `deferred-output-changes-encoding` 和 `mode-change-after-key-down` 两组对照。

## 4. Windows 消息怎样变成按键

### 4.1 保留原始信息

[GPUI 目前在翻译消息之前匹配快捷键](https://github.com/trash-maker-2027/Qmr-GPUI/blob/1c184b4e7f071d0aa663066f82081a0603e6c9f8/crates/gpui_platform_windows/src/platform.rs)，`handle_key_event` 会把单独的修饰键合并为 `ModifiersChanged`，`parse_char_message` 会过滤控制字符。到 [`Keystroke`](https://github.com/trash-maker-2027/Qmr-GPUI/blob/1c184b4e7f071d0aa663066f82081a0603e6c9f8/crates/gpui/src/platform/keystroke.rs) 时，已经不能可靠地区分主键盘 Enter、数字键盘 Enter 或 Ctrl+J。

在 Windows 平台输入回调中增加**可选的原生事件上下文**。它和现有 `PlatformInput` 一起分发，不加入 `Keystroke` 的哈希、相等比较、快捷键字符串或序列化。即使 GPUI 的左右修饰键合并结果未变，也要保留实际的左右键按下和松开。

[`PlatformWindow`](https://github.com/trash-maker-2027/Qmr-GPUI/blob/1c184b4e7f071d0aa663066f82081a0603e6c9f8/crates/gpui/src/platform.rs) 使用 [Windows 专用回调](https://github.com/trash-maker-2027/Qmr-GPUI/blob/1c184b4e7f071d0aa663066f82081a0603e6c9f8/crates/gpui/src/window/windows_keyboard.rs)，携带原生消息和可选的普通 GPUI 事件。普通事件仍通过 `Window::dispatch_event_inner` 分发一次，不再额外调用旧回调。`Window` 只在本次分发期间向动作和监听器暴露原生上下文，嵌套分发结束时恢复外层上下文。由终端视图注册一个随焦点生效的接收接口；GPUI 只持有不透明标识和回调，视图通过弱引用检查目标会话是否仍存在。这样既能在动作和字符消息之间关联按键，又不用让 GPUI 依赖终端类型。

- 按键消息：时间戳、按下或松开、原始虚拟键码（VK）、扫描码、扩展位、重复次数、之前是否按下、修饰键及锁定状态、当前键盘布局和输入法状态。采集时机是消息到达 UI 线程时，不在 PTY 线程重新获取键盘状态。
- 字符消息：传递原始 UTF-16 码元、扫描码、扩展位和当时的修饰键；保留 `WM_CHAR` 的 `lParam`。仅终端可在普通文本过滤之前接收控制字符。未接管的输入继续走 GPUI 原有流程。
- [修饰键位][control-bits]区分左右 Alt、左右 Ctrl、Shift、Num/Caps/Scroll Lock 和 `ENHANCED_KEY`。主 Enter 和数字键盘 Enter 都是 VK 13、扫描码 28，后者多 `0x100`。Windows 键本身遵循[控件的系统键处理][key-routing]，不变成可输入文本。

### 4.2 按下、字符、松开分开处理

对齐 [`Terminal::SendKeyEvent`、`SendCharEvent`][key-char] 和 [字符转换与虚拟键恢复][key-recovery]。不要用 GPUI 的 `key_char` 推断控制字符，也不要把常见按键都当成固定美式键盘。

1. **按下**：保存原始 VK 和扫描码。缺扫描码时按当前布局补查。以 [`ToUnicodeEx`][to-unicode] 试算字符（只用 Shift/Ctrl/Alt 状态，标志 `0x5`，不改动死键状态）。返回多个 UTF-16 码元时要等待全部字符消息，不能将无法放进单个字段的文本视作无字符。单码元的 Tab、仅按 Alt 的组合以及没有字符的功能键直接在按下时编码。VK 无效或扫描码无法补全时，留给字符路径处理。
2. **字符**：优先取扫描码匹配的上一次 VK，消费后清除；不匹配时先用扫描码查 VK，再以 `VkKeyScanW` 查字符，无法对应时用 0。发一次按下记录。不得再把同一字符交给 `replace_text_in_range`。Ctrl+J 与 Ctrl+Enter 的字符同为 10，此时要保留 VK 74 与 13 的区别。
3. **松开**：用松开时的键盘状态重新取得字符和修饰键，不能复制按下记录只改 `Kd`。先放开 Shift 再放开 A 的样例中，按下为 65、松开为 97。长按时按实际事件逐次处理；本版 TerminalCore 每次构造记录时 `Rc=1`，不能同时展开重复次数又把累计次数填入记录。
4. **输入法和特殊输入**：`VK_PROCESSKEY` 和预编辑中的确认、翻页、取消交给输入法；[组合结果走文本提交][ime]，不为中文结果伪造一组键。`VK_PACKET` 允许系统产生 Unicode 字符，不用当前布局重打文本；`WM_DEADCHAR` 和 `WM_SYSDEADCHAR` 等待系统合成。AltGr 的可打印输入不被 Ctrl+Alt 快捷键抢走，Alt+数字键盘的中间数字不重复写出。真实字符事件中的代理对在 Win32 模式逐码元编码；输入法一次提交的完整字符串仍是文本。

**把停止 GPUI 冒泡和请求 Windows 翻译字符分开。** 原先 `handle_keydown_msg` 主要靠 `propagate` 决定是否调用 [`TranslateMessage`][translate]。如果只是停止冒泡，Windows 将没有机会生成 Enter 的 CR；如果两边都发送，Enter 会重复。普通消息循环和 `run_foreground_task` 内的嵌套循环共用以下处理逻辑：

| 返回值 | GPUI 和平台各做什么 |
| --- | --- |
| `Continue` | 未由终端处理，沿用 Windows 的翻译和默认窗口处理。 |
| `Compose` | 原生接收者把按键交给输入法或 Alt+数字键盘组合输入。仍由 Windows 翻译，在登记下一次按下之前先分发本窗口已排队的字符。 |
| `Handled` | GPUI 停止冒泡，平台不再翻译或再次分发同一按键。适用于已直接编码的键和已执行的快捷键。 |
| `Translate` | GPUI 停止冒泡；GPUI 记住目标，对原始消息仅调用一次 `TranslateMessage`，后续字符交给同一目标，不能再由普通文本处理器发送。 |

`WM_CHAR` 不带 GPUI 事件编号。每次按下都有独立的 `Press`，按窗口、扫描码、扩展位和消息顺序关联字符。Windows 将字符放在队尾，松键消息可能排在前面。[`dispatch_queued_text`](https://github.com/trash-maker-2027/Qmr-GPUI/blob/1c184b4e7f071d0aa663066f82081a0603e6c9f8/crates/gpui_platform_windows/src/platform.rs) 按顺序分发本窗口的字符和死键消息，不因队首字符属于另一个扫描码而停止，也不提前处理按键或其他窗口的消息。如果松键仍然先到，就把它和原始按下一起保留，等最后一个码元到达再转交。这样即使快捷键已匹配，迟到的前缀字符也仍属于该快捷键。如果系统没有生成字符，下次在相同位置重新按下时结束旧的等待。

**输入法确认。** `WM_IME_ENDCOMPOSITION` 和松键都可能早于确认键产生的 `WM_CHAR`。GPUI 记下输入法接管的按键位置，同一次长按的重复事件仍交给输入法。相同位置的下一次按下若预期得到控制字符，还要比对码元。例如 Ctrl+Enter 等待 LF（10），迟到的确认键 CR（13）仍由普通文本处理器过滤，不会替代 LF。普通按键的松开事件处理完后清除该位置的标记，窗口失活时全部清除。

**切换输入法。** 用微软拼音输入 `dsa`，不选词，直接按 Win + Space 切到美式键盘。Windows 可能只通知[组合输入结束][ime-end]和[输入语言变更][input-language]，既没有提交结果，也没有发来空的预编辑字符串。此时带下划线的拼音应立即消失，`dsa` 不会写入 PTY。若在拼音输入法内部切换中英文时收到提交结果，仍按正常流程写入一次。

同一窗口内切换窗格后，输入法可能继续原来的组合。GPUI 跟踪实际收到预编辑的控件，只清除其中尚未确认的标记。若另一个窗格或右键菜单在清理前已取得输入焦点，原终端自行清除预编辑。仅窗口失活、焦点仍在原终端时保留当前组合。

### 4.3 Win32 报文

按[微软的编码实现][win32-encode]将 `KEY_EVENT_RECORD` 序列化为 `CSI Vk;Sc;Uc;Kd;Cs;Rc _`。六个无符号十进制字段分别是虚拟键、扫描码、UTF-16 码元、按下标记、控制键状态和重复次数，字段间没有空格。默认 CSI 为 `1B 5B`，开启 S8C1T 后为 U+009B，在 UTF-8 管道中是 `C2 9B`。

以下为左 Shift、主 Enter、无锁定键、9001 已开启时的控件实测输出：

| 输入事件 | 写到 PTY |
| --- | --- |
| Shift 按下 | `ESC[16;42;0;1;16;1_` |
| Enter 按下 | 不写，等待字符 |
| 字符 CR | `ESC[13;28;13;1;16;1_` |
| Enter 松开 | `ESC[13;28;13;0;16;1_` |
| Shift 松开 | `ESC[16;42;0;0;0;1_` |

这些值是一次输入的结果，不是要硬编码的宏。右 Shift、按键释放顺序、锁定键、布局和数字键盘都会影响字段。

### 4.4 Kitty 与传统 VT

以 [`TerminalInput::HandleKey`][handle-key] 的顺序实现非 Win32 分支：合成代理对，处理无 VK 文本，跟踪重复、真实修饰键和 AltGr，按协议过滤松开事件，再由 [`_encodeKitty`][kitty-encode]、[`_encodeRegular`][regular-encode] 和格式化逻辑输出。使用相同的键盘布局快照处理替代键码与附带文本。这些处理发生在 Win32 分支之后，不应改写原生记录的修饰键位。

- Ctrl 和 Alt 同时按下且产生图形字符时，按 AltGr 文本处理；两侧 Ctrl 同时按下时保留 Ctrl 语义。[微软代码][handle-key] 中虽有 50 毫秒的判断，这个版本并未更新用来比较的两个时间值。实测左 Ctrl 与右 Alt 间隔 80 或 180 毫秒时，控件仍写入 `@`、`{`、`x`。若在 QMR 单独启用这项时间判断，就会把它们误转成 NUL、Esc、Ctrl+X。
- Kitty 的 1、2、4、8、16 分别控制消除歧义、事件类型、替代键、全部按键转义和关联文本。`>1u` 下 Shift+Enter 为 `CSI 13;2u`；`>31u` 时还会报告修饰键和松开。`>1u` 下 Shift+F3 为 `CSI 13;2~`，与传统 VT 的 `CSI 1;2R` 不同。
- 消除歧义本身不会让小键盘功能键附带文本。以无锁定键的小键盘加号为例，`>17u` 下为 `CSI 57413u`；`>25u` 同时开启全部按键转义，才会写出 `CSI 57413;;43u`。
- 整套模式用[微软现有键盘测试][ms-tests]和实测样例交叉核对，包括普通字符、F1–F12、方向与编辑键、数字键盘、控制字符、重复与修饰键。即便小键盘模式查询回报开启，稳定版的传统 VT 数字键盘 Enter 仍为 CR，见 `keypad-stable-build`。

## 5. 快捷键和焦点归属

[`Window::dispatch_key_event`](https://github.com/trash-maker-2027/Qmr-GPUI/blob/1c184b4e7f071d0aa663066f82081a0603e6c9f8/crates/gpui/src/window.rs) 先处理拦截器和快捷键，再调用元素的按键监听器。很多 Enter、Esc、Ctrl 组合会通过动作到达终端，单加 `on_key_down` 或 `on_key_up` 都不够。

| 来源 | 设计行为 |
| --- | --- |
| 未被消费的物理按键 | `TerminalView` 接收原生上下文，按上节处理。vi 模式先做本地导航，终端只读时不向 PTY 发键。对需要字符的按键，`key_down` 里的 `prefer_character_input` 分支保留翻译目标，不能直接丢掉原始事件。 |
| [Windows 默认快捷键](../../../assets/keymaps/default-windows.json)里的按键转交 | 增加内部 `ForwardKey` 动作，沿用当前物理事件。替换把按键映射回自身的 `SendKeystroke`，包括 `WorkspaceTerminal > Terminal` 的 Ctrl+W。Alt+B、Alt+F、Alt+.、Ctrl+Delete 和 Ctrl+Backspace 也改为转交原键，不再代发 ESC 前缀、Alt+D 或 Ctrl+W。 |
| QMR 本地动作 | 有选区的 Ctrl+C 复制，普通 Ctrl+C 转交；[有选区的 Esc 先取消选择][selection]，无选区时将 Esc 交给应用。搜索、切换、关闭、粘贴和 vi 模式快捷键保留优先级。原有 Shift 导航在主屏滚动、备用屏向下传递；后者仍使用原生上下文。 |
| 用户显式 `terminal::SendKeystroke` | 表示一个合成按键，不借用触发它的实体键。按目标布局和命名键表构造所需的按下、字符、松开，再交给相同编码器。修饰键只补缺失部分，只释放本次合成的部分。无法表达的按键报告不支持，不偷偷改发旧 VT。 |
| 用户显式 `terminal::SendText` | 保持原始字符串语义，允许用户自行指定转义序列，不尝试还原按键。用户显式写入裸 ESC 仍有固有歧义。 |

仅在支持新输入路径的会话向 `dispatch_context` 增加 `windows_terminal_input`，用于限定默认转交动作。这个上下文描述后端能力，不随 9001、Kitty 或屏幕变化。给明确的用户绑定和更具体的选区、面板动作保留优先级。无原始事件的测试或程序化触发使用合成路径，不读取最近一次物理按键。

不自动删除旧的个人配置。例如用户曾将 Shift+Enter 绑定到 `SendText "\n"`，该动作仍会发送 LF；曾在 Codex 中给 Ctrl+Enter 添加换行绑定，则新路径下真正的 Ctrl+Enter 也会换行。排查时先用干净配置和 `/keymap debug` 区分输入协议与用户绑定。

[`PendingInput`](https://github.com/trash-maker-2027/Qmr-GPUI/blob/1c184b4e7f071d0aa663066f82081a0603e6c9f8/crates/gpui/src/window.rs) 与 [`Replay`](https://github.com/trash-maker-2027/Qmr-GPUI/blob/1c184b4e7f071d0aa663066f82081a0603e6c9f8/crates/gpui/src/key_dispatch.rs) 分别保留每个待定按键的来源和一次回放消耗的按键数；相同键连续出现时不能按键名匹配。等待多键快捷键期间可捕获字符、重复及已到达的松开，先不写 PTY。匹配本地动作后丢弃；失败或超时回放时按原顺序交给原终端一次，已转交的字符禁止再走 `dispatch_input`。不能把动作执行期间嵌套分发的另一个按键误认为原按键。

按窗口维护按键归属，以扫描码和扩展位区分实体键，零扫描码补用 VK。接收接口记录原视图的弱引用、PTY 会话标识和焦点切换序号。已被本地动作消费的键不向终端单独发松开；已转交的独立修饰键仍需处理自己的松开。切换终端后，旧键的重复与字符不能进入新终端；同窗口仍能收到的松开只回原会话。窗口失焦、会话释放或视图变为只读时，取消未完成的翻译及回放，清理重复和组合状态。不要向新焦点补造按键，也不因失焦重置 9001。

## 6. 解析与写入顺序

### 6.1 只解析一遍输出

上游版本为 [`alacritty_terminal@4c129667ce`][alac-loop] 与 [`vte 0.15.0`][vte-ansi]。Alacritty 的事件循环直接把字节交给 `ansi::Processor` 和 `Term`。原始实现中，9001 会被解析为 `PrivateMode::Unknown(9001)`，随后被[忽略或回报不支持][alac-modes]。只在 QMR 的 `Modes` 加一位不会生效。

**选定做法：在现有解析链上增加可选的 Windows 输入支持。** 使用[仓库内的固定版本](../../../vendor/README.md)：工作区的 `alacritty_terminal` 使用路径依赖，`vte` 使用 `[patch.crates-io]` 保证与直接依赖共用同一版本。只引入必要的库源码，记录来源、版本、许可证和本地差异，不复制整个应用，不在构建时修改 Cargo 缓存。Windows ConPTY 实例显式启用新行为；普通 ANSI 文本解析和其他平台继续用现有行为。

- **VTE 负责语法。** 通过现有 `Handler` 私有模式、查询、键盘模式回调转交已支持的序列；补充软复位、7/8 位控制符、VT52 回到 ANSI 等现有接口无法表达的操作。保留省略参数与显式 0 的区别，拒绝不适用的子参数，不在 `param[0]` 截断后误认 `?9001:3l`。例如当前 [参数收集][vte-params] 和 `next_param_or(1)` 会让 `CSI <0u` 变成弹一次，微软控件实测为不弹。限定在相应键盘命令内修正，不能全局替换其他 ANSI 参数的默认值。
- **Alacritty 的每个 `Term` 持有协议状态。** 保留已有光标键、主备屏、粘贴等状态，在同一处维护 9001 和缺失的输入标志。上游的 [Kitty 模式栈][alac-kitty] 与微软在容量、直接修改栈顶和退出备用屏时的行为不同，Windows 路径要统一设置、查询和编码所读的值。每条查询只有一个应答者，不能先由 Alacritty 回 0 再补发 1。
- **同步输出只延迟展示。** 上游 [VTE 会暂存同步区间的字节][vte-sync]。Windows 路径继续解析模式并回复查询。开始一次新的同步刷新时，保存此前完整可见的内容和光标，不复制滚动历史。即使一次读取中先后出现 `?2026l` 和 `?2026h`，事件循环也会通知重绘，UI 取最近的完整快照，不显示下一帧写到一半的内容。只保留一帧，UI 尚未读取时复用其缓冲区。重复发送开始序列不会延长同一帧的期限，持续有输出时也会检查超时。退出前最后一次读取若仍未结束同步，主动结束并通知重绘。
- **不扫描原始字符串。** 解析器处理分包、合并读取、多参数、OSC/DCS、异常和复位。不能用 `contains("?9001h")` 检测模式，也不在另一套解析器中重复消费输出。

### 6.2 编码与排队的一致性

`Terminal` 为每个活跃 PTY 持有独立的 Windows 按键编码器，保存布局相关信息、代理对、重复和修饰键跟踪状态。`Term` 持有应用请求的模式，渲染快照只是副本。按以下顺序连接二者：

1. `spawn_event_loop` 复用 `new_term` 注册的 `ZedListener`，在启动事件循环前通过 `OnceLock` 关联当前 `PtySender` 的弱引用。通常 `PtyWrite` 在解析时直接排队。颜色、像素尺寸和剪贴板查询要等 UI 提供数据，解析时先为回复保留位置。后续的按键、粘贴和直接回复依次跟在最近的待处理查询后。UI 按序处理每条查询，先发送该查询的回复，再发送下一条查询之前积累的写入。这样 `OSC 11;? ST` 的回复不会被后来的 `CSI c` 超过，解析线程也无需持锁等 UI。
2. UI 线程在进入终端锁前完成按键归属、布局取样和 Windows API 调用。取[现有 `Term` 锁](../src/alacritty.rs)，读取最新输入模式，执行纯编码并通过 `PtySender` 排队。仅将短时状态读取、编码和非阻塞入队放在锁内。**不得使用 `last_content.mode` 决定下一枚按键的协议**，也不要持锁调用会再次取锁的 `Terminal::input`、更新 GPUI 实体或进行管道 I/O。
3. 写入统一经过现有事件循环。一条 Win32 记录、一次合成按键或一次完整粘贴各自作为一个队列项；分段写入按偏移继续。键盘输入、`?9001$p` 和光标位置查询回复在同一通道排序。写入失败要区分队列关闭和入队后唤醒失败，避免重发已入队数据。观测协议选择和计数即可，避免把可逆的按键报文写进常规日志。
4. 新建、复制、重启终端都从新状态开始。旧会话的查询回复、待处理字符和按键不能借用新会话的发送通道。子进程退出释放通道；改光标外观或切换面板不重建键盘状态。

### 6.3 字节之外的副作用

[`Terminal::input / write_input`](../src/terminal.rs) 还会终止启动命令等待、设置 `keyboard_input_sent`、记录工作目录边界、滚到底部并清除选择。Win32 的 Enter 报文含十进制数字 `13`，不含字节 `0D`。不能再靠查找字节判断用户是否按了 Enter。

将这些行为从字节写入中拆出：按键编码返回字节和操作语义。一次实际的非修饰键按下或用户文本提交触发原有输入副作用；等待 `WM_CHAR` 的按下先阻止迟到的启动脚本，字符到达后不重复记账。对本地可能提交命令的 Return 按下按逻辑记录 `pending_cwd_boundary`，不对松开重复记录。纯修饰键、松开、协议回复和焦点事件不标记用户已输入。`write_init_command` 仍不算用户操作。

| 非键盘输入 | 路径 |
| --- | --- |
| IME 预编辑与提交 | [`terminal_element.rs`](../../terminal_view/src/terminal_element.rs) 只绘制预编辑；提交文本由 `commit_text` 写一次。 |
| 文本、文件路径粘贴 | 公共入口区分文本粘贴和显式原始文本。Windows 的粘贴按 [`FilterStringForPaste`][paste-filter] 统一 CRLF/LF 为 CR，过滤 HT、CR、LF 之外的 C0、DEL 和 C1；按当前 `?2004` 状态[加一对括号粘贴标记][paste-core]。不把换行伪装成粘贴。 |
| 图片粘贴 | 保留 QMR 的剪贴板图片功能。`forward_ctrl_v` 表示交给应用的 Ctrl+V，改走合成按键，不能把图片字节当文本。 |
| 焦点、鼠标、协议回复、启动脚本 | 焦点遵循 `?1004`，鼠标沿用独立协议，脚本和回复按协议写原始内容。光标位置回复 `CSI 1;2R` 可以原样发送；用户按 Shift+F3 时则按键盘协议编码。 |

## 7. 如何验收

### 已验证的参照行为

2026-12-12 在 Windows x64（build 26300）上，把微软控件的写入回调接到 [QMR 开发版指定的 ConPTY](../../zed/build.rs) 1.25.261109001，反向将 PTY 输出送回控件。控件接收测试生成的按键、字符和松开事件，不是手写预期字节直接注入 ConPTY。下表验证的是目标行为，尚未经过 QMR 的 GPUI 分发。

| 检查 | 结果 |
| --- | --- |
| PowerShell 7.7.1 → Windows Codex CLI 0.177.3，临时配置，无快捷键覆盖 | Codex 查询 2004 和 9001，控件依次回报两者已开启。用 Ctrl+G 读取未提交的草稿，默认模式与 `--no-alt-screen` 下均为 `a\nb\nc`。 |
| 只把主设备属性回复换成 Alacritty 的 `CSI ? 6 c`，其余照旧 | 两种屏幕模式下仍为三行。无需把 QMR 的终端标识改成 Windows Terminal 才能换行。 |
| `/keymap debug` 与退出后的 PowerShell | 能区分 Shift+Enter、Ctrl+J、Ctrl+Enter、Enter；Esc、Shift+F3、Alt+[ 可识别。未启动外部编辑器、正常退出后，同一会话的 PSReadLine 仍能用 Shift+Enter 续行。 |
| CMD 中输入 `echo test`，只按 Shift+Enter | 输出 `test` 并回到提示符，确认原生命令执行语义。 |

### QMR Zed 联调结果

用本分支构建的 `qmrzed.exe`、独立用户目录和测试桌面启动 `pwsh -NoProfile`，在提示符中启动未覆盖快捷键的 Windows Codex CLI 0.177.3。测试程序向该窗口投递按下、松开消息，按键状态只设置在测试桌面的输入队列。由 GPUI 分发并调用 Windows 的 `TranslateMessage`，不直接向 PTY 填入预期结果。使用临时 `CODEX_HOME`、`--no-daemon` 和离线测试服务地址，未向模型发送请求。

| 检查 | 实测结果 |
| --- | --- |
| 默认模式与 `--no-alt-screen` | 按 `a`、Shift+Enter、`b`、Shift+Enter、`c`，每一步都检查没有提前提交。再按一次 Enter，历史中只增加一条 `a\nb\nc`。正常退出后，PSReadLine 的编辑缓冲区为 `1\n2`。 |
| 两种 ConPTY | 随包的 1.25.261109001 与本机 Windows API 回退均通过三行输入、单次提交和正常退出测试。`ReadConsoleInputW` 能区分主 Enter、Shift+Enter、Ctrl+J 和 Ctrl+Enter。 |
| 连续输入和修改键 | Esc 后紧接 b、Shift/Ctrl+F3、Alt+[ 后紧接 A、Tab 与 Ctrl+I、数字键盘 Enter、Ctrl+Backspace、Ctrl+Delete 以及 Alt+B/F/. 均检查了实际记录。批量投递按下与松开时，字符不晚于松开；先放 Shift 再放 A，松开 A 的字符为 97。 |
| VT 读取者 | 直接读取 VT 字节时 Shift+Enter 是 CR；启用 Win32 报告时收到完整记录；请求 Kitty `>3u` 时收到 `CSI 13;2u`。分别验证了 2004 与 9001 查询的顺序。本机系统 ConPTY 会自行回答部分查询，子进程看到的 9001 初始状态可以和 QMR 收到的启动请求不同。另用 Windows OpenSSH 客户端连接本机回环测试服务，确认服务器端收到 CR、LF、Esc 与带修饰键的功能键序列。 |
| 混合查询 | 随包 ConPTY 下，先查背景色再查设备属性、先查前景色再查 9001、先查像素尺寸再查字符尺寸，回复均按查询顺序到达。 |
| 未结束同步刷新 | 输出 `CSI ? 2026 h` 和 45 个字符后直接以状态码 19 退出。最后一行可以显示，Shift+PageUp 能滚动，与退出前发送结束序列的对照组一致。 |
| 连续同步刷新 | 每次写入同时结束上一帧并开始下一帧。随包 ConPTY 下，以约 63 毫秒的间隔写入 30 帧，绘制日志出现了全部 30 个完整帧的长度，没有出现下一帧的占位内容。 |
| 模拟输入法确认 | 在 `a` 和 `b` 之间模拟组合期间的 Enter，让结束通知先于回车字符到达。Codex 草稿为 `ab`，没有新增历史。额外投递一个独立的 `中` 字后，草稿为 `a中b`。再按一次普通 Enter，历史只增加一条 `a中b`。 |
| 确认后立即按键 | 用 `ReadConsoleInputW` 核对空格先按下再松开、Ctrl+K Ctrl+S 命中本地绑定后没有多余的 Ctrl+K。另在 Ctrl+Enter 按下后投递同一扫描码的旧 CR，按下和松开记录的字符码都为 10。 |
| 快捷键与文本输入 | 多键快捷键命中时，不向 PTY 转交前缀；不匹配时只回放一次。在普通编辑器中，大小写字母、中文和换行仍能正常输入并保存。 |
| CMD | 键入无害的 `echo` 命令后只按 Shift+Enter，命令执行。这是原生按键语义，不是跨应用统一的换行快捷键。 |

**查询顺序的范围。** QMR 只能排序实际转交给它的查询。另用不发送任何回复的独立宿主测试：子进程依次发出 `CSI 14t`、`CSI 18t`，本机系统 ConPTY 只转交前者，并自行回复后者的 `CSI 8;行数;列数 t`。因此在系统回退路径上，子进程仍可能先收到字符尺寸。随包 ConPTY 会转交两条查询。

**Codex 0.177.3 的外部编辑器例外。** 在默认全屏模式用 Ctrl+G 启动临时外部编辑器，再从 Codex 退出时，测试机上的 PowerShell 有时会显示按键报文。该路径与直接按 Enter 提交后退出不同。对照 Windows Terminal 的原版控件也能复现。

- 测试中，普通退出时 PowerShell 的 `GetConsoleMode(STD_INPUT_HANDLE)` 在前后均为 503；经 Ctrl+G 交接后从 503 变为 1015，多出 `ENABLE_VIRTUAL_TERMINAL_INPUT`（`0x0200`）。交给外部编辑器时，全屏与非全屏两组分别为 1008 和 496。仅在测试编辑器内清除这一位，返回 PowerShell 后即恢复正常。
- 可对照 [Codex 的外部编辑器交接][codex-handoff]、[控制台模式保存与恢复][codex-restore]和 [crossterm 对鼠标捕获前输入状态的缓存][crossterm-mouse]。这些是子进程内部的控制台状态，不是 QMR 的 9001 开关。错误地回复 9001 已关闭会让这条路径下的 Shift+Enter 提前执行命令，回复不支持则会关闭应用的增强粘贴协商。
- 需要经常用 Ctrl+G 且遇到上述现象时，可用 `codex --no-alt-screen`。此模式下同样能编辑三行草稿，退出后的 PSReadLine 续行测试也通过。QMR 不修改 PowerShell 配置或 Codex 快捷键。

自动化对照不等同于真实硬件和输入法验收。中文 UTF-16 码元与代理对、输入法接管和快捷键回放分别有测试；真实输入法候选窗、不同硬件布局、WSL 以及远程主机上的应用仍需单独验证。

### 可重放的微软控件样例

[`windows-keyboard-cases.json`](windows-keyboard-cases.json) 包含 53 组、483 次调用和 247 条写入回调。每组另起进程，在独立的测试桌面上重放 5 轮，逐次比对无差异。另将 213 个终端输出片段按字节拆成 1,401 次调用，或将 45 组相邻片段合并，写入内容与顺序也保持一致。

另在美式布局下用微软控件和本分支的 Rust 编码器做了 153,625 次逐步对照，覆盖 Win32、传统 VT、31 种非零 Kitty 标志组合、模拟 AltGr 字符和模式查询。修复前有 120 处小键盘文本差异和 72 处 AltGr 差异，修复后这批输入的输出全部一致。对照时按回调缓冲区的实际申请长度读取，扣除末尾的终止符，保留内容中的 NUL；只按 C 字符串读取会丢掉 `Ctrl+2` 等组合的 NUL。这批扩展对照不属于上面 53 组随仓库保存的样例，也不覆盖真实键盘布局生成字符的过程。

取官方 x64 ZIP 内的 `Microsoft.Terminal.Control.dll`，文件哈希与本机同版本安装包一致。与上面的联调不同，采集样例只通过[控件的 HWND 接口][control-keys]调用实际 TerminalCore，不经过 Windows Terminal 的 XAML 应用快捷键、真实输入法或 ConPTY。**控件样例不定义上层消息策略**：例如 HWND 包装层直接过滤字符 U+0009，而 XAML 在按键阶段处理 VK_TAB，[字符回调][xaml-char]仍转交收到的码元。真实 Tab 与 Ctrl+I 应在正式应用上分别复核。

重放方式：

1. 校验文件中的版本和 SHA-256。先给测试线程[指定独立桌面][test-desktop]，不切换用户桌面。再创建隐藏父窗口，通过 `CreateTerminal` 创建测试控件，使用 `TerminalRegisterWriteCallback` 收集回调字符串。每组前执行 `before_each` 中的硬复位，清空记录。
2. 每一步为 `[调用, 本次回调列表]`。`out` 是送给 `TerminalSendOutput` 的终端输出，不是待写入 PTY 的数据。`down/up` 调用 `TerminalSendKeyEvent`，`char` 调用 `TerminalSendCharEvent`。数字按十进制，字符参数是单个 UTF-16 码元。`[]` 表示本步不能产生字节；一次调用也可以有多条回复。
3. HWND 接口只从 `flags` 读取扩展位；其余修饰键来自 [`GetKeyState`][control-modifiers]。只在测试线程[设置并恢复该线程键盘状态][set-keyboard]，每次调用前后校验状态，不向桌面注入按键。非隔离复测时有一次 Ctrl 多出了 Shift 位（24 而非 8），因此不能只比较最后的字符串。回调字符串复制后用 `CoTaskMemFree` 释放，结束时销毁控件。测试数据注明键盘布局，不能把它当作其他布局的字符映射表。
4. [Rust 测试](../src/windows_input/tests.rs)直接读取同一份数据，重放每步输入并比较该步输出，不要求 CI 安装 Windows Terminal。用 Windows 真机覆盖 HWND 样例不包含的锁定键、布局差异、AltGr、中文输入法、GPUI 组合快捷键和系统消息顺序。升级微软基线时先列出差异，再决定是否更新预期。

### 回归测试清单

| 层次 | 通过条件 |
| --- | --- |
| 协议与解析器 | 重放对照样例；把模式序列在每个字节处分割后再合并，检查最终状态、回复内容与顺序。覆盖 `?9001l` 紧接 `?9001h`、软硬复位、Kitty 栈、双会话隔离和收到请求后尚未绘制就按键。 |
| GPUI 与终端视图 | 真实 WM 消息、默认键位动作、用户合成按键分别测。覆盖长按、松开顺序、前缀快捷键命中及回放、切换面板、失焦、选择复制、只读和 vi。Enter 不重复提交，中文确认不额外发 Enter，编辑器输入不变。 |
| ConPTY | 用 `ReadConsoleInputW` 核对 VK、扫描码、码元、修饰键及按下/松开，再用 VT 读取者检查字节。Shift+Enter 前后各测 Esc 后紧接 b、Shift/Ctrl+F3、Alt+[ 后接 A，单独和连续写入都测。随包版本和系统回退版本分开记录。 |
| 应用 | 干净配置的 pwsh → Codex，输入 `a`、Shift+Enter、`b`、Shift+Enter、`c`，读取草稿应为三行，普通 Enter 只提交一次。重复 `--no-alt-screen`、退出回到 PSReadLine、CMD 的无害 `echo`、WSL、SSH 和启用 Kitty 的程序。CMD 对照目标是与 Windows Terminal 一致。 |
| QMR 特有行为 | 用户按键能取消迟到的启动命令，纯握手和修饰键不取消。切换目录前后的路径点击分别指向正确位置；仅松开按键不滚动或清除选区；图片和多行粘贴各提交一次；克隆与关闭会话不串键。Linux 和 macOS 仍使用原映射和原测试。 |

在 Windows 上运行以下命令，可重放原生输入、消息排序和终端视图快捷键测试：

```powershell
# Qmr-Zed
cargo test --locked -p terminal -p terminal_view --lib -- windows_ canceling_ime_preedit

# Qmr-GPUI，使用编辑器 Cargo.toml 锁定的提交
cargo test --locked -p gpui -p gpui_platform_windows --lib -- windows_keyboard translated_text_precedes window::tests::input::ime_
```

底层协议代码见 [WindowsInput](../src/windows_input.rs)、[VT 和 Kitty 编码](../src/windows_input/vt.rs)及[合成按键](../src/windows_input/synthetic.rs)。其中 `conpty_round_trip` 在独立的 ConPTY 内启动同一个测试程序，使用 `ReadConsoleInputW` 逐条核对 7 组样例中的 62 条按键记录。测试不需要额外安装微软控件、PowerShell 7 或 Codex。

同一组测试还覆盖了确认键字符晚于松键、快捷键前缀归属、连续按下 Ctrl+Enter、多码元输入和仅显示最新完整帧。下面两项测试会真正启动子进程：

- `conpty_preserves_mixed_reply_and_key_order` 用不同功能键记录标识颜色、窗口尺寸、剪贴板、直接回复和用户输入，在子进程核对先后顺序，避免宿主自行处理某些查询影响结果。
- `conpty_exit_finishes_synchronized_output` 在子进程退出前开启同步刷新但不发结束序列，验证事件循环结束后保留的终端可以继续更新。

[release]: https://github.com/microsoft/terminal/releases/tag/v1.25.3131.0
[defaults]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/cascadia/TerminalSettingsModel/defaults.json#L722-L725
[conpty-received]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/terminal/parser/InputStateMachineEngine.cpp#L511-L519
[conpty-esc]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/terminal/parser/stateMachine.cpp#L2036-L2075
[conpty-f3]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/terminal/parser/InputStateMachineEngine.cpp#L413-L432
[input-lib]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/terminal/input/lib/terminalinput.vcxproj#L6-L28
[control-exports]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/cascadia/TerminalControl/dll/Microsoft.Terminal.Control.def#L6-L23
[control-init]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/cascadia/TerminalControl/HwndTerminal.cpp#L241-L313
[startup]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/host/VtIo.cpp#L196-L206
[ms-settings]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/cascadia/TerminalSettingsModel/MTSMSettings.h#L105-L108
[handle-key]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/terminal/input/terminalInput.cpp#L216-L418
[codex-modes]: https://github.com/openai/codex/blob/rust-v0.177.3/codex-rs/tui/src/tui/windows_console.rs#L81-L124
[kitty-state]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/terminal/input/terminalInput.cpp#L37-L190
[resets]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/terminal/adapter/adaptDispatch.cpp#L2969-L3095
[reassert]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/host/_stream.cpp#L425-L459
[keypad-feature]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/features.xml#L157-L165
[control-bits]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/cascadia/TerminalCore/ControlKeyStates.hpp#L10-L43
[key-routing]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/cascadia/TerminalControl/TermControl.cpp#L1567-L1835
[key-char]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/cascadia/TerminalCore/Terminal.cpp#L607-L782
[key-recovery]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/cascadia/TerminalCore/Terminal.cpp#L854-L959
[ime]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/cascadia/TerminalControl/TermControl.cpp#L240-L251
[ime-end]: https://learn.microsoft.com/en-us/windows/win32/intl/wm-ime-endcomposition
[input-language]: https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-inputlangchange
[translate]: https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-translatemessage
[to-unicode]: https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-tounicodeex
[selection]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/cascadia/TerminalControl/ControlCore.cpp#L674-L711
[win32-encode]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/terminal/input/terminalInput.cpp#L539-L564
[kitty-encode]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/terminal/input/terminalInput.cpp#L566-L788
[regular-encode]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/terminal/input/terminalInput.cpp#L899-L1188
[ms-tests]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/terminal/adapter/ut_adapter/kittyKeyboardProtocol.cpp
[alac-loop]: https://github.com/zed-industries/alacritty/blob/4c129667ce56611becdc82de6e28218c80e2e88f/alacritty_terminal/src/event_loop.rs#L104-L168
[vte-ansi]: https://github.com/alacritty/vte/blob/3b3da71c34cc1256c7e20981cf03f8eb95e08ffc/src/ansi.rs#L1529-L1768
[alac-modes]: https://github.com/zed-industries/alacritty/blob/4c129667ce56611becdc82de6e28218c80e2e88f/alacritty_terminal/src/term/mod.rs#L1934-L2095
[vte-params]: https://github.com/alacritty/vte/blob/3b3da71c34cc1256c7e20981cf03f8eb95e08ffc/src/lib.rs#L453-L518
[alac-kitty]: https://github.com/zed-industries/alacritty/blob/4c129667ce56611becdc82de6e28218c80e2e88f/alacritty_terminal/src/term/mod.rs#L1275-L1330
[vte-sync]: https://github.com/alacritty/vte/blob/3b3da71c34cc1256c7e20981cf03f8eb95e08ffc/src/ansi.rs#L296-L421
[paste-filter]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/types/utils.cpp#L632-L686
[paste-core]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/cascadia/TerminalControl/ControlCore.cpp#L1468-L1485
[control-keys]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/cascadia/TerminalControl/HwndTerminal.cpp#L846-L940
[xaml-char]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/cascadia/TerminalControl/TermControl.cpp#L1495-L1530
[control-modifiers]: https://github.com/microsoft/terminal/blob/v1.25.3131.0/src/cascadia/TerminalControl/HwndTerminal.cpp#L759-L789
[test-desktop]: https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setthreaddesktop
[set-keyboard]: https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setkeyboardstate
[codex-handoff]: https://github.com/openai/codex/blob/rust-v0.177.3/codex-rs/tui/src/tui.rs#L1146-L1223
[codex-restore]: https://github.com/openai/codex/blob/rust-v0.177.3/codex-rs/tui/src/tui/windows_console.rs#L52-L177
[crossterm-mouse]: https://github.com/openai-oss-forks/crossterm/blob/dba8a0c326f197ff20ad2653cbecd736eb8374d0/src/event/sys/windows.rs#L20-L51
