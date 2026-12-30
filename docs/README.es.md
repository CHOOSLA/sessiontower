<div align="center">

<img src="logo.svg" width="168" alt="Logo de sessiontower">

<h1>sessiontower</h1>

**Encuentra cualquier sesión local de programación con IA, retómala al instante o pásala directamente a otro agente con su contexto.**

[![CI](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml/badge.svg?style=flat-square)](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml)
![MSRV 1.89+](https://img.shields.io/badge/MSRV-1.89%2B-e0af68?style=flat-square)
![Platform](https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-7aa2f7?style=flat-square)
![License MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-9ece6a?style=flat-square)

[English](../README.md) | [한국어](README.ko.md) | [日本語](README.ja.md) | [简体中文](README.zh-CN.md) | **Español**

[Qué hace](#qué-hace) | [Instalar](#instalar) | [Inicio rápido](#inicio-rápido) | [Cómo funciona el relevo](#cómo-funciona-el-relevo) | [Teclas](#teclas-y-ratón-en-la-tui) | [Atajos de terminal](#atajos-para-terminal-y-shell) | [Configuración](#configuración-y-accesibilidad)

</div>

<p align="center">
  <img src="relay-hero.png" width="900" alt="Selector de relevo de sessiontower: pulsa Tab sobre cualquier sesión local para pasar la conversación directamente a Codex, Antigravity o Claude Code en dos pulsaciones con los secretos conocidos enmascarados">
</p>

<p align="center">
  <em>Pulsa <code>Tab</code> y luego <code>1</code>..<code>3</code> para pasar cualquier sesión local directamente a Codex, Antigravity o Claude Code con secretos conocidos enmascarados.</em>
</p>

Las conversaciones de programación con IA acaban dispersas en carpetas distintas para Claude Code, Codex y Antigravity. Cuando alcanzas un límite de uso, quieres que otro modelo revise el mismo problema o no recuerdas en qué carpeta quedó un hilo, buscarlo y copiar el contexto a mano resulta pesado.

**sessiontower** reúne todas tus sesiones locales en una interfaz de terminal rápida. Pulsa `Enter` para retomar la sesión en su agente y carpeta originales, o pulsa `Tab` para relevarla a otro agente con el historial limpio adjunto. Es un único binario nativo para Windows, macOS y Linux, sin Python, Node, tmux, fzf ni procesos en segundo plano. Funciona 100% en local, sin red ni telemetría, y nunca edita ni borra tus archivos de sesión existentes.

<p align="center">
  <img src="demo.gif" width="900" alt="Recorrido interactivo con teclas en pantalla: flechas arriba/abajo para navegar sesiones, Ctrl+R y PgUp/PgDn para desplazar tablas y bloques Markdown, búsqueda con auth y Ctrl+U, Tab y flechas laterales en el selector de relevo, y Ctrl+L para cambiar entre 5 idiomas en vivo">
</p>

<p align="center">
  <em>Las teclas en pantalla muestran cada acción en vivo: <code>↓</code>/<code>↑</code> navegar | <code>Ctrl+R</code> + <code>PgUp</code>/<code>PgDn</code> desplazar Markdown | <code>auth</code> + <code>Ctrl+U</code> buscar | <code>Tab</code> + <code>→</code>/<code>←</code> relevar | <code>Ctrl+L</code> 5 idiomas.</em>
</p>

## Qué hace

- **Releva una sesión de un agente a otro (`Tab`).** Pasa una conversación cerrada o activa de Claude Code, Codex o Antigravity a otro agente (o a una nueva sesión del mismo agente) con dos pulsaciones: `Tab` y el número de tarjeta (`1`..`3`). La sesión original queda intacta y no hace falta instalar servidores MCP, hooks ni plugins.
- **Busca al instante por título, carpeta y tus mensajes.** Escribe en la lista para búsqueda difusa en títulos, carpetas y nombres de agente, o coincidencia por palabras en lo que escribiste. Filtra con `dir:<texto>` y `agent:<prefijo>`.
- **Lee historiales en Markdown desde el mensaje más reciente.** Las conversaciones abren en el último turno con encabezados, listas de verificación, tablas alineadas y bloques de código cerrados. Pasa el ratón por la vista previa y usa la rueda, o pulsa `Ctrl+R` para navegar con teclado.
- **Reanuda de forma segura incluso tras mover carpetas (`Enter`).** Si una carpeta de Claude Code se movió o renombró, sessiontower copia un duplicado idéntico byte a byte solo cuando el destino está vacío (o extiende una copia prefijo anterior) y rechaza sobrescribir historiales divergentes.
- **Abre con un atajo desde tu terminal o shell.** `sessiontower integrate <target>` genera fragmentos listos para WezTerm, Ghostty, kitty, Alacritty, Rio, foot, Windows Terminal, tmux, Zellij, zsh, bash, fish, PowerShell, Nushell, Elvish, xonsh y Clink.
- **5 idiomas con cambio en vivo (`Ctrl+L`).** Incluye inglés, coreano, japonés, chino simplificado y español en la TUI, la ayuda de CLI y el mensaje inicial de relevo, sin modificar `config.toml`.

## Instalar

| SO / Canal | Comando |
|------------|---------|
| macOS, Linux | `curl --proto '=https' --tlsv1.2 -LsSf https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.sh \| sh` |
| Windows (PowerShell) | `powershell -ExecutionPolicy Bypass -c "irm https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.ps1 \| iex"` |
| Homebrew | `brew install CHOOSLA/tap/sessiontower` |
| Scoop | `scoop bucket add choosla https://github.com/CHOOSLA/scoop-bucket` y luego `scoop install sessiontower` |
| winget | `winget install CHOOSLA.sessiontower` |
| Cargo | `cargo install --locked sessiontower` (o `--git https://github.com/CHOOSLA/sessiontower`) |

Los archivos para Windows x86_64, macOS (Apple Silicon e Intel) y Linux x86_64 / aarch64 (musl estático) con sumas `.sha256` están en la [página de lanzamientos](https://github.com/CHOOSLA/sessiontower/releases).

Comprueba tu instalación con:

```sh
sessiontower doctor
```

Muestra los agentes detectados, carpetas raíz, sesiones leídas, registros omitidos, rutas de caché y estado, avisos de configuración/contraste/habilidades y tiempos del último arranque de la TUI.

## Inicio rápido

```sh
sessiontower                               # abre la TUI a pantalla completa
sessiontower list --json                   # sesiones más recientes primero (esquema JSON v1)
sessiontower search "dir:api login bug"    # misma búsqueda que el filtro de la TUI
sessiontower show claude:1f3a --brief      # vista previa de los últimos turnos
sessiontower show claude:1f3a --transcript # historial por páginas usado como respaldo
sessiontower show claude:1f3a --transcript --last 5 # últimos 5 turnos (o --from-turn N)
sessiontower show claude:1f3a --json       # historial limpio completo en JSON
sessiontower resume claude:1f3a            # reanuda en el agente y carpeta originales
sessiontower relay claude:1f3a --to codex  # crea paquete de dos niveles y releva a Codex
sessiontower relay claude:1f3a --copy      # copia Markdown enmascarado (portapapeles o OSC 52)
sessiontower relay claude:1f3a --output    # guarda Markdown enmascarado sin sobrescribir
sessiontower relay claude:1f3a --to codex --note "Mantener API" --last 5 --cwd here
sessiontower relay claude:1f3a --to codex --no-bundle --print  # vista previa del modo legado
sessiontower relay --clean                 # elimina los paquetes registrados y limpia el registro
sessiontower new codex                     # inicia una sesión nueva en la carpeta actual
```

Opciones globales en cualquier comando: `--lang <tag>` (por ejemplo `en`, `ko`, `ja`, `zh`, `es`; prioridad sobre `ui.language`), `--after-exit <shell|close>` (prioridad sobre `launch.after_exit`) y `--screen-reader` (interfaz numerada línea por línea en lugar de la TUI a pantalla completa).

Las referencias (`<ref>`) aceptan `<agente>:<id-o-prefijo-único>` (como `codex:019b2c4e`) o un prefijo único entre todos los agentes. Añade `--print` a `resume`, `relay` o `new` para ver el comando sin ejecutar ningún agente.

## Cómo funciona el relevo

```text
  1. Elige una sesión           2. Pulsa Tab (opcional: n/s/d/c/e)  3. El destino lee BRIEF.md
 +---------------------+       +----------------------------------+       +---------------------------+
 | Claude / Codex /    |  -->  | 1..3 lanzar (flujo rápido de 2   |  -->  | .sessiontower/handoff/    |
 | Antigravity (local) |       | teclas), o c copiar / e exportar |       | <id>/BRIEF.md +           |
 +---------------------+       +----------------------------------+       | TRANSCRIPT.md (enmascarado)|
                                                                          +---------------------------+
```

Al relevar una sesión, sessiontower prepara un paquete de dos niveles apto para sandboxes en `.sessiontower/handoff/<bundle-id>/`: `BRIEF.md` (máximo 24.000 caracteres, lectura única), `TRANSCRIPT.md` (historial completo enmascarado para consulta puntual) y `bundle.json` (hashes de integridad). Oculta `.sessiontower/` mediante `.git/info/exclude` sin tocar `.gitignore`, aplica permisos solo para el propietario (`0700`/`0600` en Unix; herencia ACL en carpetas privadas verificadas para preservar SIDs de sandboxes en Windows, con respaldo `D:P`), expira automáticamente a las 24 h (o al ejecutar `sessiontower relay --clean`) y recurre a una carpeta temporal del usuario o al modo legado `show <ref> --transcript` (`--no-bundle`) si el proyecto es de solo lectura.

- **Controles opcionales en el selector de relevo (2 teclas por defecto).** Pulsa `Tab` y luego `1`..`3` para lanzar de inmediato, o ajusta antes con `n` (nota guía), `s` (segmento: `Smart`, `Last 5`, `Last 15`, `Last 30`, `From top`, `Full`), `d` (carpeta de sesión o actual), `c` (copiar al portapapeles o OSC 52 en TTY SSH) y `e` (exportar archivo Markdown sin sobrescribir).
- **Sin conversiones frágiles.** No escribe formatos no documentados en la carpeta de otro agente; el destino lee directamente el resumen y la transcripción enmascarada.
- **Paginación de respaldo para conversaciones largas.** Con `--no-bundle` o si falla la creación del paquete, cada página tiene como máximo 20.000 caracteres y conserva `--last`/`--from-turn` en el comando siguiente.
- **Enmascaramiento antes de truncar.** Los formatos conocidos (claves API, tokens, claves privadas, asignaciones `password=`) se sustituyen por `[secret masked]` antes de recortar títulos, huellas de herramientas, notas, resúmenes, transcripciones, portapapeles o exportaciones. Revisa conversaciones sensibles antes de relevarlas con `sessiontower relay <ref> --to <agent> --print` y `sessiontower show <ref> --transcript`, y añade patrones propios en `relay.extra_secret_patterns`. La pantalla de la TUI no enmascara texto.

## Agentes compatibles

| Agente | ID | Carpeta predeterminada | Orden de prioridad | Reanudar (`Enter`) | Relevar (`Tab`) | Ruta de habilidad opcional |
|--------|----|------------------------|--------------------|--------------------|-----------------|----------------------------|
| Claude Code | `claude` | `~/.claude` | `agents.claude.root`, `CLAUDE_CONFIG_DIR`, defecto | sí (incl. copia segura tras mover) | origen y destino | `<agent root>/skills/sessiontower/` |
| Codex CLI | `codex` | `~/.codex` | `agents.codex.root`, `CODEX_HOME`, defecto | sí | origen y destino | `<agent root>/skills/sessiontower/` |
| Antigravity CLI | `agy` | `~/.gemini/antigravity-cli` | `agents.agy.root`, defecto | sí | origen y destino | `~/.gemini/config/skills/sessiontower/` |

Desactiva cualquier agente con `enabled = false` en `[agents.<id>]`, o personaliza `resume`, `start`, `new`, `color`, `glyph`, `art` y `skills` en `config.toml`.

## Teclas y ratón en la TUI

| Entrada | Acción |
|---------|--------|
| `↑` / `↓`, `PgUp` / `PgDn`, `Home` / `End` | Mover selección (o desplazar la transcripción dentro de la vista previa) |
| Escribir / `Backspace` / `Ctrl+W` | Editar filtro (admite `dir:<texto>` y `agent:<prefijo>`) |
| `Ctrl+U` | Limpiar el filtro de búsqueda |
| `Enter` | Reanudar la sesión seleccionada en su agente y carpeta |
| `Tab` | Abrir el selector de relevo hacia otro agente |
| `Ctrl+O` | Abrir el selector para iniciar una nueva sesión aquí |
| `Ctrl+R`, `Alt+→` | Entrar / salir del foco de scroll (`Alt+↑↓` desplaza sin salir de la lista) |
| `Ctrl+A` | Cambiar pestaña de filtro por agente |
| `Ctrl+D` | Alternar entre todas las carpetas y la carpeta actual |
| `Ctrl+L` | Cambiar idioma en vivo (`en`, `ko`, `ja`, `zh`, `es`) |
| `Ctrl+T`, `Ctrl+/` | Mostrar / ocultar el panel de vista previa |
| `Esc` | Salir de vista previa, cerrar selector o salir (ignorado los primeros 400 ms al iniciar) |
| Rueda sobre vista previa | Desplazar 3 líneas sin hacer clic ni cambiar el foco |
| Rueda sobre lista / selector | Mover selección / cambiar tarjeta resaltada |
| Clic izquierdo | Seleccionar sesión, alternar pestaña/carpeta/idioma, enfocar vista previa o elegir tarjeta |

Las seis acciones principales (`resume`, `relay`, `new_session`, `folder_toggle`, `preview_toggle`, `clear_filter`) se pueden reasignar en `[keys]` dentro de `config.toml` y tienen prioridad sobre los atajos secundarios. Consulta [keys.md](../specs/001-session-relay/contracts/keys.md).

## Atajos para terminal y shell

`sessiontower integrate <target>` imprime un fragmento para abrir la lista con un atajo en la carpeta actual:

| Destino | Dónde añadirlo | Tecla por defecto |
|---------|----------------|-------------------|
| `wezterm` | `wezterm.lua` (tras crear `config`, usa `phys:N` para IME) | Alt+Shift+N (Windows/Linux) / Cmd+Shift+N (macOS) |
| `ghostty` | `~/.config/ghostty/config` (envía `\x1bN` al widget de shell; comentarios incluyen `+new-window -e` en Linux y AppleScript en macOS 1.3+) | Alt+Shift+N / Cmd+Shift+N |
| `kitty` | `~/.config/kitty/kitty.conf` | Alt+Shift+N (Linux) / Cmd+Shift+N (macOS) |
| `alacritty` | `~/.config/alacritty/alacritty.toml` | Alt+Shift+N / Cmd+Shift+N |
| `rio` | `~/.config/rio/config.toml` (envía `\x1bN` al widget de shell) | Alt+Shift+N / Cmd+Shift+N |
| `foot` | `~/.config/foot/foot.ini` (envía `\x1bN` al widget de shell) | Alt+Shift+N |
| `wt` (`windows-terminal`) | Windows Terminal `settings.json` (`actions` y `keybindings`) | Alt+Shift+N |
| `tmux` | `~/.tmux.conf` (tmux 3.2 o superior) | Alt+Shift+N o prefix, luego R |
| `zellij` | `~/.config/zellij/config.kdl` | Alt+Shift+N |
| `zsh` | `~/.zshrc` (`emacs` y `viins`) | Alt+Shift+N o Ctrl+X, luego R |
| `bash` | `~/.bashrc` (`emacs` y `vi-insert`) | Alt+Shift+N o Ctrl+X, luego R |
| `fish` | `~/.config/fish/config.fish` (Fish 3.x y 4.x, `default` y `insert`) | Alt+Shift+N o Ctrl+X, luego R |
| `pwsh` (`powershell`) | `$PROFILE` (PSReadLine; conserva `Ctrl+X` Cortar) | Alt+Shift+N |
| `nushell` (`nu`) | `~/.config/nushell/config.nu` | Alt+Shift+N o Ctrl+O |
| `elvish` | `~/.config/elvish/rc.elv` | Alt+Shift+N o Ctrl+O |
| `xonsh` | `~/.xonshrc` | Alt+Shift+N o Ctrl+X, luego R |
| `clink` (`cmd`) | Carpeta de scripts de Clink (`clink info`) | Alt+Shift+N o Ctrl+X, luego R |

Ejemplo: `sessiontower integrate zsh >> ~/.zshrc`.

Las terminales de escritorio (WezTerm, ejemplo IPC de Ghostty, kitty, Alacritty, Windows Terminal) suelen no heredar el PATH de la shell, así que sus fragmentos incrustan la ruta absoluta al ejecutar `integrate`. Ghostty, Rio y foot envían `Alt+Shift+N` (`\x1bN`) para que el widget de shell activo herede el directorio actual; en Ghostty también se incluyen ejemplos de AppleScript (macOS 1.3+) y `ghostty +new-window -e` (Linux) para abrir nuevas pestañas o ventanas incluso con un agente activo. Los paneles emergentes (tmux, Zellij) y widgets pasan `--after-exit close` para cerrarse al terminar el agente; las pestañas mantienen la shell abierta salvo que fijes `launch.after_exit = "close"`. Windows Terminal abre la pestaña en la carpeta inicial del perfil porque las acciones de teclado no ven el directorio activo.

## Habilidad opcional para agentes

`sessiontower skill install` instala una habilidad opcional `sessiontower` en la carpeta de habilidades de cada agente detectado para pedirle búsquedas sobre sesiones pasadas mediante la misma CLI `--json`. El relevo funciona sin ella.

Solo escribe en carpetas ausentes o actualiza carpetas con su archivo marcador cuando todos los archivos instalados permanecen sin cambios (si alguno fue editado, sale con código 6 sin sobrescribir). Usa `--dry-run` para previsualizar y `--agent <id>` (repetible) para limitar los agentes.

## Configuración y accesibilidad

Funciona sin archivo de configuración. Para personalizar, crea `config.toml` en:

- Linux / macOS: `$XDG_CONFIG_HOME/sessiontower/config.toml` (`~/.config/sessiontower/config.toml` por defecto; macOS también acepta `~/Library/Application Support/sessiontower/config.toml`)
- Windows: `%APPDATA%\sessiontower\config.toml`

Puedes usar `SESSIONTOWER_CONFIG` para otra ruta. Las claves base están en [config.md](../specs/001-session-relay/contracts/config.md), y los contratos de traspaso enriquecido (`[relay]`, CLI unificada, teclas y paquetes) están en [specs/002-relay-handoff/contracts/](../specs/002-relay-handoff/contracts/).

- **Opciones `[relay]`:** `stage_bundle` (`true`), `brief_turns` (`8`), `clipboard_max_chars` (`32000`), `bundle_ttl_hours` (`24`), `max_bundles` (`50`) y `extra_secret_patterns` (`[]`).

- **Idiomas:** `ui.language = "auto"` sigue el idioma del sistema y usa inglés si no hay traducción. Incluye `en`, `ko`, `ja`, `zh` y `es`.
- **Temas y contraste:** `ui.theme = "auto"` detecta automáticamente el fondo de la terminal al iniciar (OSC 11). Cada color cumple contraste WCAG 4.5:1 y `NO_COLOR` desactiva el color.
- **Lector de pantalla y movimiento:** `--screen-reader` (o `ui.screen_reader = true`, que implica `reduce_motion`) ofrece salida numerada sin pantalla alternativa; `ui.reduce_motion = true` deja el arte estático.
- **Arte de tarjetas:** Las marcas tipográficas 3D (`CLAUDE`, `CODEX`, `AGY`) se generan con la fuente de píxeles integrada. Puedes sustituirlas localmente con `agents.<id>.glyph` o `agents.<id>.art` (archivo `.frames` separado por `---` o ruta `.svg`).

## Desinstalar

Elimina el binario con tu gestor de paquetes (por ejemplo `brew uninstall sessiontower`, `scoop uninstall sessiontower`, `winget uninstall CHOOSLA.sessiontower` o `cargo uninstall sessiontower`), y borra si lo deseas las carpetas de configuración/caché/estado que muestra `sessiontower doctor` junto con `sessiontower/` en las carpetas de habilidades.

## Verificación y demo

```sh
cargo test --workspace --locked          # pruebas unitarias, insta y E2E en PTY
cargo xtask ftl-check                    # verifica los 5 archivos Fluent (en, ko, ja, zh, es)
cargo xtask budget                       # presupuesto de rendimiento y 60fps en release
cargo xtask budget --live                # ejecuta la prueba de 1.000 sesiones / 25 MiB en vivo
```

Para regenerar [relay-hero.png](relay-hero.png) y [demo.gif](demo.gif) a partir de sesiones sintéticas con [VHS](https://github.com/charmbracelet/vhs):

```sh
cargo build --release --locked -p sessiontower
cargo run -p xtask --locked -- demo
vhs docs/demo/hero.tape
vhs docs/demo/demo.tape
python docs/demo/overlay_keys.py
```

## Licencia

MIT o Apache-2.0, a tu elección. Los nombres de productos de terceros se citan únicamente para identificar CLIs locales compatibles.
