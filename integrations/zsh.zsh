# agent-relay for zsh: Ctrl+X, then R opens the session list from the prompt; you come back to
# the same prompt when the agent or the list exits. Add to ~/.zshrc.
agent-relay-widget() {
  zle -I
  # The terminal itself, not the /dev/tty alias, when stdin already is one (macOS kqueue
  # cannot wait on the alias).
  if [ -t 0 ]; then
    agent-relay --after-exit close
  else
    agent-relay --after-exit close </dev/tty
  fi
  zle reset-prompt
}
zle -N agent-relay-widget
bindkey '^Xr' agent-relay-widget
bindkey '^XR' agent-relay-widget
