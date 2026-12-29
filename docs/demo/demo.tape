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
Show

Type "sessiontower"
Enter
Sleep 1.2s

Down
Sleep 700ms
Down
Sleep 900ms
Up
Sleep 300ms
Up
Sleep 700ms

Ctrl+R
Sleep 600ms
Up 8
Sleep 500ms
Down 8
Sleep 500ms
Escape
Sleep 500ms

Type "auth"
Sleep 900ms
Ctrl+U
Sleep 600ms

Ctrl+L
Sleep 1.0s
Tab
Sleep 1.4s
Right
Sleep 800ms
Ctrl+L
Sleep 1.0s
Escape
Sleep 600ms
Ctrl+C
Sleep 300ms
