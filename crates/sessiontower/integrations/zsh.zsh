# sessiontower for zsh: Alt+Shift+N (or Ctrl+X, then R on macOS) opens the session list from the
# prompt; you come back to the same prompt when the agent or the list exits. Add to ~/.zshrc.
sessiontower-widget() {
  zle -I
  # Prefer the real TTY device ($TTY, e.g. /dev/ttys001) over the /dev/tty alias because ZLE
  # redirects stdin to /dev/null and macOS kqueue cannot poll /dev/tty.
  if [ -t 0 ]; then
    sessiontower --after-exit close
  elif [ -n "${TTY:-}" ] && [ -r "$TTY" ]; then
    sessiontower --after-exit close <"$TTY"
  else
    sessiontower --after-exit close </dev/tty
  fi
  zle reset-prompt
}
zle -N sessiontower-widget
bindkey -M emacs '^[N' sessiontower-widget
bindkey -M viins '^[N' sessiontower-widget
bindkey -M emacs '^Xr' sessiontower-widget
bindkey -M emacs '^XR' sessiontower-widget
bindkey -M viins '^Xr' sessiontower-widget
bindkey -M viins '^XR' sessiontower-widget
