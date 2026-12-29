# Regenerate high-DPI relay hero screenshot from synthetic sessions:
#   cargo build --release --locked -p sessiontower
#   cargo run -p xtask --locked -- demo
#   vhs docs/demo/hero.tape
#   python docs/demo/overlay_keys.py

Output target/vhs-demo/hero-discard.gif

Set Shell "pwsh"
Set FontFamily "Cascadia Mono, Malgun Gothic, Yu Gothic UI, Microsoft YaHei UI, Consolas, monospace"
Set FontSize 20
Set Width 1600
Set Height 960
Set Padding 20
Set Framerate 15
Set Theme "Catppuccin Macchiato"

Hide
Type "$env:PATH = (Resolve-Path 'target\vhs-demo\bin').Path + ';' + $env:PATH; function prompt { '> ' }; Clear-Host"
Enter
Sleep 400ms
Type "sessiontower"
Enter
Sleep 1.0s
Ctrl+R
Sleep 150ms
Up 10
Sleep 150ms
Escape
Sleep 250ms
Tab
Sleep 350ms
Show
Sleep 100ms
Screenshot target/vhs-demo/raw-hero.png

Hide
Escape
Sleep 150ms
Ctrl+C
Sleep 200ms
