# sessiontower for zsh: Ctrl+X, then R opens the session list from the prompt; you come back to
# the same prompt when the agent or the list exits. Add to ~/.zshrc.
sessiontower-widget() {
  zle -I
  # The terminal itself, not the /dev/tty alias, when stdin already is one (macOS kqueue
  # cannot wait on the alias).
  if [ -t 0 ]; then
    sessiontower --after-exit close
  else
    sessiontower --after-exit close </dev/tty
  fi
  zle reset-prompt
}
zle -N sessiontower-widget
bindkey '^Xr' sessiontower-widget
bindkey '^XR' sessiontower-widget
