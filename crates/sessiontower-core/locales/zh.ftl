# 简体中文。键名与 en.ftl 一致，缺失的键将自动回退为英文。
# 命令名、配置键与文件名不作翻译。

untitled = (无标题)
diverged-marker = 副本已分叉
masking-failed = 无法加载配置的密钥脱敏规则。
search-no-match = 没有匹配的会话。
resume-not-found = 未找到与 { $reference } 匹配的会话。
resume-ambiguous = 有多个会话匹配 { $reference }。请使用包含代理名称的更长引用。
resume-diverged = 该会话的多个副本已分叉，已拒绝恢复。
resume-unavailable = { $agent } 不可用。请检查其配置命令是否已安装。
resume-io = 无法恢复会话。{ $detail }
resume-home = 原文件夹不可用，改为从 { $folder } 恢复。
resume-copied = 已将 Claude 对话记录副本放到 { $path }。
resume-updated = 已更新位于 { $path } 的旧版 Claude 对话记录副本。

doctor-installed = 已安装
doctor-unavailable = 不可用
doctor-agent = { $agent } ({ $installed }) | 会话 { $sessions } | 警告 { $warnings } | { $root }
doctor-warning = 配置警告 | { $detail }
config-unreadable = { $path }: 无法读取 ({ $detail })
config-invalid-toml = 配置不是有效的 TOML，将使用默认值: { $detail }
config-not-table = { $path }: 必须是表
config-unknown-agent = { $path }: 未知代理
config-unknown-section = { $path }: 未知配置段
config-unknown-key = { $path }: 未知键或无效值，已忽略
config-untranslated = ui.language: 没有 `{ $lang }` 的翻译，改为显示英文
config-typed-key = { $path }: `{ $key }` 属于输入字符，将保留在过滤框中并维持默认值 `{ $default }`
config-fixed-key = { $path }: `{ $key }` 保留用于退出或导航，维持默认值 `{ $default }`
config-duplicate-key = { $path }: `{ $key }` 已绑定到 { $other }，维持默认值 `{ $default }`
config-bad-regex = relay.extra_secret_patterns: `{ $pattern }` 不是有效正则表达式，已跳过
config-relay-range = { $path }: { $value } 超出范围 ({ $min }..{ $max })；使用默认值 { $default }
error-session-id = 会话 ID 包含代理会话 ID 中不应出现的字符。
error-copy-changed = 复制期间 Claude Code 对话记录发生了变化，请重试。
error-copy-destination = { $path } 不是常规文件，无法复制到该位置。
error-command = 命令 `{ $command }` 为空或引号未闭合。
error-program-missing = 在 PATH 中找不到 { $program }。
error-batch-file = { $program } 是批处理文件，无法完整接收这些参数。请在 [launch] 下设置 use_shell = true，或改为指向代理的 .exe。
doctor-color = 颜色警告 | { $agent } 的颜色 { $color } 相对背景 { $background } 的对比度为 { $ratio }:1 (需要 4.5:1)，将使用默认颜色
doctor-paths = 缓存 { $cache } | 状态 { $state }
doctor-launch = 上次启动 | 首帧 { $first } ms | 刷新 { $refresh } ms | 空闲 RSS { $rss } MB
doctor-preview = 上次预览 | 首次 { $first } ms | 对话 { $bytes } 字节 | 缓存 { $cached } ms
doctor-picker = 上次卡片界面 | 最慢动画帧 { $frame } ms

tui-no-agents = 未找到任何代理或会话。请运行 sessiontower doctor 检查配置路径。
tui-no-sessions = 没有可显示的会话。
tui-terminal-required = 会话列表需要交互式终端。普通输出请使用 sessiontower list。
tui-error = 无法打开会话列表。{ $detail }
tui-refresh-failed = 后台刷新在返回会话列表前已结束。
tui-search-title = 搜索
tui-search-placeholder = 搜索标题、文件夹 (dir:)、代理 (agent:) 或你的消息…
tui-sessions-title = 会话
tui-agent-all = 全部
tui-refreshing = 刷新中…
tui-warnings-badge = ! 已跳过部分记录 (doctor)
tui-scope-all = 所有文件夹
tui-scope-here = 文件夹: { $folder }
tui-action-resume = 恢复
tui-action-relay = 交接给其他 AI
tui-action-new = 新建
tui-action-agent = 代理
tui-action-folder = 文件夹
tui-action-preview = 预览
tui-action-focus = 滚动对话
tui-action-lang = 语言
tui-action-scroll = 滚动
tui-action-page = 翻页
tui-lang-badge = 中文
tui-action-back = 返回列表
tui-action-quit = 退出
tui-preview-focused = 预览 [滚动]
tui-preview-loading-full = 正在加载更早对话…
tui-preview-latest = 最新
tui-preview-wheel = 滚轮
tui-preview-actions = { $resume }: 在 { $agent } 中恢复   { $relay }: 交接给其他 AI
tui-preview-diverged = ! 副本已分叉 - 无法恢复，可通过 { $relay } 交接
tui-preview-turns = { $count } 轮
tui-preview-clipped = … 上方内容已折叠 (滚轮 / Alt+↑ 查看更早对话)
tui-preview-capped = … 已省略更早对话 - 完整查看: sessiontower show { $ref } --transcript
tui-time-now = 刚刚
tui-time-minutes = { $count }分钟前
tui-time-hours = { $count }小时前
tui-time-days = { $count }天前
bench-missing-open = 基准测试脚本必须以 open 开头。
bench-invalid = 无效基准步骤 | { $step }
bench-with-command = 基准测试脚本必须不带子命令运行。
bench-refresh-timeout = 基准测试等待会话刷新超时。
bench-cached-count = 刷新前预期缓存 { $expected } 个会话，实际为 { $actual } 个。
brief-header =
    { $agent } | { $title } | { $id }
    { $cwd }
    { $first } → { $last } | 用户发言 { $turns } 条
brief-unknown = —
brief-user = 用户
brief-assistant = 助手
brief-tool = 工具
brief-io = 无法读取会话预览。{ $detail }
brief-title = 预览
brief-loading = 正在加载最近对话…
brief-empty = 没有可预览的对话。
brief-unavailable = 会话预览不可用。
bench-preview-failed = 所选预览未能渲染。
bench-preview-timeout = 基准测试等待预览超时。

# 接收代理将使用本消息语言回复。请保持在 500 字符以内。
relay-opening =
    { "[" }sessiontower] 请继续我在 { $agent } 中进行的对话 { $identity }。
    请先运行此命令加载对话: { $load }
    对话会分页输出，请读取所有页面 (每页末尾附有下一页命令)。
    然后用几句话总结已决定的内容和下一步计划，并接着继续。
    如果无法运行该命令，请直接说明，不要猜测。
relay-identity = "{ $title }" ({ $id }, 文件夹: { $folder })
relay-identity-no-folder = "{ $title }" ({ $id })
relay-identity-id-only = { $id }
relay-opening-pwsh = 在 PowerShell 中，请在带引号的路径前加上 &。
relay-opening-bundle =
    { "[" }sessiontower] 请继续我的 { $agent } 对话 { $identity }。
    请先阅读一次此交接摘要 (已知格式的敏感信息已脱敏): { $brief }
    仅在需要更早的上下文或被截断轮次的全文时，再搜索或读取: { $transcript }
relay-opening-bundle-note = 用户指示: { $note }
relay-opening-bundle-note-pointer = 请阅读 BRIEF.md 顶部的 "Steering instruction" 中的用户指示。
relay-opening-bundle-closing = 然后用几句话总结已决定的内容和下一步计划，并继续执行。
relay-note-truncated = 提示: 用户指示超过 300 个字符，已在内联中截断。
relay-staging-fallback = 提示: 交接包暂存已回退 ({ $reason })。
relay-rollback-partial = 警告: 未能完全清理 { $path } 中的交接包，请手动删除或运行 sessiontower relay --clean。
relay-clean-summary = 已删除 { $removed } 个交接包，清理 { $pruned } 个缺失记录，剩余 { $remaining } 个，跳过 { $skipped } 个未验证项。
doctor-handoff-bundles = 交接包: 活跃 { $active } 个，过期清理 { $expired } 个，根目录 { $roots } 个，未验证跳过 { $skipped } 个，损坏备份 { $backups } 个
relay-session-name = relay: { $title }
relay-unsafe-path = 该程序路径包含无法在所有 Shell 中安全引用的字符。请将 sessiontower 加入 PATH 后重试。
relay-too-long = 交接消息超过 1,200 字符。请将 sessiontower 安装到更短的路径或加入 PATH。
relay-io = 无法启动代理。{ $detail }
new-folder-missing = 文件夹 { $folder } 不存在。
show-usage = 请选择 --brief、--transcript 或 --json。
transcript-io = 无法读取会话记录。{ $detail }
transcript-page-range = 第 { $page } 页不存在，该会话记录共 { $total } 页。
picker-relay-title = 交接 | { $title }
picker-new-title = 新建会话 | { $folder }
picker-relay-notice = { $target } 将读取此对话 (已知格式的密钥会被脱敏)
picker-new-notice = { $agent } 将在 { $folder } 中开始新会话
picker-disabled = { $agent } 未安装，无法选择。
picker-none = 没有已启用的代理。
picker-checking = 正在检测已安装的代理…
picker-checking-card = 检测中…
picker-not-installed = 未安装
picker-same-agent = 新会话
picker-card-relay = 交接到这里
picker-card-new = 开始新对话
picker-help = 1–{ $last } 选择 | ←/→ 移动 | Enter 确认 | Esc 返回
plain-intro = sessiontower 屏幕阅读器模式。会话按最新时间排列。
plain-matches = { $count } 个会话:
plain-no-matches = 没有匹配的会话。
plain-more = 还有 { $count } 个，请输入关键词缩小范围。
plain-choose = 请输入会话编号、搜索词、n 新建会话或 q 退出:
plain-actions = 请输入 r 恢复、t 交接给其他代理、p 预览、b 返回或 q 退出:
plain-via-message = 命中消息: { $line }
plain-relay-to = 交接至:
plain-relay-notice = 所选代理将读取此对话 (已知格式的密钥会被脱敏)。
plain-new-with = 使用以下代理新建会话:
plain-agent-choose = 请输入代理编号，或输入 b 返回:
plain-invalid = 不是有效选项。
skill-none = 没有可安装技能的代理: 所选代理未安装或未找到主目录。
skill-dry-run = 演练模式: 不会写入任何文件。
skill-would-write = { $agent }: 将把技能写入 { $folder }
skill-would-upgrade = { $agent }: 将更新 { $folder } 中的技能
skill-written = { $agent }: 已将技能写入 { $folder }
skill-upgraded = { $agent }: 已更新 { $folder } 中的技能
skill-current = { $agent }: { $folder } 中的技能已是最新
skill-foreign = { $agent }: { $folder } 不是由 sessiontower 创建的，未作修改
skill-edited = { $agent }: { $folder } 中的 { $file } 在写入后被修改或删除，未作修改
skill-io = { $agent }: 无法将技能写入 { $folder }。{ $detail }
doctor-skill-outdated = 技能警告 | { $folder } 中的 { $agent } 技能版本过旧，请运行 sessiontower skill install
skill-newer = { $agent }: { $folder } 中的技能由更新版本的 sessiontower 写入，保持原样
skill-disabled = { $agent } 已在配置中禁用 (agents.{ $id }.enabled = false)，未作写入

# 命令行帮助。选项名与取值 (claude, shell 等) 保持原样。
cli-usage = 用法:
cli-commands = 命令
cli-arguments = 参数
cli-options = 选项
cli-about = 查找、恢复并在编码代理之间交接会话
cli-arg-screen-reader = 使用逐行纯文本界面替代全屏列表
cli-arg-lang = 本次运行语言，如 en、ko、ja、zh、es (优先于 ui.language)
cli-arg-after-exit = 代理退出后保留: shell 或 close (优先于 launch.after_exit)
cli-arg-help = 显示帮助
cli-arg-version = 显示版本
cli-help = 显示此帮助或指定命令的帮助
cli-help-subcommand = 要查看帮助的命令
cli-list = 按最新时间列出会话
cli-arg-agents = 仅显示此代理: claude、codex 或 agy (可重复指定)
cli-arg-limit = 最多显示 N 个会话
cli-arg-cwd = 仅显示在此文件夹启动的会话
cli-arg-json = 输出供其他程序读取的 JSON
cli-search = 使用与列表相同的过滤方式搜索
cli-arg-query = 在标题、文件夹和消息中搜索的词 (支持 dir: 和 agent:)
cli-show = 查看会话: 预览摘要、分页记录或完整 JSON
cli-arg-reference = 会话引用: 如 codex:019b2c4e 的 agent:id，或全局唯一的 ID 前缀
cli-arg-brief = 与列表预览窗格相同的摘要
cli-arg-last = 要包含的最近 N 轮 (摘要默认 8；也可与 --transcript 配合使用)
cli-show-from-turn = 从第 N 轮 (从 1 开始) 起显示对话 (与 --transcript 配合使用)
cli-arg-transcript = 分页输出清理后的对话记录
cli-arg-page = 对话记录页码 (默认 1)
cli-resume = 在原代理和原文件夹中恢复会话
cli-arg-print = 仅打印命令而不执行
cli-relay = 将此会话交接给其他代理 (或在同代理中开新会话)
cli-arg-to = 目标代理: claude、codex 或 agy
cli-relay-no-bundle = 跳过暂存交接包文件，使用基于命令的开场提示
cli-relay-clean = 删除所有已跟踪的交接包并清理缺失的注册表记录
cli-new = 启动代理的新会话
cli-arg-agent = 代理: claude、codex 或 agy
cli-new-cwd = 启动文件夹 (默认为当前文件夹)
cli-integrate = 输出终端或 Shell 的快捷键配置片段
cli-arg-target = wezterm, tmux, zellij, kitty, wt, zsh, bash, fish 或 pwsh
cli-skill = 可选配套技能
cli-skill-install = 在代理技能目录中创建 sessiontower/
cli-skill-install-agents = 仅针对此代理: claude、codex 或 agy (可重复，默认为所有已使用代理)
cli-arg-dry-run = 仅预览将写入的内容而不实际写入
cli-doctor = 检测到的代理、位置、数量与上次启动耗时
