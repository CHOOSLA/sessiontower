<div align="center">

<img src="logo.svg" width="168" alt="sessiontower 标志">

<h1>sessiontower</h1>

在一个终端界面中统一搜索、恢复并交接 Claude Code、Codex 与 Antigravity 的本地 AI 编程会话。

[![CI](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml/badge.svg?style=flat-square)](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml)
![MSRV 1.89+](https://img.shields.io/badge/MSRV-1.89%2B-e0af68?style=flat-square)
![Platform](https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-7aa2f7?style=flat-square)
![License MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-9ece6a?style=flat-square)

[English](../README.md) | [한국어](README.ko.md) | [日本語](README.ja.md) | **简体中文** | [Español](README.es.md)

</div>

本地 AI 编程会话通常分散在 Claude Code、Codex 和 Antigravity 各自的目录里。`sessiontower` 将所有本地会话汇总到一个快速终端界面中：按 `Enter` 在原目录与原代理中继续对话，或按 `Tab` 将整理好的上下文直接交接给另一个代理，无需手动复制粘贴。

<p align="center">
  <img src="relay-hero.png" width="900" alt="sessiontower 交接选择器">
</p>

## 核心亮点

- **两次按键恢复或交接。** 按 `Enter` 直接恢复原会话，或按 `Tab` 再按 `1`..`3` 在自动脱敏 API 密钥与令牌后交接给其他代理。
- **跨代理即时搜索。** 统一搜索标题、目录、代理名与历史提示词（支持 `dir:<目录>` 与 `agent:<前缀>` 过滤）。
- **倒序 Markdown 预览。** 优先展示最新对话，支持表格、任务列表、代码块以及鼠标滚轮或键盘滚动。
- **一键快捷键唤起。** 内置 17 种终端、复用器与 Shell 集成片段（Windows/Linux 为 `Alt+Shift+N`，macOS 为 `Cmd+Shift+N`）。
- **纯本地单文件二进制。** 支持 Windows、macOS 与 Linux，无需 Python、Node、后台守护进程或网络请求，且绝不修改原始会话文件。
- **内置 5 种语言。** 运行中按 `Ctrl+L` 即可在英文、韩文、日文、简体中文与西班牙文之间即时切换。

<p align="center">
  <img src="demo.gif" width="900" alt="sessiontower TUI 演示">
</p>

## 支持的代理

Claude Code (`claude`)、Codex CLI (`codex`) 与 Antigravity CLI (`agy`)。交接流程图、交接包结构与脱敏细节见 [交接原理](how-relay-works.md)。

## 安装

macOS / Linux (Homebrew):

```sh
brew install CHOOSLA/tap/sessiontower
```

macOS / Linux (安装脚本):

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.sh | sh
```

Windows (PowerShell 或 Scoop):

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.ps1 | iex"
# 或
scoop bucket add choosla https://github.com/CHOOSLA/scoop-bucket
scoop install sessiontower
```

Cargo (全平台):

```sh
cargo install --locked sessiontower
```

各平台预编译包与 `.sha256` 校验文件位于 [发布页面](https://github.com/CHOOSLA/sessiontower/releases)。安装后可运行 `sessiontower doctor` 检查识别到的代理与会话数量。

## 快速开始

```sh
sessiontower                               # 打开 TUI
sessiontower search "dir:api login bug"    # 命令行搜索
sessiontower resume claude:1f3a            # 直接恢复会话
sessiontower relay claude:1f3a --to codex  # 交接会话给 Codex
sessiontower relay claude:1f3a --copy      # 复制脱敏后的 Markdown 到剪贴板
sessiontower new codex                     # 在当前目录开启新会话
```

## TUI 常用快捷键

| 按键 | 功能 |
|------|------|
| 直接输入 / `Ctrl+U` | 搜索会话（支持 `dir:`、`agent:`） / 清空搜索 |
| `↑` / `↓` | 移动选择 |
| `Enter` | 在原代理与原目录继续会话 |
| `Tab` | 打开交接选择器（`1`..`3` 立即启动，`n` 备注，`s` 范围，`c` 复制，`e` 导出） |
| `Ctrl+O` | 在当前目录开启新会话 |
| `Ctrl+D` | 切换全部目录 / 仅当前目录 |
| `Ctrl+A` | 切换代理筛选标签 |
| `Ctrl+R` | 聚焦并滚动 Markdown 预览（支持鼠标滚轮） |
| `Ctrl+L` | 实时切换界面语言（`en`, `ko`, `ja`, `zh`, `es`） |
| `Esc` | 关闭弹窗或退出 |

鼠标操作与 `[keys]` 自定义详见 [Usage](usage.md#tui-keys-and-mouse)。

## 终端与 Shell 快捷键

运行 `sessiontower integrate <target>` 输出配置片段，一键在当前目录唤起 `sessiontower`：

```sh
sessiontower integrate zsh >> ~/.zshrc
sessiontower integrate pwsh >> $PROFILE
sessiontower integrate ghostty >> ~/.config/ghostty/config
```

| 目标 | 粘贴位置 | 默认快捷键 |
|------|----------|------------|
| `wezterm` | `wezterm.lua` (`config` 之后) | Alt+Shift+N (Win/Linux) / Cmd+Shift+N (macOS) |
| `ghostty` | `~/.config/ghostty/config` | Alt+Shift+N / Cmd+Shift+N |
| `kitty` | `~/.config/kitty/kitty.conf` | Alt+Shift+N (Linux) / Cmd+Shift+N (macOS) |
| `alacritty` | `~/.config/alacritty/alacritty.toml` | Alt+Shift+N / Cmd+Shift+N |
| `rio` | `~/.config/rio/config.toml` | Alt+Shift+N / Cmd+Shift+N |
| `foot` | `~/.config/foot/foot.ini` | Alt+Shift+N |
| `wt` (`windows-terminal`) | Windows Terminal `settings.json` | Alt+Shift+N |
| `tmux` | `~/.tmux.conf` (tmux 3.2+) | Alt+Shift+N 或 prefix, R |
| `zellij` | `~/.config/zellij/config.kdl` | Alt+Shift+N |
| `zsh` | `~/.zshrc` | Alt+Shift+N 或 Ctrl+X, R |
| `bash` | `~/.bashrc` | Alt+Shift+N 或 Ctrl+X, R |
| `fish` | `~/.config/fish/config.fish` | Alt+Shift+N 或 Ctrl+X, R |
| `pwsh` (`powershell`) | `$PROFILE` | Alt+Shift+N |
| `nushell` (`nu`) | `~/.config/nushell/config.nu` | Alt+Shift+N 或 Ctrl+O |
| `elvish` | `~/.config/elvish/rc.elv` | Alt+Shift+N 或 Ctrl+O |
| `xonsh` | `~/.xonshrc` | Alt+Shift+N 或 Ctrl+X, R |
| `clink` (`cmd`) | Clink 脚本目录 (`clink info`) | Alt+Shift+N 或 Ctrl+X, R |

更多说明见 [Usage](usage.md#terminal-and-shell-hotkeys)。

## 文档

- [Usage](usage.md) - 完整 CLI 命令、TUI 键鼠快捷键、17 种终端/Shell 集成与卸载方式
- [How relay works](how-relay-works.md) - 交接包结构、密钥脱敏、目录迁移保护与代理路径
- [Configuration](configuration.md) - `config.toml`、主题与对比度、读屏支持、自定义卡片与可选技能
- [Development](development.md) - 测试、多语言检查、性能预算与演示动图生成

## 许可证

MIT 或 Apache-2.0
