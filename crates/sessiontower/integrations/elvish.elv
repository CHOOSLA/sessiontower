# sessiontower for Elvish: Alt+Shift+N (or Ctrl+O on macOS) opens the session list from the
# prompt; you come back to the same prompt when the agent or the list exits. Add to ~/.config/elvish/rc.elv.
var _st_open = {
    sessiontower --after-exit close </dev/tty >/dev/tty 2>/dev/tty
    edit:redraw &full=$true
}
set edit:insert:binding[Alt-N] = $_st_open
set edit:insert:binding[Ctrl-O] = $_st_open
