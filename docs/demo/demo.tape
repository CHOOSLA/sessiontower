# Regenerate README demo from synthetic sessions with keystroke HUD overlay:
#   cargo build --release --locked -p sessiontower
#   cargo run -p xtask --locked -- demo
#   vhs docs/demo/demo.tape
#   python docs/demo/overlay_keys.py

Output target/vhs-demo/raw-demo.gif

Set Shell "pwsh"
Set FontFamily "Cascadia Mono, Malgun Gothic, Yu Gothic UI, Microsoft YaHei UI, Consolas, monospace"
Set FontSize 15
Set Width 1200
Set Height 720
Set Padding 16
Set Framerate 30
Set Theme "Catppuccin Macchiato"

Hide
Type "$env:PATH = (Resolve-Path 'target\vhs-demo\bin').Path + ';' + $env:PATH; function prompt { '> ' }; Clear-Host"
Enter
Sleep 400ms
Type "sessiontower"
Enter
Sleep 1.0s
Show

# Act 1: Browse sessions across agents
Sleep 450ms
Down
Sleep 600ms
Down
Sleep 650ms
Up
Sleep 550ms
Up
Sleep 600ms

# Act 2: Latest-first Markdown preview scroll (tables and 4-sided code boxes)
Ctrl+R
Sleep 550ms
PageUp
Sleep 850ms
PageDown
Sleep 650ms
Escape
Sleep 500ms

# Act 3: Instant search and clear
Set TypingSpeed 140ms
Type "auth"
Sleep 850ms
Ctrl+U
Sleep 550ms

# Act 4: Cross-AI Relay Picker + live 5-language cycling + clean loop back
Tab
Sleep 850ms
Right
Sleep 700ms
Left
Sleep 650ms
Ctrl+L
Sleep 650ms
Ctrl+L
Sleep 650ms
Ctrl+L
Sleep 650ms
Ctrl+L
Sleep 550ms
Ctrl+L
Sleep 550ms
Escape
Sleep 600ms

Hide
Ctrl+C
Sleep 200ms
