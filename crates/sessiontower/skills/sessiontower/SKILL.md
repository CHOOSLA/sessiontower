---
name: sessiontower
description: Find, load or continue a past conversation from any coding agent on this machine (Claude Code, Codex, Antigravity). Use when the user refers to an earlier session or asks to pick up work done before, such as "the Codex session about login", "what did we decide in the last Claude conversation", "continue the conversation from yesterday", "코덱스에서 했던 대화 불러와" or "지난번 클로드 대화 이어서 해 줘".
---

# sessiontower

`sessiontower` lists every coding-agent conversation on this machine and prints any of them as
plain text. Use only the three commands below. Do not read the agents' own session files or
folders, and do not parse anything other than the JSON these commands print.

## 1. Find the session

```sh
sessiontower search "<words>" --json   # words the user remembers: title, folder or their own messages
sessiontower list --json --limit 20    # the most recent sessions, when there is nothing to search for
```

Quote the search words as one argument. Optional `dir:<folder>` and `agent:<name>` tokens
(both case-insensitive) narrow by folder substring or agent prefix. Both print
`{"version":1,"sessions":[...]}`. Each session has `agent`, `id`, `title`, `cwd`, `last_at`
and `user_turns`. `search` exits 1 when nothing matches; then try fewer or other words, or
`list`.

The reference of a session is `<agent>:<id>`, for example `codex:01a119e9-…`. Use the whole id
as `list` or `search` printed it. If several sessions match, show the user the candidates
(agent, title, folder, `last_at`) and let them choose. Do not pick one yourself.

## 2. Read it

```sh
sessiontower show <reference> --transcript
```

The transcript comes in pages. A page that is not the last ends with
`— page i/n — next: sessiontower show <reference> --transcript --page N`; run that command, and
keep going until a page ends with `— page n/n — end —`. Secrets in the transcript are already
shown as `[secret masked]`.

## 3. Continue

Tell the user in a few lines what was decided and what was left to do, then continue from there.
If a command fails or `sessiontower` is not installed, say so; do not guess the conversation.

Optional: to hand off the conversation to another tool or export a standalone summary, run
`sessiontower relay <reference> --copy` or `sessiontower relay <reference> --output` to produce
a secret-masked Markdown handoff document.
