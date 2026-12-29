<div align="center">

<img src="logo.svg" width="168" alt="sessiontower ロゴ">

<h1>sessiontower</h1>

**ローカルの AI コーディングセッションを1か所で検索し、そのまま再開するか、会話ごと別エージェントへ引き継ぎます。**

[![CI](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml/badge.svg?style=flat-square)](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml)
![MSRV 1.89+](https://img.shields.io/badge/MSRV-1.89%2B-e0af68?style=flat-square)
![Platform](https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-7aa2f7?style=flat-square)
![License MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-9ece6a?style=flat-square)

[English](../README.md) | [한국어](README.ko.md) | **日本語** | [简体中文](README.zh-CN.md) | [Español](README.es.md)

[できること](#できること) | [インストール](#インストール) | [クイックスタート](#クイックスタート) | [引き継ぎの仕組み](#引き継ぎの仕組み) | [キー操作](#tui-キーとマウス) | [端末ホットキー](#ターミナルとシェルのホットキー) | [設定](#設定とアクセシビリティ)

</div>

<p align="center">
  <img src="relay-hero.png" width="900" alt="sessiontower 引き継ぎピッカー: ローカルセッション上で Tab を押し、既知の秘密情報をマスクしたまま Codex、Antigravity、Claude Code へ2キーで会話を引き継ぐ画面">
</p>

<p align="center">
  <em><code>Tab</code> に続けて <code>1</code>..<code>3</code> を押すだけで、既知の秘密情報をマスクしたまま Codex、Antigravity、Claude Code へ引き継げます。</em>
</p>

AI コーディングの会話ログは Claude Code、Codex、Antigravity ごとに別々のローカルフォルダへ分散します。利用制限に当たったとき、別のモデルにもレビューを頼みたいとき、どのフォルダで作業していたか忘れたときに、会話を見つけて文脈をコピーし直すのは手間がかかります。

**sessiontower** はすべてのローカルセッションを1つの高速なターミナル UI にまとめます。`Enter` で元のエージェントとフォルダのまま再開でき、`Tab` で整形済みの会話ログを添えて別エージェントへ引き継げます。Python、Node、tmux、fzf、常駐デーモンは不要で、Windows、macOS、Linux 向けの単一ネイティブバイナリとして動作します。ネットワーク通信やテレメトリは一切ない 100% ローカル設計で、既存のセッションファイルを編集したり削除したりすることはありません。

<p align="center">
  <img src="demo.gif" width="900" alt="キー表示付きインタラクティブデモ: 上下キーでセッション移動、Ctrl+R と PgUp/PgDn で Markdown の表とコードブロックをスクロール、auth 検索と Ctrl+U 消去、Tab と左右移動で引き継ぎピッカー操作、Ctrl+L で5言語をライブ切替">
</p>

<p align="center">
  <em>押したキーを画面上に表示します: <code>↓</code>/<code>↑</code> 移動 | <code>Ctrl+R</code> + <code>PgUp</code>/<code>PgDn</code> Markdown スクロール | <code>auth</code> + <code>Ctrl+U</code> 検索 | <code>Tab</code> + <code>→</code>/<code>←</code> 引き継ぎ | <code>Ctrl+L</code> 5言語。</em>
</p>

## できること

- **別エージェントへのセッション引き継ぎ (`Tab`).** 終了済みまたは実行中の Claude Code、Codex、Antigravity の会話を2キー(`Tab` の後にカード番号 `1`..`3`)で別エージェント、または同じエージェントの新規セッションへ引き継ぎます。元のセッションはそのまま残り、MCP サーバーやフック、プラグインの事前導入は不要です。
- **タイトル、フォルダ、自分の発言を高速検索。** 一覧でそのまま入力するだけでタイトル、フォルダ名、エージェント名をあいまい検索でき、過去のユーザー発言からも横断検索できます。`dir:<文字列>` や `agent:<接頭辞>` で絞り込めます。
- **最新メッセージ優先の Markdown プレビュー。** 最新のターンを起点に見出し、チェックリスト、罫線揃えのテーブル、コードブロックを描画します。プレビュー上でマウスホイールを回すか、`Ctrl+R` でキーボードスクロールできます。
- **フォルダ移動後も安全に再開 (`Enter`).** Claude Code のプロジェクトフォルダが移動またはリネームされていた場合、配置先が空のときだけバイト一致コピーを作成し(古い前方一致コピーは拡張)、分岐した履歴の上書きは拒否します。
- **ターミナルやシェルのショートカット1発で起動。** `sessiontower integrate <target>` で WezTerm、tmux、Zellij、kitty、Windows Terminal、zsh、bash、fish、PowerShell 用の設定スニペットを出力します。
- **5言語をライブ切り替え (`Ctrl+L`).** 英語、韓国語、日本語、簡体字中国語、スペイン語を TUI、CLI ヘルプ、引き継ぎメッセージまで同梱しています。`config.toml` を書き換えずに実行中いつでも切り替えられます。

## インストール

| OS / 経路 | コマンド |
|-----------|----------|
| macOS, Linux | `curl --proto '=https' --tlsv1.2 -LsSf https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.sh \| sh` |
| Windows (PowerShell) | `powershell -ExecutionPolicy Bypass -c "irm https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.ps1 \| iex"` |
| Homebrew | `brew install CHOOSLA/tap/sessiontower` |
| Scoop | `scoop bucket add choosla https://github.com/CHOOSLA/scoop-bucket` の後に `scoop install sessiontower` |
| winget | `winget install CHOOSLA.sessiontower` |
| Cargo | `cargo install --locked sessiontower` (または `--git https://github.com/CHOOSLA/sessiontower`) |

Windows x86_64、macOS (Apple Silicon / Intel)、Linux x86_64 / aarch64 (static musl) のアーカイブと `.sha256` チェックサムは [リリースページ](https://github.com/CHOOSLA/sessiontower/releases) から取得できます。

インストール後に環境を確認できます。

```sh
sessiontower doctor
```

検出されたエージェント、ルートフォルダ、読み取り件数、スキップされたレコード、キャッシュと状態の保存先、設定/コントラスト/スキルの警告、前回 TUI 起動時の描画時間を表示します。

## クイックスタート

```sh
sessiontower                               # 全画面 TUI を開く
sessiontower list --json                   # 新しい順のセッション一覧 (JSON スキーマ v1)
sessiontower search "dir:api login bug"    # TUI フィルタと同じ検索
sessiontower show claude:1f3a --brief      # 直近ターンの要約プレビュー
sessiontower show claude:1f3a --transcript # 引き継ぎで使うページ分割済みログ
sessiontower show claude:1f3a --json       # 整形済み全ログを JSON で出力
sessiontower resume claude:1f3a            # 元のエージェントとフォルダで再開
sessiontower relay claude:1f3a --to codex  # Codex へ引き継ぎ (--print はコマンドのみ表示)
sessiontower new codex                     # カレントフォルダで新規セッション開始
```

グローバルオプションは全コマンドで利用できます: `--lang <tag>` (`en`, `ko`, `ja`, `zh`, `es` など、`ui.language` より優先)、`--after-exit <shell|close>` (`launch.after_exit` より優先)、`--screen-reader` (全画面 TUI の代わりに番号付きテキスト画面を使用)。

参照(`<ref>`)には `<agent>:<id または一意な接頭辞>` (例: `codex:019b2c4e`) または全エージェント間で一意な ID 接頭辞を指定できます。`resume`、`relay`、`new` に `--print` を付けると起動せずにコマンドだけ確認できます。

## 引き継ぎの仕組み

```text
  1. セッションを選ぶ             2. Tab で引き継ぎ先を選択           3. 引き継ぎ先がログを読み込む
 +---------------------+       +----------------------------+       +---------------------------+
 | Claude / Codex /    |  -->  | Codex, Antigravity または  |  -->  | 実行: sessiontower show   |
 | Antigravity (local) |       | Claude Code を選択 (1..3)  |       | <ref> --transcript        |
 +---------------------+       +----------------------------+       | page 1/n .. n/n (マスク)  |
                                                                   +---------------------------+
```

引き継ぎを実行すると、元エージェント名、タイトル、フォルダを含む短い開始メッセージ(最大 1,200 文字。収まらない場合はフォルダやタイトルを短縮/省略し、PATH 上にない場合は絶対パスを使用)を添えて対象エージェントを起動し、`sessiontower show <ref> --transcript` の実行を依頼します。元のセッションは変更されないため、両方のスレッドで作業を続けられます。

- **壊れやすい形式変換を行いません。** 非公開のセッション形式で他エージェントの領域に書き込まず、バージョン管理されたテキスト形式(JSON スキーマ v1 対応)を受け手自身が読み込みます。
- **長い会話もページ分割で対応。** 出力は1ページ最大 20,000 文字に分割され、各ページ末尾に次ページのコマンドが記載されるため、エージェント側のコマンド出力上限内に収まります。
- **ベストエフォートの秘密情報マスク。** 既知の形式(API キー、アクセストークン、秘密鍵、`password=` 代入)は `list`、`search`、`show` の各出力(通常表示、`--json`、`--brief`、`--transcript`)と引き継ぎ開始メッセージで `[secret masked]` に置換されます。未対応形式はそのまま渡るため、機密を含む会話は事前に `sessiontower relay <ref> --to <agent> --print` と `sessiontower show <ref> --transcript` で確認し、必要に応じて `relay.extra_secret_patterns` に正規表現を追加してください。TUI 自体の画面はマスクされません。

## 対応エージェント

| エージェント | ID | 既定の保存先 | 優先順位 | 再開 (`Enter`) | 引き継ぎ (`Tab`) | 任意スキルの配置先 |
|--------------|----|--------------|----------|----------------|------------------|--------------------|
| Claude Code | `claude` | `~/.claude` | `agents.claude.root`, `CLAUDE_CONFIG_DIR`, 既定 | はい (安全な移動コピー含む) | 元および先 | `<agent root>/skills/sessiontower/` |
| Codex CLI | `codex` | `~/.codex` | `agents.codex.root`, `CODEX_HOME`, 既定 | はい | 元および先 | `<agent root>/skills/sessiontower/` |
| Antigravity CLI | `agy` | `~/.gemini/antigravity-cli` | `agents.agy.root`, 既定 | はい | 元および先 | `~/.gemini/config/skills/sessiontower/` |

`config.toml` の `[agents.<id>]` で `enabled = false` にして無効化したり、`resume`、`start`、`new`、`color`、`glyph`、`art`、`skills` を上書きできます。

## TUI キーとマウス

| 操作 | 動作 |
|------|------|
| `↑` / `↓`, `PgUp` / `PgDn`, `Home` / `End` | セッション選択移動 (プレビューフォーカス時は会話スクロール) |
| 文字入力 / `Backspace` / `Ctrl+W` | フィルタ編集 (`dir:<文字列>`, `agent:<接頭辞>` 対応) |
| `Ctrl+U` | 検索フィルタを消去 |
| `Enter` | 選択セッションを元のエージェントとフォルダで再開 |
| `Tab` | 引き継ぎピッカーを開く |
| `Ctrl+O` | カレントフォルダで新規セッションを開くピッカー |
| `Ctrl+R`, `Alt+→` | プレビュースクロールフォーカス切替 (`Alt+↑↓` は一覧のままスクロール) |
| `Ctrl+A` | エージェントフィルタタブを循環 |
| `Ctrl+D` | 全フォルダ / カレントフォルダ切替 |
| `Ctrl+L` | 表示言語をライブ切替 (`en`, `ko`, `ja`, `zh`, `es`) |
| `Ctrl+T`, `Ctrl+/` | プレビュー欄の表示/非表示 |
| `Esc` | プレビュー解除、ピッカーを閉じる、または終了 (誤終了防止のため起動後 400 ms は無視) |
| プレビュー上のホイール | クリックせずフォーカスを維持したまま3行ずつスクロール |
| 一覧 / ピッカー上のホイール | セッション選択移動 / カード強調の循環 |
| 左クリック | セッション選択、タブ/フォルダ/言語バッジ切替、プレビューフォーカス、カード決定 |

6つの主要操作 (`resume`, `relay`, `new_session`, `folder_toggle`, `preview_toggle`, `clear_filter`) は `config.toml` の `[keys]` で再割り当てでき、補助ショートカットより優先されます。詳細は [keys.md](../specs/001-session-relay/contracts/keys.md) を参照してください。

## ターミナルとシェルのホットキー

`sessiontower integrate <target>` で、カレントフォルダからキー1回で起動するスニペットを出力します。

| 対象 | 追加先 | 既定キー |
|------|--------|----------|
| `wezterm` | `wezterm.lua` (`config` 生成後) | Leader → Shift+N |
| `tmux` | `~/.tmux.conf` (tmux 3.2 以上) | prefix → R |
| `zellij` | `~/.config/zellij/config.kdl` | Alt+R |
| `kitty` | `~/.config/kitty/kitty.conf` | Ctrl+Shift+R |
| `wt` | Windows Terminal `settings.json` (`actions` に追加) | Ctrl+Shift+R |
| `zsh` | `~/.zshrc` | Ctrl+X → R |
| `bash` | `~/.bashrc` | Ctrl+X → R |
| `fish` | `~/.config/fish/config.fish` | Ctrl+X → R |
| `pwsh` | `$PROFILE` | Ctrl+X → R |

例: `sessiontower integrate zsh >> ~/.zshrc`

デスクトップターミナル (WezTerm, kitty, Windows Terminal) はシェルの PATH を引き継がない場合があるため、実行時の絶対パスを埋め込みます。ポップアップ (tmux, Zellij) とシェルウィジェットは `--after-exit close` を渡し、終了時に自動で閉じます。タブは `launch.after_exit = "close"` を設定しない限りシェルを開いたまま残します。Windows Terminal のキーアクションはアクティブシェルの作業フォルダを参照できないため、プロファイルの開始フォルダで開きます。

## 連携スキル (任意)

`sessiontower skill install` は検出された各エージェントのスキルフォルダへ任意の `sessiontower` スキルを配置し、「ログインに関する Codex のセッションを探して」とエージェントに依頼できるようにします。引き継ぎ自体はスキルなしで動作します。

フォルダが存在しない場合、またはマーカーファイルを含み全インストールファイルが未編集の場合にのみ更新します(変更されたファイルがあれば上書きせず終了コード 6 を返します)。`--dry-run` で事前確認、`--agent <id>` (複数指定可) で対象制限ができます。

## 設定とアクセシビリティ

設定ファイルなしですぐ使えます。カスタマイズする場合は以下に `config.toml` を作成してください。

- Linux / macOS: `$XDG_CONFIG_HOME/sessiontower/config.toml` (既定 `~/.config/sessiontower/config.toml`。macOS は `~/Library/Application Support/sessiontower/config.toml` も可)
- Windows: `%APPDATA%\sessiontower\config.toml`

`SESSIONTOWER_CONFIG` で別パスを指定できます。全キー仕様は [config.md](../specs/001-session-relay/contracts/config.md) を参照してください。

- **言語:** `ui.language = "auto"` は OS 言語に従い、未対応言語は英語になります。同梱言語は `en`, `ko`, `ja`, `zh`, `es` です。
- **テーマとコントラスト:** `ui.theme = "auto"` は起動時にターミナル背景の明暗 (OSC 11) を自動判定します。全色が WCAG 4.5:1 を満たすか検証され、`NO_COLOR` で色を無効化できます。
- **スクリーンリーダーとアニメーション:** `--screen-reader` (または `ui.screen_reader = true`、`reduce_motion` を自動有効化) は代替画面を使わない番号付き画面に切り替わります。`ui.reduce_motion = true` でカードアートを静止表示にします。
- **カードアート:** 回転する 3D ワードマーク (`CLAUDE`, `CODEX`, `AGY`) は内蔵ピクセルフォントから生成されます。`agents.<id>.glyph` や `agents.<id>.art` (`---` 区切りの `.frames` または `.svg` パス) でローカル差し替え可能です。

## アンインストール

導入に使ったパッケージマネージャでバイナリを削除し(例: `brew uninstall sessiontower`, `scoop uninstall sessiontower`, `winget uninstall CHOOSLA.sessiontower`, `cargo uninstall sessiontower`)、必要に応じて `sessiontower doctor` が表示する設定/キャッシュ/状態フォルダと `sessiontower skill install` で作成した `sessiontower/` フォルダを削除してください。

## 検証とデモ

```sh
cargo test --workspace --locked          # 単体、スナップショット (insta)、PTY E2E テスト
cargo xtask ftl-check                    # 5言語 Fluent ファイルの完全性チェック
cargo xtask budget                       # リリース性能と 60fps フレーム落ち検査
cargo xtask budget --live                # 1,000 セッション / 25 MiB ベンチをライブ表示
```

合成セッションから [relay-hero.png](relay-hero.png) と [demo.gif](demo.gif) を再生成するには [VHS](https://github.com/charmbracelet/vhs) を入れて以下を実行します。

```sh
cargo build --release --locked -p sessiontower
cargo run -p xtask --locked -- demo
vhs docs/demo/hero.tape
vhs docs/demo/demo.tape
python docs/demo/overlay_keys.py
```

## ライセンス

MIT または Apache-2.0 のいずれかを選択できます。サードパーティ製品名は互換ローカル CLI の識別のためにのみ記載しています。
