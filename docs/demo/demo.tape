# Regenerate README demo from synthetic sessions:
#   cargo build --release --locked -p sessiontower
#   cargo run -p xtask --locked -- demo
#   vhs docs/demo/demo.tape

Output docs/demo.gif

Set Shell "pwsh"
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
Tab
Sleep 400ms
Show

# Act 1: 3D Relay Picker hero (frame 0)
Sleep 1.3s
Right
Sleep 900ms
Ctrl+L
Sleep 1.0s
Ctrl+L
Sleep 600ms
Escape
Sleep 600ms

# Act 2: Latest-first Markdown scroll, session browsing and search
Ctrl+R
Sleep 500ms
Up 8
Sleep 700ms
Down 8
Sleep 500ms
Escape
Sleep 400ms

Down
Sleep 600ms
Down
Sleep 800ms
Up
Sleep 250ms
Up
Sleep 500ms

Type "auth"
Sleep 800ms
Ctrl+U
Sleep 500ms

# Act 3: Seamless loop back to 3D Relay Picker
Tab
Sleep 800ms

Hide
Escape
Sleep 150ms
Ctrl+C
Sleep 200ms
