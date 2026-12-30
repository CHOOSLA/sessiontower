# sessiontower for xonsh: Alt+Shift+N (or Ctrl+X, then R on macOS) opens the session list from
# the prompt; you come back to the same prompt when the agent or the list exits. Add to ~/.xonshrc.
import subprocess
from prompt_toolkit.application.run_in_terminal import run_in_terminal


@events.on_ptk_create
def _sessiontower_keybindings(bindings, **kw):
    def _launch(event):
        def _run():
            subprocess.run(["sessiontower", "--after-exit", "close"], check=False)

        run_in_terminal(_run)

    bindings.add("escape", "N")(_launch)
    bindings.add("c-x", "r")(_launch)
    bindings.add("c-x", "R")(_launch)
