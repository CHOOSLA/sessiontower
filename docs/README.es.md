<div align="center">

<img src="logo.svg" width="168" alt="logo de sessiontower">

<h1>sessiontower</h1>

Busca, reanuda y transfiere sesiones locales de Claude Code, Codex y Antigravity desde una sola interfaz de terminal.

[![CI](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml/badge.svg?style=flat-square)](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml)
![MSRV 1.89+](https://img.shields.io/badge/MSRV-1.89%2B-e0af68?style=flat-square)
![Platform](https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-7aa2f7?style=flat-square)
![License MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-9ece6a?style=flat-square)

[English](../README.md) | [한국어](README.ko.md) | [日本語](README.ja.md) | [简体中文](README.zh-CN.md) | **Español**

</div>

Las sesiones de agentes de código terminan repartidas en carpetas separadas para Claude Code, Codex y Antigravity. `sessiontower` reúne todas tus sesiones locales en una sola interfaz rápida de terminal para buscar conversaciones pasadas, pulsar `Enter` y retomarlas al instante, o pulsar `Tab` para pasar el contexto a otro agente sin copiar y pegar.

<p align="center">
  <img src="relay-hero.png" width="900" alt="selector de transferencia de sessiontower">
</p>

## Lo más destacado

- **Reanuda o transfiere en dos teclas.** Pulsa `Enter` para volver a la sesión original, o `Tab` seguido de `1`..`3` para enviarla a otro agente con claves y tokens ocultos.
- **Búsqueda en todos los agentes.** Filtra por título, carpeta, agente o palabras de tus prompts anteriores (`dir:<texto>`, `agent:<prefijo>`).
- **Vista previa en Markdown, lo más reciente primero.** Tablas, listas de verificación, bloques de código y desplazamiento con ratón o teclado.
- **Un atajo desde cualquier terminal o shell.** Fragmentos listos para 17 terminales, multiplexores y shells (`Alt+Shift+N` en Windows y Linux, `Cmd+Shift+N` en macOS).
- **Un solo binario local.** Funciona en Windows, macOS y Linux sin Python, Node, demonios ni red, y nunca modifica tus archivos de sesión originales.
- **5 idiomas integrados.** Cambia en vivo entre inglés, coreano, japonés, chino simplificado y español con `Ctrl+L`.

<p align="center">
  <img src="demo.gif" width="900" alt="demostración de sessiontower">
</p>

## Agentes compatibles

Claude Code (`claude`), Codex CLI (`codex`) y Antigravity CLI (`agy`). Consulta [cómo funciona la transferencia](how-relay-works.md) para ver el diagrama de flujo, los paquetes y la ocultación de secretos.

## Instalación

macOS / Linux (Homebrew):

```sh
brew install CHOOSLA/tap/sessiontower
```

macOS / Linux (script de instalación):

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.sh | sh
```

Windows (PowerShell o Scoop):

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.ps1 | iex"
# o
scoop bucket add choosla https://github.com/CHOOSLA/scoop-bucket
scoop install sessiontower
```

Cargo (todas las plataformas):

```sh
cargo install --locked sessiontower
```

Los archivos binarios y sumas `.sha256` están en la [página de lanzamientos](https://github.com/CHOOSLA/sessiontower/releases). Ejecuta `sessiontower doctor` tras instalar para comprobar los agentes y sesiones detectadas.

## Inicio rápido

```sh
sessiontower                               # abrir la TUI
sessiontower search "dir:api login bug"    # buscar desde la CLI
sessiontower resume claude:1f3a            # reanudar directamente
sessiontower relay claude:1f3a --to codex  # transferir a Codex
sessiontower relay claude:1f3a --copy      # copiar Markdown seguro al portapapeles
sessiontower new codex                     # abrir nueva sesión aquí
```

## Atajos de la TUI

| Tecla | Acción |
|-------|--------|
| Escribir / `Ctrl+U` | Filtrar sesiones (`dir:`, `agent:`) / limpiar filtro |
| `↑` / `↓` | Mover selección |
| `Enter` | Reanudar en el agente y carpeta originales |
| `Tab` | Abrir selector de transferencia (`1`..`3` lanzar, `n` nota, `s` rango, `c` copiar, `e` exportar) |
| `Ctrl+O` | Iniciar una nueva sesión en la carpeta actual |
| `Ctrl+D` | Alternar todas las carpetas / solo carpeta actual |
| `Ctrl+A` | Cambiar filtro de agente |
| `Ctrl+R` | Enfocar / desplazar vista previa Markdown (también con rueda del ratón) |
| `Ctrl+L` | Cambiar idioma en vivo (`en`, `ko`, `ja`, `zh`, `es`) |
| `Esc` | Cerrar selector o salir |

Consulta [Usage](usage.md#tui-keys-and-mouse) para el uso con ratón y la configuración de `[keys]`.

## Atajos de terminal y shell

Ejecuta `sessiontower integrate <target>` para imprimir el fragmento listo para pegar:

```sh
sessiontower integrate zsh >> ~/.zshrc
sessiontower integrate pwsh >> $PROFILE
sessiontower integrate ghostty >> ~/.config/ghostty/config
```

| Objetivo | Dónde pegarlo | Tecla por defecto |
|----------|---------------|-------------------|
| `wezterm` | `wezterm.lua` (después de `config`) | Alt+Shift+N (Win/Linux) / Cmd+Shift+N (macOS) |
| `ghostty` | `~/.config/ghostty/config` | Alt+Shift+N / Cmd+Shift+N |
| `kitty` | `~/.config/kitty/kitty.conf` | Alt+Shift+N (Linux) / Cmd+Shift+N (macOS) |
| `alacritty` | `~/.config/alacritty/alacritty.toml` | Alt+Shift+N / Cmd+Shift+N |
| `rio` | `~/.config/rio/config.toml` | Alt+Shift+N / Cmd+Shift+N |
| `foot` | `~/.config/foot/foot.ini` | Alt+Shift+N |
| `wt` (`windows-terminal`) | Windows Terminal `settings.json` | Alt+Shift+N |
| `tmux` | `~/.tmux.conf` (tmux 3.2+) | Alt+Shift+N o prefix, R |
| `zellij` | `~/.config/zellij/config.kdl` | Alt+Shift+N |
| `zsh` | `~/.zshrc` | Alt+Shift+N o Ctrl+X, R |
| `bash` | `~/.bashrc` | Alt+Shift+N o Ctrl+X, R |
| `fish` | `~/.config/fish/config.fish` | Alt+Shift+N o Ctrl+X, R |
| `pwsh` (`powershell`) | `$PROFILE` | Alt+Shift+N |
| `nushell` (`nu`) | `~/.config/nushell/config.nu` | Alt+Shift+N o Ctrl+O |
| `elvish` | `~/.config/elvish/rc.elv` | Alt+Shift+N o Ctrl+O |
| `xonsh` | `~/.xonshrc` | Alt+Shift+N o Ctrl+X, R |
| `clink` (`cmd`) | Carpeta de scripts de Clink (`clink info`) | Alt+Shift+N o Ctrl+X, R |

Más detalles en [Usage](usage.md#terminal-and-shell-hotkeys).

## Documentación

- [Usage](usage.md) - comandos CLI, teclas y ratón de la TUI, 17 atajos de terminal/shell y desinstalación
- [How relay works](how-relay-works.md) - paquetes de transferencia, ocultación de secretos, reubicación segura y rutas de agentes
- [Configuration](configuration.md) - `config.toml`, temas, accesibilidad, arte de tarjetas y habilidad opcional
- [Development](development.md) - pruebas, comprobación de idiomas, presupuesto de rendimiento y regeneración de demos

## Licencia

MIT o Apache-2.0.
