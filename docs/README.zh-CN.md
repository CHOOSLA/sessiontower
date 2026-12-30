<div align="center">

<img src="logo.svg" width="168" alt="sessiontower 标志">

<h1>sessiontower</h1>

**在一个终端界面里查找所有本地 AI 编程会话，随时恢复，或连同上下文直接交接给另一个代理。**

[![CI](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml/badge.svg?style=flat-square)](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml)
![MSRV 1.89+](https://img.shields.io/badge/MSRV-1.89%2B-e0af68?style=flat-square)
![Platform](https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-7aa2f7?style=flat-square)
![License MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-9ece6a?style=flat-square)

[English](../README.md) | [한국어](README.ko.md) | [日本語](README.ja.md) | **简体中文** | [Español](README.es.md)

[核心功能](#核心功能) | [安装](#安装) | [快速开始](#快速开始) | [交接原理](#交接原理) | [按键](#tui-按键与鼠标) | [终端快捷键](#终端与-shell-快捷键) | [配置](#配置与无障碍)

</div>

<p align="center">
  <img src="relay-hero.png" width="900" alt="sessiontower 交接选择器: 在任意本地会话上按 Tab，在脱敏常见密钥后通过两次按键直接交接给 Codex、Antigravity 或 Claude Code">
</p>

<p align="center">
  <em>按 <code>Tab</code> 再按 <code>1</code>..<code>3</code>，即可在脱敏常见密钥后将任意本地会话直接交接给 Codex、Antigravity 或 Claude Code。</em>
</p>

Claude Code、Codex 与 Antigravity 的对话记录各自散落在不同的本地目录中。遇到配额限制、想换一个模型复审同一问题，或者忘了某段对话在哪个项目目录时，重新查找并手动复制上下文非常繁琐。

**sessiontower** 将所有本地会话汇总到一个高速终端界面。按 `Enter` 在原代理和原目录中恢复会话，或按 `Tab` 附带清理后的对话记录直接交接给另一个代理。它作为单一原生二进制文件运行在 Windows、macOS 和 Linux 上，无需 Python、Node、tmux、fzf 或后台守护进程。100% 本地运行，无网络请求与遥测，且绝不修改或删除已有会话文件。

<p align="center">
  <img src="demo.gif" width="900" alt="带实时按键提示的交互演示: 上下键浏览会话，Ctrl+R 与 PgUp/PgDn 滚动 Markdown 表格与代码块，输入 auth 过滤并用 Ctrl+U 清空，Tab 与左右键操作交接选择器，Ctrl+L 实时切换 5 种语言">
</p>

<p align="center">
  <em>屏幕按键实时展示每次操作: <code>↓</code>/<code>↑</code> 浏览 | <code>Ctrl+R</code> + <code>PgUp</code>/<code>PgDn</code> 滚动 Markdown | <code>auth</code> + <code>Ctrl+U</code> 搜索 | <code>Tab</code> + <code>→</code>/<code>←</code> 交接 | <code>Ctrl+L</code> 5 种语言。</em>
</p>

## 核心功能

- **跨代理一键交接会话 (`Tab`).** 只需两次按键(`Tab` 加卡片编号 `1`..`3`)，即可将已关闭或进行中的 Claude Code、Codex、Antigravity 对话交接给其他代理(或同代理的新会话)。原会话保持不变，无需提前安装 MCP、Hooks 或插件。
- **即时搜索标题、目录与历史提问。** 在列表中直接输入即可模糊匹配标题、目录名与代理名，或跨消息匹配你写过的关键词；同时支持 `dir:<文本>` 与 `agent:<前缀>` 过滤。
- **最新优先的 Markdown 预览。** 打开即定位到最新一轮对话，支持标题、复选框、对齐表格和代码围栏。将鼠标悬停在预览区即可用滚轮滚动，也可按 `Ctrl+R` 用键盘浏览。
- **目录移动后也能安全恢复 (`Enter`).** 当 Claude Code 项目目录被移动或重命名时，仅在目标位置为空时放置字节完全一致的副本(或扩展旧的前缀副本)，并拒绝覆盖已分叉的历史。
- **终端与 Shell 快捷键一键呼出。** `sessiontower integrate <target>` 会为 WezTerm、Ghostty、kitty、Alacritty、Rio、foot、Windows Terminal、tmux、Zellij、zsh、bash、fish、PowerShell、Nushell、Elvish、xonsh 与 Clink 输出可直接粘贴的配置片段。
- **内置 5 种语言并支持实时切换 (`Ctrl+L`).** 完整覆盖英语、韩语、日语、简体中文和西班牙语(TUI、CLI 帮助与交接开场消息)，无需改动 `config.toml` 即可即时切换。

## 安装

| 系统 / 渠道 | 命令 |
|-------------|------|
| macOS, Linux | `curl --proto '=https' --tlsv1.2 -LsSf https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.sh \| sh` |
| Windows (PowerShell) | `powershell -ExecutionPolicy Bypass -c "irm https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.ps1 \| iex"` |
| Homebrew | `brew install CHOOSLA/tap/sessiontower` |
| Scoop | `scoop bucket add choosla https://github.com/CHOOSLA/scoop-bucket` 然后 `scoop install sessiontower` |
| winget | `winget install CHOOSLA.sessiontower` |
| Cargo | `cargo install --locked sessiontower` (或 `--git https://github.com/CHOOSLA/sessiontower`) |

Windows x86_64、macOS (Apple Silicon 与 Intel) 及 Linux x86_64 / aarch64 (静态 musl) 的发布包与 `.sha256` 校验文件可在 [Releases 页面](https://github.com/CHOOSLA/sessiontower/releases) 获取。

安装后可执行自检:

```sh
sessiontower doctor
```

它会输出已检测到的代理、根目录、可读会话数、跳过记录数、缓存与状态路径、配置/对比度/技能警告以及上次 TUI 启动与渲染耗时。

## 快速开始

```sh
sessiontower                               # 打开全屏 TUI
sessiontower list --json                   # 按最新时间列出会话 (JSON schema v1)
sessiontower search "dir:api login bug"    # 与 TUI 过滤框相同的搜索规则
sessiontower show claude:1f3a --brief      # 最近几轮对话的预览摘要
sessiontower show claude:1f3a --transcript # 回退模式使用的分页对话记录
sessiontower show claude:1f3a --transcript --last 5 # 仅显示最近 5 轮 (支持 --from-turn N)
sessiontower show claude:1f3a --json       # 完整清理后的 JSON 对话记录
sessiontower resume claude:1f3a            # 在原代理与原目录恢复
sessiontower relay claude:1f3a --to codex  # 生成两层交接包并交接给 Codex
sessiontower relay claude:1f3a --copy      # 复制脱敏 Markdown 交接文档 (剪贴板 / OSC 52)
sessiontower relay claude:1f3a --output    # 保存脱敏 Markdown 交接文档 (不覆盖已有文件)
sessiontower relay claude:1f3a --to codex --note "保持 API 稳定" --last 5 --cwd here
sessiontower relay claude:1f3a --to codex --no-bundle --print  # 传统命令模式预演
sessiontower relay --clean                 # 立即删除所有已跟踪的交接包并清理记录
sessiontower new codex                     # 在当前目录启动新会话
```

全局选项适用于所有命令: `--lang <tag>` (如 `en`、`ko`、`ja`、`zh`、`es`，覆盖 `ui.language`)、`--after-exit <shell|close>` (覆盖 `launch.after_exit`)、`--screen-reader` (用编号纯文本界面替代全屏 TUI)。

引用 (`<ref>`) 支持 `<agent>:<id-或唯一前缀>` (如 `codex:019b2c4e`) 或在所有代理间唯一的 ID 前缀。给 `resume`、`relay` 或 `new` 添加 `--print` 可在不启动代理的情况下查看最终命令。

## 交接原理

```text
  1. 选择任意会话                2. 按 Tab (可选: n/s/d/c/e)        3. 目标代理读取一次 BRIEF.md
 +--------------------+       +----------------------------------+       +---------------------------+
 | Claude / Codex /   |  -->  | 1..3 立即交接 (保留双键直达) 或   |  -->  | .sessiontower/handoff/    |
 | Antigravity (本地) |       | c 复制 / e 导出文件              |       | <id>/BRIEF.md +           |
 +--------------------+       +----------------------------------+       | TRANSCRIPT.md (已脱敏)    |
                                                                         +---------------------------+
```

发起交接时，sessiontower 会在目标工作区生成对沙盒友好的两层交接包 (`.sessiontower/handoff/<bundle-id>/`)，包含 `BRIEF.md` (不超过 24,000 字符，读取一次即可)、`TRANSCRIPT.md` (按需查阅的完整脱敏记录) 与 `bundle.json` (完整性哈希)。它会仅通过 `.git/info/exclude` 隐藏 `.sessiontower/` 而不修改 `.gitignore`，使用仅限所有者的权限 (Unix `0700`/`0600`，Windows 在已验证的私有根目录保留 ACL 继承以兼容沙盒 SID，非私有根目录回退 `D:P`)，并在 24 小时后自动清理 (也可执行 `sessiontower relay --clean`)；当工作区只读或不可写时，会自动回退到用户临时目录或传统 `show <ref> --transcript` 命令模式 (`--no-bundle`)。

- **选择器可选控制 (保留双键默认)。** 按 `Tab` 后按 `1`..`3` 即可直接交接；启动前也可用 `n` (指导说明)、`s` (轮次切片: `Smart`、`Last 5`、`Last 15`、`Last 30`、`From top`、`Full`)、`d` (会话目录/当前目录切换)、`c` (系统剪贴板或 SSH TTY OSC 52 复制)、`e` (非覆盖 Markdown 导出)。
- **不做脆弱的格式转换。** 不会向其他代理的目录写入未公开格式文件，而是由接收代理直接读取脱敏后的摘要与记录文件。
- **超长对话分页回退。** 在 `--no-bundle` 或暂存失败时，每页不超过 20,000 字符，末尾保留 `--last`/`--from-turn` 参数和下一页命令。
- **截断前先进行密钥脱敏。** 常见凭据格式 (API Key、Access Token、私钥、`password=` 赋值) 会在标题、工具轨迹、说明、摘要、记录、剪贴板复制和文件导出截断前替换为 `[secret masked]`。脱敏无法覆盖未知格式，交接敏感对话前建议先用 `sessiontower relay <ref> --to <agent> --print` 与 `sessiontower show <ref> --transcript` 检查，并可通过 `relay.extra_secret_patterns` 添加自定义正则。TUI 自身屏幕不做脱敏。

## 支持的代理

| 代理 | ID | 默认目录 | 覆盖优先级 | 恢复 (`Enter`) | 交接 (`Tab`) | 可选技能路径 |
|------|----|----------|------------|----------------|--------------|--------------|
| Claude Code | `claude` | `~/.claude` | `agents.claude.root`, `CLAUDE_CONFIG_DIR`, 默认 | 支持 (含安全迁移复制) | 来源与目标 | `<agent root>/skills/sessiontower/` |
| Codex CLI | `codex` | `~/.codex` | `agents.codex.root`, `CODEX_HOME`, 默认 | 支持 | 来源与目标 | `<agent root>/skills/sessiontower/` |
| Antigravity CLI | `agy` | `~/.gemini/antigravity-cli` | `agents.agy.root`, 默认 | 支持 | 来源与目标 | `~/.gemini/config/skills/sessiontower/` |

可在 `config.toml` 的 `[agents.<id>]` 下设置 `enabled = false` 禁用某个代理，或覆盖其 `resume`、`start`、`new`、`color`、`glyph`、`art` 与 `skills`。

## TUI 按键与鼠标

| 输入 | 作用 |
|------|------|
| `↑` / `↓`, `PgUp` / `PgDn`, `Home` / `End` | 移动会话选择 (预览焦点下滚动对话) |
| 输入 / `Backspace` / `Ctrl+W` | 编辑过滤词 (支持 `dir:<文本>`、`agent:<前缀>`) |
| `Ctrl+U` | 清空搜索过滤 |
| `Enter` | 在原代理和原目录中恢复所选会话 |
| `Tab` | 打开交接选择器，将当前会话交给其他代理 |
| `Ctrl+O` | 在当前目录新建会话 |
| `Ctrl+R`, `Alt+→` | 进入/退出预览滚动焦点 (`Alt+↑↓` 在列表焦点下直接滚动) |
| `Ctrl+A` | 循环切换代理过滤标签 |
| `Ctrl+D` | 切换所有目录 / 当前目录 |
| `Ctrl+L` | 实时循环切换界面语言 (`en`, `ko`, `ja`, `zh`, `es`) |
| `Ctrl+T`, `Ctrl+/` | 显示/隐藏预览窗格 |
| `Esc` | 退出预览焦点、关闭选择器或退出 (启动后 400 ms 内忽略以防误关) |
| 预览区滚轮 | 无需点击或切换焦点，直接上下滚动 3 行 |
| 列表 / 选择器滚轮 | 移动会话选择 / 循环高亮卡片 |
| 左键点击 | 选择会话、切换代理标签/目录/语言徽章、聚焦预览或选择卡片 |

6 个核心操作(`resume`、`relay`、`new_session`、`folder_toggle`、`preview_toggle`、`clear_filter`)可在 `config.toml` 的 `[keys]` 下重绑定，并优先于次要快捷键。完整规则见 [keys.md](../specs/001-session-relay/contracts/keys.md)。

## 终端与 Shell 快捷键

`sessiontower integrate <target>` 会输出在当前目录一键打开列表的配置片段:

| 目标 | 写入位置 | 默认快捷键 |
|------|----------|------------|
| `wezterm` | `wezterm.lua` (创建 `config` 之后，`phys:N` 兼容输入法) | Alt+Shift+N (Windows/Linux) / Cmd+Shift+N (macOS) |
| `ghostty` | `~/.config/ghostty/config` (向当前 Shell 插件发送 `\x1bN`，注释含 Linux `+new-window -e` 与 macOS 1.3+ AppleScript 示例) | Alt+Shift+N / Cmd+Shift+N |
| `kitty` | `~/.config/kitty/kitty.conf` | Alt+Shift+N (Linux) / Cmd+Shift+N (macOS) |
| `alacritty` | `~/.config/alacritty/alacritty.toml` | Alt+Shift+N / Cmd+Shift+N |
| `rio` | `~/.config/rio/config.toml` (向当前 Shell 插件发送 `\x1bN`) | Alt+Shift+N / Cmd+Shift+N |
| `foot` | `~/.config/foot/foot.ini` (向当前 Shell 插件发送 `\x1bN`) | Alt+Shift+N |
| `wt` (`windows-terminal`) | Windows Terminal `settings.json` (`actions` 与 `keybindings`) | Alt+Shift+N |
| `tmux` | `~/.tmux.conf` (tmux 3.2+) | Alt+Shift+N 或 prefix 后 R |
| `zellij` | `~/.config/zellij/config.kdl` | Alt+Shift+N |
| `zsh` | `~/.zshrc` (`emacs` 与 `viins`) | Alt+Shift+N 或 Ctrl+X 后 R |
| `bash` | `~/.bashrc` (`emacs` 与 `vi-insert`) | Alt+Shift+N 或 Ctrl+X 后 R |
| `fish` | `~/.config/fish/config.fish` (Fish 3.x/4.x，`default` 与 `insert`) | Alt+Shift+N 或 Ctrl+X 后 R |
| `pwsh` (`powershell`) | `$PROFILE` (PSReadLine，保留 `Ctrl+X` 剪切) | Alt+Shift+N |
| `nushell` (`nu`) | `~/.config/nushell/config.nu` | Alt+Shift+N 或 Ctrl+O |
| `elvish` | `~/.config/elvish/rc.elv` | Alt+Shift+N 或 Ctrl+O |
| `xonsh` | `~/.xonshrc` | Alt+Shift+N 或 Ctrl+X 后 R |
| `clink` (`cmd`) | Clink 脚本目录 (`clink info` 查看) | Alt+Shift+N 或 Ctrl+X 后 R |

例如: `sessiontower integrate zsh >> ~/.zshrc`。

桌面终端(WezTerm、Ghostty IPC 示例、kitty、Alacritty、Windows Terminal)通常无法读取 Shell 设置的 PATH，因此片段会嵌入生成时的绝对路径。Ghostty、Rio 与 foot 会发送 `Alt+Shift+N` (`\x1bN`)，使当前 Shell 插件直接继承所在目录；Ghostty 片段注释同时提供了 macOS 1.3+ AppleScript 与 Linux `ghostty +new-window -e` 命令，便于在代理运行时直接新开标签页或窗口。弹窗(tmux、Zellij)与 Shell 插件会传入 `--after-exit close`，代理退出后自动关闭；标签页默认保留 Shell(除非设置 `launch.after_exit = "close"`)。Windows Terminal 按键动作无法获取当前 Shell 目录，会在配置文件的起始目录打开新标签。

## 可选配套技能

`sessiontower skill install` 会将可选的 `sessiontower` 技能安装到已检测代理的技能目录中，方便直接要求代理查找并读取历史会话(如 "找到关于登录的 Codex 会话")。交接功能本身不依赖该技能。

仅当目标目录不存在，或包含标记文件且所有已安装文件未被修改时才会写入或更新(若有文件被修改则返回退出码 6 且不覆盖)。可使用 `--dry-run` 预览，并通过 `--agent <id>` (可重复) 指定目标代理。

## 配置与无障碍

无需配置文件即可开箱即用。如需自定义，请在以下位置创建 `config.toml`:

- Linux / macOS: `$XDG_CONFIG_HOME/sessiontower/config.toml` (默认 `~/.config/sessiontower/config.toml`；macOS 也支持 `~/Library/Application Support/sessiontower/config.toml`)
- Windows: `%APPDATA%\sessiontower\config.toml`

可用 `SESSIONTOWER_CONFIG` 指定其他路径。基础配置键详见 [config.md](../specs/001-session-relay/contracts/config.md)，富交接规范 (`[relay]`、统一 CLI、选择器按键与交接包格式) 详见 [specs/002-relay-handoff/contracts/](../specs/002-relay-handoff/contracts/)。

- **`[relay]` 选项:** `stage_bundle` (`true`)、`brief_turns` (`8`)、`clipboard_max_chars` (`32000`)、`bundle_ttl_hours` (`24`)、`max_bundles` (`50`)、`extra_secret_patterns` (`[]`)。

- **语言:** `ui.language = "auto"` 自动跟随系统语言，未提供翻译时回退英文。内置 `en`、`ko`、`ja`、`zh`、`es`。
- **主题与对比度:** `ui.theme = "auto"` 在启动时自动探测终端明暗背景 (OSC 11)；所有颜色均校验 WCAG 4.5:1 对比度，`NO_COLOR` 会关闭色彩。
- **屏幕阅读器与动效:** 传入 `--screen-reader` (或设置 `ui.screen_reader = true`，自动启用 `reduce_motion`) 可切换为无备用屏幕的编号逐行输出；`ui.reduce_motion = true` 将卡片图形固定为静态样式。
- **卡片图形:** 旋转 3D 词标(`CLAUDE`、`CODEX`、`AGY`)由内置像素字体实时生成，可通过 `agents.<id>.glyph` 或 `agents.<id>.art` (用 `---` 分隔帧的 `.frames` 文件或 `.svg` 轮廓) 本地覆盖。

## 卸载

使用原包管理器移除二进制文件(如 `brew uninstall sessiontower`、`scoop uninstall sessiontower`、`winget uninstall CHOOSLA.sessiontower` 或 `cargo uninstall sessiontower`)，再按需删除 `sessiontower doctor` 显示的配置/缓存/状态目录以及 `sessiontower skill install` 创建的 `sessiontower/` 目录。

## 验证与演示

```sh
cargo test --workspace --locked          # 单元测试、快照 (insta) 与 PTY E2E 测试
cargo xtask ftl-check                    # 校验 5 个 Fluent 语言包完整性
cargo xtask budget                       # 发布版性能与 60fps 帧耗时检查
cargo xtask budget --live                # 实时观看 1,000 会话 / 25 MiB 基准测试
```

如需用 [VHS](https://github.com/charmbracelet/vhs) 从隔离的合成数据重新生成 [relay-hero.png](relay-hero.png) 与 [demo.gif](demo.gif):

```sh
cargo build --release --locked -p sessiontower
cargo run -p xtask --locked -- demo
vhs docs/demo/hero.tape
vhs docs/demo/demo.tape
python docs/demo/overlay_keys.py
```

## 许可证

MIT 或 Apache-2.0，由你选择。文中出现的第三方产品名称仅用于标识兼容的本地 CLI。
