# 日本語。キーは en.ftl と同じで、未訳のキーは英語で表示されます。
# コマンド名、設定キー、ファイル名は翻訳しません。

untitled = (無題)
diverged-marker = 分岐したコピー
masking-failed = 設定した秘密情報マスク規則を読み込めませんでした。
search-no-match = 一致するセッションがありません。
resume-not-found = { $reference } に一致するセッションがありません。
resume-ambiguous = { $reference } に一致するセッションが複数あります。エージェント名付きの長い参照を指定してください。
resume-diverged = このセッションのコピーが互いに分岐しているため、再開を中止しました。
resume-unavailable = { $agent } を利用できません。設定されたコマンドがインストールされているか確認してください。
resume-io = セッションを再開できませんでした。{ $detail }
resume-home = 元のフォルダが見つからないため、{ $folder } から再開します。
resume-copied = Claude 会話ログのコピーを { $path } に配置しました。
resume-updated = { $path } にある古い Claude 会話ログのコピーを更新しました。

doctor-installed = インストール済み
doctor-unavailable = 利用不可
doctor-agent = { $agent } ({ $installed }) | セッション { $sessions }件 | 警告 { $warnings }件 | { $root }
doctor-warning = 設定警告 | { $detail }
config-unreadable = { $path }: 読み取れません ({ $detail })
config-invalid-toml = 設定が有効な TOML ではないため、既定値を使用します: { $detail }
config-not-table = { $path }: テーブルである必要があります
config-unknown-agent = { $path }: 不明なエージェントです
config-unknown-section = { $path }: 不明なセクションです
config-unknown-key = { $path }: 不明なキーまたは無効な値のため無視しました
config-untranslated = ui.language: `{ $lang }` の翻訳がないため英語で表示します
config-typed-key = { $path }: `{ $key }` は入力文字でフィルタに入るため、既定値 `{ $default }` を維持します
config-fixed-key = { $path }: `{ $key }` は終了や移動に予約されているため、既定値 `{ $default }` を維持します
config-duplicate-key = { $path }: `{ $key }` はすでに { $other } に割り当てられているため、既定値 `{ $default }` を維持します
config-bad-regex = relay.extra_secret_patterns: `{ $pattern }` は有効な正規表現ではないためスキップしました
config-relay-range = { $path }: { $value } は範囲外です ({ $min }..{ $max })。既定値 { $default } を使用します
error-session-id = セッション ID にエージェントのセッション ID では使われない文字が含まれています。
error-copy-changed = コピー中に Claude Code の会話ログが変更されました。もう一度お試しください。
error-copy-destination = { $path } は通常ファイルではないためコピーできません。
error-command = コマンド `{ $command }` が空か、引用符が閉じていません。
error-program-missing = PATH 上に { $program } が見つかりませんでした。
error-batch-file = { $program } はバッチファイルのため、これらの引数をそのまま受け取れません。[launch] で use_shell = true にするか、エージェントの .exe を指定してください。
doctor-color = 色警告 | { $agent } の色 { $color } は背景 { $background } とのコントラスト比が { $ratio }:1 です (4.5:1 必要)。既定色を使用します
doctor-paths = キャッシュ { $cache } | 状態 { $state }
doctor-launch = 前回の起動 | 初回フレーム { $first } ms | 再読込 { $refresh } ms | 待機 RSS { $rss } MB
doctor-preview = 前回のプレビュー | 初回 { $first } ms | 会話ログ { $bytes } バイト | キャッシュ { $cached } ms
doctor-picker = 前回のカード画面 | 最遅アートフレーム { $frame } ms

tui-no-agents = エージェントもセッションも見つかりませんでした。sessiontower doctor で設定場所を確認してください。
tui-no-sessions = 表示するセッションがありません。
tui-terminal-required = セッション一覧には対話型ターミナルが必要です。通常出力には sessiontower list を使ってください。
tui-error = セッション一覧を開けませんでした。{ $detail }
tui-refresh-failed = バックグラウンド更新がセッション一覧を返す前に終了しました。
tui-search-title = 検索
tui-search-placeholder = タイトル、フォルダ (dir:)、エージェント (agent:)、発言を検索…
tui-sessions-title = セッション
tui-agent-all = すべて
tui-refreshing = 更新中…
tui-warnings-badge = ! 一部レコードをスキップ (doctor)
tui-scope-all = 全フォルダ
tui-scope-here = フォルダ: { $folder }
tui-action-resume = 再開
tui-action-relay = 他の AI に渡す
tui-action-new = 新規
tui-action-agent = エージェント
tui-action-folder = フォルダ
tui-action-preview = プレビュー
tui-action-focus = スクロール
tui-action-lang = 言語
tui-action-scroll = スクロール
tui-action-page = ページ
tui-lang-badge = 日本語
tui-action-back = 一覧へ戻る
tui-action-quit = 終了
tui-preview-focused = プレビュー [スクロール]
tui-preview-loading-full = 以前の会話を読み込み中…
tui-preview-latest = 最新
tui-preview-wheel = ホイール
tui-preview-actions = { $resume }: { $agent } で再開   { $relay }: 他の AI に渡す
tui-preview-diverged = ! 分岐したコピー - 再開不可、{ $relay } 引き継ぎ可
tui-preview-turns = { $count } ターン
tui-preview-clipped = … 上の会話は省略 (ホイール / Alt+↑ で表示)
tui-preview-capped = … 以前の会話を省略 - 全文: sessiontower show { $ref } --transcript
tui-time-now = たった今
tui-time-minutes = { $count }分前
tui-time-hours = { $count }時間前
tui-time-days = { $count }日前
bench-missing-open = ベンチマークスクリプトは open で始める必要があります。
bench-invalid = 無効なベンチマーク手順 | { $step }
bench-with-command = ベンチマークスクリプトはサブコマンドなしで使ってください。
bench-refresh-timeout = ベンチマークがセッション更新の待機中にタイムアウトしました。
bench-cached-count = 更新前のキャッシュ済みセッション数は { $expected } 件を期待しましたが { $actual } 件でした。
brief-header =
    { $agent } | { $title } | { $id }
    { $cwd }
    { $first } → { $last } | ユーザー発言 { $turns }件
brief-unknown = —
brief-user = ユーザー
brief-assistant = アシスタント
brief-tool = ツール
brief-io = セッションプレビューを読み取れませんでした。{ $detail }
brief-title = プレビュー
brief-loading = 最近のターンを読み込み中…
brief-empty = プレビューするターンがありません。
brief-unavailable = セッションプレビューは利用できません。
bench-preview-failed = 選択したプレビューが描画されませんでした。
bench-preview-timeout = ベンチマークがプレビュー待機中にタイムアウトしました。

# 引き継ぎ先エージェントはこの言語で応答します。500文字以内に保ちます。
relay-opening =
    { "[" }sessiontower] { $agent } で進めていた会話 { $identity } を引き継いでください。
    最初に次のコマンドを実行して会話を読み込んでください: { $load }
    会話はページ単位で出力されます。すべてのページを読んでください (各ページ末尾に次ページのコマンドがあります)。
    その後、決定事項と次の作業を数行でまとめてから作業を続けてください。
    コマンドを実行できない場合は推測せず、その旨を伝えてください。
relay-identity = "{ $title }" ({ $id }, フォルダ: { $folder })
relay-identity-no-folder = "{ $title }" ({ $id })
relay-identity-id-only = { $id }
relay-opening-pwsh = PowerShell では引用符付きパスの前に & を付けてください。
relay-opening-bundle =
    { "[" }sessiontower] { $agent } の会話 { $identity } を続けてください。
    最初にこの要約を一度読んでください (既知形式の秘密情報はマスク済み): { $brief }
    以前の詳細や省略されたターンの全文が必要な場合のみ、次を検索または参照してください: { $transcript }
relay-opening-bundle-note = ユーザー指示: { $note }
relay-opening-bundle-note-pointer = BRIEF.md 冒頭の "Steering instruction" にあるユーザー指示を読んでください。
relay-opening-bundle-closing = その後、決定事項と次の手順を数行でまとめてから作業を続けてください。
relay-note-truncated = 注意: 指示が 300 文字を超えたため、インラインで省略しました。
relay-staging-fallback = 通知: バンドルの配置がフォールバックしました ({ $reason })。
relay-rollback-partial = 警告: { $path } のバンドルを完全に削除できませんでした。手動で削除するか sessiontower relay --clean を実行してください。
relay-clean-summary = { $removed } 件削除、{ $pruned } 件の欠損エントリを整理、残り { $remaining } 件、未検証のため { $skipped } 件スキップ。
doctor-handoff-bundles = 引き継ぎバンドル: 有効 { $active } 件、期限切れ削除 { $expired } 件、ルート { $roots } 件、未検証スキップ { $skipped } 件、破損バックアップ { $backups } 件
relay-session-name = relay: { $title }
relay-unsafe-path = この実行ファイルのパスには全シェルで安全に引用できない文字が含まれています。sessiontower を PATH に追加して再試行してください。
relay-too-long = 引き継ぎメッセージが 1,200 文字を超えます。sessiontower を短いパスに配置するか PATH に追加してください。
relay-io = エージェントを起動できませんでした。{ $detail }
new-folder-missing = フォルダ { $folder } が存在しません。
show-usage = --brief、--transcript、--json のいずれかを指定してください。
transcript-io = セッションの会話ログを読み取れませんでした。{ $detail }
transcript-page-range = ページ { $page } は存在しません。この会話ログは全 { $total } ページです。
picker-relay-title = 引き継ぎ | { $title }
picker-new-title = 新規セッション | { $folder }
picker-relay-notice = { $target } がこの会話を読み込みます (既知形式の秘密情報はマスクされます)
picker-new-notice = { $agent } が { $folder } で新規セッションを開始します
picker-disabled = { $agent } はインストールされていないため選択できません。
picker-none = 有効なエージェントがありません。
picker-checking = インストール済みエージェントを確認中…
picker-checking-card = 確認中…
picker-not-installed = 未インストール
picker-same-agent = 新規セッション
picker-card-relay = ここへ引き継ぐ
picker-card-new = 新規開始
picker-help = 1–{ $last } 選択 | ←/→ 移動 | Enter 決定 | Esc 戻る
plain-intro = sessiontower スクリーンリーダーモード。セッションは新しい順に表示されます。
plain-matches = セッション { $count }件:
plain-no-matches = 一致するセッションがありません。
plain-more = 他に { $count } 件あります。語句を入力して絞り込んでください。
plain-choose = セッション番号、検索語、新規は n、終了は q を入力してください:
plain-actions = 再開 r、別エージェントへ引き継ぎ t、プレビュー p、戻る b、終了 q を入力してください:
plain-via-message = メッセージで一致: { $line }
plain-relay-to = 引き継ぎ先:
plain-relay-notice = 選んだエージェントがこの会話を読み込みます (既知形式の秘密情報はマスクされます)。
plain-new-with = 新規セッションのエージェント:
plain-agent-choose = エージェント番号を入力するか、戻るには b を入力してください:
plain-invalid = 有効な選択肢ではありません。
skill-none = スキルを導入するエージェントがありません。選択されたエージェントはインストールされていないか、ホームフォルダが見つかりません。
skill-dry-run = ドライランです。何も書き込みません。
skill-would-write = { $agent }: { $folder } にスキルを書き込みます
skill-would-upgrade = { $agent }: { $folder } のスキルを更新します
skill-written = { $agent }: { $folder } にスキルを書き込みました
skill-upgraded = { $agent }: { $folder } のスキルを更新しました
skill-current = { $agent }: { $folder } のスキルは最新です
skill-foreign = { $agent }: { $folder } は sessiontower が作成したフォルダではないため変更しませんでした
skill-edited = { $agent }: { $folder } の { $file } が作成後に変更または削除されているため変更しませんでした
skill-io = { $agent }: { $folder } にスキルを書き込めませんでした。{ $detail }
doctor-skill-outdated = スキル警告 | { $folder } の { $agent } スキルが古くなっています。sessiontower skill install を実行してください
skill-newer = { $agent }: { $folder } のスキルはより新しい sessiontower が作成したためそのまま残しました
skill-disabled = { $agent } は設定で無効です (agents.{ $id }.enabled = false)。何も書き込みませんでした

# コマンドラインヘルプ。オプション名と値 (claude, shell など) は翻訳しません。
cli-usage = 使い方:
cli-commands = コマンド
cli-arguments = 引数
cli-options = オプション
cli-about = コーディングエージェントのセッションを検索、再開、引き継ぎます
cli-arg-screen-reader = 全画面一覧の代わりに1行ずつ読む画面を表示
cli-arg-lang = 今回の実行言語: en, ko, ja, zh, es など (ui.language より優先)
cli-arg-after-exit = エージェント終了後に残すもの: shell または close (launch.after_exit より優先)
cli-arg-help = ヘルプを表示
cli-arg-version = バージョンを表示
cli-help = このメッセージまたは指定コマンドのヘルプを表示
cli-help-subcommand = ヘルプを表示するコマンド
cli-list = 新しい順にセッションを表示
cli-arg-agents = 指定エージェントのみ: claude, codex, agy (複数指定可)
cli-arg-limit = 最大 N 件表示
cli-arg-cwd = このフォルダで開始したセッションのみ
cli-arg-json = 他プログラム向けの JSON を出力
cli-search = 一覧フィルタと同じ方式で検索
cli-arg-query = タイトル、フォルダ、発言から探す語句 (dir:, agent: 対応)
cli-show = セッション表示: 要約、ページ分割ログ、または全ログ JSON
cli-arg-reference = セッション参照: codex:019b2c4e のような agent:id、または一意な ID 接頭辞
cli-arg-brief = 一覧のプレビュー欄と同じ要約
cli-arg-last = 含める最新 N ターン (要約の既定は 8。--transcript でも有効)
cli-show-from-turn = 1 始まりのターン N 以降の会話を表示 (--transcript と併用)
cli-arg-transcript = 整形済み会話ログをページ単位で出力
cli-arg-page = 会話ログのページ番号 (既定 1)
cli-resume = セッションを元のエージェントとフォルダで再開
cli-arg-print = 実行せずにコマンドだけ表示
cli-relay = このセッションを別のエージェント (または同エージェントの新規セッション) へ引き継ぎ
cli-arg-to = 起動先エージェント: claude, codex, agy
cli-relay-no-bundle = バンドルを作成せずコマンドベースの開始プロンプトを使う
cli-relay-clean = 追跡中の全バンドルを削除し、欠損エントリを整理する
cli-new = エージェントの新規セッションを開始
cli-arg-agent = エージェント: claude, codex, agy
cli-new-cwd = 開始フォルダ (既定はカレントフォルダ)
cli-integrate = ターミナルやシェル用のキー設定スニペットを出力
cli-arg-target = wezterm, tmux, zellij, kitty, wt, zsh, bash, fish, pwsh
cli-skill = 任意の連携スキル
cli-skill-install = エージェントのスキルフォルダに sessiontower/ を作成
cli-skill-install-agents = 指定エージェントのみ: claude, codex, agy (複数指定可、既定は使用中の全エージェント)
cli-arg-dry-run = 書き込まずに予定内容を表示
cli-doctor = 検出したエージェント、場所、件数、前回起動時間
