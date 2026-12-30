<div align="center">

<img src="logo.svg" width="168" alt="sessiontower ロゴ">

<h1>sessiontower</h1>

Claude Code, Codex, Antigravity のローカル AI コーディングセッションを 1 つのターミナル UI で検索し、そのまま再開または別エージェントへ引き継ぐツールです。

[![CI](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml/badge.svg?style=flat-square)](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml)
![MSRV 1.89+](https://img.shields.io/badge/MSRV-1.89%2B-e0af68?style=flat-square)
![Platform](https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-7aa2f7?style=flat-square)
![License MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-9ece6a?style=flat-square)

[English](../README.md) | [한국어](README.ko.md) | **日本語** | [简体中文](README.zh-CN.md) | [Español](README.es.md)

</div>

複数のコーディングエージェントを使っていると、会話履歴がそれぞれ別のフォルダに分散します。`sessiontower` はローカルのセッションを 1 つの高速なターミナル UI にまとめ、`Enter` で元の環境からすぐ再開、`Tab` で文脈を保ったまま別エージェントへ引き継げるようにします。

<p align="center">
  <img src="relay-hero.png" width="900" alt="sessiontower リレーピッカー">
</p>

## 主な特徴

- **2 キーで再開または引き継ぎ。** `Enter` で元のエージェントとフォルダから再開し、`Tab` に続けて `1`..`3` を押すと API キーやトークンをマスクした状態で別エージェントへ引き継ぎます。
- **全エージェントを横断検索。** タイトル、フォルダ名、エージェント名、過去のプロンプトをまとめて検索できます(`dir:<文字>`, `agent:<接頭辞>` に対応)。
- **最新メッセージから Markdown プレビュー。** 表、チェックリスト、コードブロックを整形表示し、マウスホイールやキーボードでスクロールできます。
- **ショートカット 1 つでどこからでも起動。** 17 種類のターミナル、マルチプレクサ、シェル向けスニペットを内蔵しています(`Alt+Shift+N` / macOS は `Cmd+Shift+N`)。
- **ローカル完結の単一バイナリ。** Python, Node, デーモン, ネットワーク通信は不要で、元のセッションファイルを書き換えません。
- **5 言語に対応。** 実行中に `Ctrl+L` で英語、韓国語、日本語、簡体字中国語、スペイン語を切り替えられます。

<p align="center">
  <img src="demo.gif" width="900" alt="sessiontower TUI デモ">
</p>

## 対応エージェント

Claude Code (`claude`), Codex CLI (`codex`), Antigravity CLI (`agy`)。引き継ぎフロー図やバンドル構造、シークレットマスクの詳細は [引き継ぎの仕組み](how-relay-works.md) をご覧ください。

## インストール

macOS / Linux (Homebrew):

```sh
brew install CHOOSLA/tap/sessiontower
```

macOS / Linux (シェルスクリプト):

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.sh | sh
```

Windows (PowerShell または Scoop):

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.ps1 | iex"
# または
scoop bucket add choosla https://github.com/CHOOSLA/scoop-bucket
scoop install sessiontower
```

Cargo (全 OS):

```sh
cargo install --locked sessiontower
```

各プラットフォーム向けバイナリと `.sha256` チェックサムは [リリースページ](https://github.com/CHOOSLA/sessiontower/releases) にあります。インストール後に `sessiontower doctor` を実行すると検出されたエージェントとセッション数を確認できます。

## クイックスタート

```sh
sessiontower                               # TUI を開く
sessiontower search "dir:api login bug"    # CLI から検索
sessiontower resume claude:1f3a            # セッションを直接再開
sessiontower relay claude:1f3a --to codex  # Codex へ引き継ぎ
sessiontower relay claude:1f3a --copy      # マスク済み Markdown をコピー
sessiontower new codex                     # 現在のフォルダで新規開始
```

## TUI 主なショートカット

| キー | 動作 |
|------|------|
| 文字入力 / `Ctrl+U` | セッション検索 (`dir:`, `agent:` 対応) / クリア |
| `↑` / `↓` | 選択移動 |
| `Enter` | 元のエージェントとフォルダで再開 |
| `Tab` | 引き継ぎピッカー (`1`..`3` 起動, `n` メモ, `s` 範囲, `c` コピー, `e` 保存) |
| `Ctrl+O` | 現在のフォルダで新規セッション開始 |
| `Ctrl+D` | 全フォルダ / 現在のフォルダのみ切替 |
| `Ctrl+A` | エージェント絞り込み切替 |
| `Ctrl+R` | Markdown プレビューのスクロール切替 (マウスホイール対応) |
| `Ctrl+L` | 表示言語をリアルタイム切替 (`en`, `ko`, `ja`, `zh`, `es`) |
| `Esc` | ピッカーを閉じる / 終了 |

マウス操作や `[keys]` カスタマイズは [Usage](usage.md#tui-keys-and-mouse) をご覧ください。

## ターミナルとシェルのショートカット

`sessiontower integrate <target>` で現在のフォルダからすぐ起動できるスニペットを出力します。

```sh
sessiontower integrate zsh >> ~/.zshrc
sessiontower integrate pwsh >> $PROFILE
sessiontower integrate ghostty >> ~/.config/ghostty/config
```

| 対象 | 貼り付け先 | デフォルトキー |
|------|------------|----------------|
| `wezterm` | `wezterm.lua` (`config` 作成後) | Alt+Shift+N (Win/Linux) / Cmd+Shift+N (macOS) |
| `ghostty` | `~/.config/ghostty/config` | Alt+Shift+N / Cmd+Shift+N |
| `kitty` | `~/.config/kitty/kitty.conf` | Alt+Shift+N (Linux) / Cmd+Shift+N (macOS) |
| `alacritty` | `~/.config/alacritty/alacritty.toml` | Alt+Shift+N / Cmd+Shift+N |
| `rio` | `~/.config/rio/config.toml` | Alt+Shift+N / Cmd+Shift+N |
| `foot` | `~/.config/foot/foot.ini` | Alt+Shift+N |
| `wt` (`windows-terminal`) | Windows Terminal `settings.json` | Alt+Shift+N |
| `tmux` | `~/.tmux.conf` (tmux 3.2+) | Alt+Shift+N または prefix, R |
| `zellij` | `~/.config/zellij/config.kdl` | Alt+Shift+N |
| `zsh` | `~/.zshrc` | Alt+Shift+N または Ctrl+X, R |
| `bash` | `~/.bashrc` | Alt+Shift+N または Ctrl+X, R |
| `fish` | `~/.config/fish/config.fish` | Alt+Shift+N または Ctrl+X, R |
| `pwsh` (`powershell`) | `$PROFILE` | Alt+Shift+N |
| `nushell` (`nu`) | `~/.config/nushell/config.nu` | Alt+Shift+N または Ctrl+O |
| `elvish` | `~/.config/elvish/rc.elv` | Alt+Shift+N または Ctrl+O |
| `xonsh` | `~/.xonshrc` | Alt+Shift+N または Ctrl+X, R |
| `clink` (`cmd`) | Clink スクリプトフォルダ (`clink info`) | Alt+Shift+N または Ctrl+X, R |

詳細は [Usage](usage.md#terminal-and-shell-hotkeys) をご覧ください。

## ドキュメント

- [Usage](usage.md) - CLI コマンド、TUI キー/マウス操作、17 環境ショートカット一覧、アンインストール
- [How relay works](how-relay-works.md) - 引き継ぎバンドル、シークレットマスク、安全なフォルダ移動、対応エージェント一覧
- [Configuration](configuration.md) - `config.toml`、テーマとコントラスト、スクリーンリーダー、カードアート、任意スキル
- [Development](development.md) - テスト、翻訳チェック、性能予算、デモ動画の再生成

## ライセンス

MIT または Apache-2.0
