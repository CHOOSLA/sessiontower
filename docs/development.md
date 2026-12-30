# Development and verification

## Checks and tests

```sh
cargo xtask preflight                    # fmt, clippy (cross-OS), build.rs closure, FTL, workspace tests
cargo test --workspace --locked          # unit, snapshot (insta) and PTY E2E tests
cargo xtask ftl-check                    # verify all 5 Fluent locales (en, ko, ja, zh, es)
cargo xtask budget                       # release performance and 60fps frame-drop check
cargo xtask budget --live                # watch the 1,000-session / 25 MiB benchmark live
```

## Regenerating README visuals

To regenerate [relay-hero.png](relay-hero.png) and [demo.gif](demo.gif) from isolated synthetic sessions with [VHS](https://github.com/charmbracelet/vhs):

```sh
cargo build --release --locked -p sessiontower
cargo run -p xtask --locked -- demo
vhs docs/demo/hero.tape
vhs docs/demo/demo.tape
python docs/demo/overlay_keys.py
```
