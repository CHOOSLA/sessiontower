# Español. Las claves coinciden con en.ftl; cualquier clave ausente usa inglés.
# Los comandos, claves de configuración y nombres de archivo no se traducen.

untitled = (sin título)
diverged-marker = copias divergentes
masking-failed = No se pudieron cargar las reglas de ocultación de secretos configuradas.
search-no-match = No hay sesiones que coincidan.
resume-not-found = Ninguna sesión coincide con { $reference }.
resume-ambiguous = Varias sesiones coinciden con { $reference }. Usa una referencia más larga con el nombre del agente.
resume-diverged = Reanudación rechazada porque las copias de esta sesión han divergido.
resume-unavailable = { $agent } no está disponible. Comprueba que su comando esté instalado.
resume-io = No se pudo reanudar la sesión. { $detail }
resume-home = La carpeta original no está disponible. Reanudando desde { $folder }.
resume-copied = Se colocó una copia del historial de Claude en { $path }.
resume-updated = Se actualizó la copia anterior del historial de Claude en { $path }.

doctor-installed = instalado
doctor-unavailable = no disponible
doctor-agent = { $agent } ({ $installed }) | { $sessions } sesiones | { $warnings } avisos | { $root }
doctor-warning = Aviso de configuración | { $detail }
config-unreadable = { $path }: no se puede leer ({ $detail })
config-invalid-toml = la configuración no es TOML válido, se usan valores predeterminados: { $detail }
config-not-table = { $path }: se esperaba una tabla
config-unknown-agent = { $path }: agente desconocido
config-unknown-section = { $path }: sección desconocida
config-unknown-key = { $path }: clave desconocida o valor inválido; ignorado
config-untranslated = ui.language: no hay traducción para `{ $lang }`, se muestra inglés
config-typed-key = { $path }: `{ $key }` es un carácter de escritura; se mantiene en el filtro y se conserva `{ $default }`
config-fixed-key = { $path }: `{ $key }` está reservado para salir o navegar; se conserva `{ $default }`
config-duplicate-key = { $path }: `{ $key }` ya está asignado a { $other }; se conserva `{ $default }`
config-bad-regex = relay.extra_secret_patterns: `{ $pattern }` no es una expresión regular válida; omitido
config-relay-range = { $path }: { $value } está fuera de rango ({ $min }..{ $max }); se usa el valor predeterminado { $default }
error-session-id = El ID de sesión contiene caracteres que no usan los agentes.
error-copy-changed = El historial de Claude Code cambió durante la copia; inténtalo de nuevo.
error-copy-destination = { $path } no es un archivo regular; no se puede copiar ahí.
error-command = El comando `{ $command }` está vacío o tiene comillas sin cerrar.
error-program-missing = No se encontró { $program } en PATH.
error-batch-file = { $program } es un archivo por lotes y no recibe estos argumentos intactos. Pon use_shell = true en [launch] o apunta al .exe del agente.
doctor-color = Aviso de color | el color { $color } de { $agent } tiene contraste { $ratio }:1 frente al fondo { $background } (necesita 4.5:1); se usa el color predeterminado
doctor-paths = Caché { $cache } | Estado { $state }
doctor-launch = Último inicio | primer fotograma { $first } ms | recarga { $refresh } ms | RSS inactivo { $rss } MB
doctor-preview = Última vista previa | primera { $first } ms | historial { $bytes } bytes | caché { $cached } ms
doctor-picker = Último selector | fotograma más lento { $frame } ms

tui-no-agents = No se encontraron agentes ni sesiones. Ejecuta sessiontower doctor para revisar las rutas.
tui-no-sessions = No hay sesiones para mostrar.
tui-loading-sessions = Cargando sesiones…
tui-terminal-required = La lista de sesiones requiere una terminal interactiva. Usa sessiontower list para salida plana.
tui-error = No se pudo abrir la lista de sesiones. { $detail }
tui-refresh-failed = La actualización en segundo plano terminó antes de devolver la lista.
tui-search-title = Buscar
tui-search-placeholder = Buscar títulos, carpetas (dir:), agentes (agent:) o tus mensajes…
tui-sessions-title = Sesiones
tui-agent-all = Todo
tui-refreshing = Actualizando…
tui-warnings-badge = ! registros omitidos (doctor)
tui-scope-all = Todas las carpetas
tui-scope-here = Carpeta: { $folder }
tui-action-resume = Reanudar
tui-action-relay = Relevar
tui-action-new = Nueva
tui-action-agent = Agente
tui-action-folder = Carpeta
tui-action-preview = Vista previa
tui-action-focus = Desplazar chat
tui-action-lang = Idioma
tui-action-scroll = Desplazar
tui-action-page = Página
tui-lang-badge = ES
tui-action-back = Volver a la lista
tui-action-quit = Salir
tui-preview-focused = Vista previa [Scroll]
tui-preview-loading-full = Cargando turnos anteriores…
tui-preview-latest = Reciente
tui-preview-wheel = Rueda
tui-preview-actions = { $resume }: Reanudar en { $agent }   { $relay }: Relevar a otra IA
tui-preview-diverged = ! Copias divergentes - Reanudar desactivado, relevo { $relay } disponible
tui-preview-turns = { $count } turnos
tui-preview-clipped = … líneas anteriores omitidas (Rueda / Alt+↑ para ver más)
tui-preview-capped = … turnos anteriores omitidos - completo: sessiontower show { $ref } --transcript
tui-time-now = ahora mismo
tui-time-minutes = hace { $count } min
tui-time-hours = hace { $count } h
tui-time-days = hace { $count } d
bench-missing-open = El guion de referencia debe empezar con open.
bench-invalid = Paso de referencia inválido | { $step }
bench-with-command = El guion de referencia debe ejecutarse sin subcomando.
bench-refresh-timeout = Tiempo agotado esperando la actualización de sesiones.
bench-cached-count = Se esperaban { $expected } sesiones en caché antes de actualizar y había { $actual }.
brief-header =
    { $agent } | { $title } | { $id }
    { $cwd }
    { $first } → { $last } | { $turns } turnos de usuario
brief-unknown = —
brief-user = Usuario
brief-assistant = Asistente
brief-tool = Herramienta
brief-io = No se pudo leer la vista previa de la sesión. { $detail }
brief-title = Vista previa
brief-loading = Cargando turnos recientes…
brief-empty = No hay turnos para mostrar.
brief-unavailable = La vista previa no está disponible.
bench-preview-failed = La vista previa seleccionada no se dibujó.
bench-preview-timeout = Tiempo agotado esperando la vista previa.

# El agente destino responde en este idioma. Mantener en ≤ 500 caracteres.
relay-opening =
    { "[" }sessiontower] Continúa mi conversación de { $agent } { $identity }.
    Cárgala primero ejecutando: { $load }
    Se imprime por páginas; lee todas (cada página termina con el comando para la siguiente).
    Luego resume en pocas líneas qué se decidió y qué sigue, y continúa desde ahí.
    Si no puedes ejecutar el comando, dilo en lugar de adivinar.
relay-identity = "{ $title }" ({ $id }, carpeta: { $folder })
relay-identity-no-folder = "{ $title }" ({ $id })
relay-identity-id-only = { $id }
relay-opening-pwsh = En PowerShell, pon & antes de la ruta entre comillas.
relay-opening-bundle =
    { "[" }sessiontower] Continúa mi conversación de { $agent } { $identity }.
    Primero, lee este resumen una vez (los secretos conocidos están ocultos): { $brief }
    Solo si necesitas detalles anteriores o un turno recortado, busca o lee: { $transcript }
relay-opening-bundle-note = Instrucción del usuario: { $note }
relay-opening-bundle-note-pointer = Lee la instrucción del usuario bajo "Steering instruction" al principio de BRIEF.md.
relay-opening-bundle-closing = Luego resume en pocas líneas qué se decidió y qué sigue, y continúa desde ahí.
relay-note-truncated = Nota: la instrucción superó los 300 caracteres y se recortó en línea.
relay-staging-fallback = Aviso: el paquete preparado recurrió a alternativa ({ $reason }).
relay-rollback-partial = Advertencia: no se pudo limpiar por completo el paquete en { $path }; bórralo manualmente o ejecuta sessiontower relay --clean.
relay-clean-summary = Eliminados { $removed } paquetes, depuradas { $pruned } entradas ausentes, { $remaining } restantes, { $skipped } omitidos sin verificar.
doctor-handoff-bundles = Paquetes de traspaso: { $active } activos, { $expired } caducados eliminados, { $roots } raíces, { $skipped } omitidos sin verificar, { $backups } copias corruptas
relay-session-name = relay: { $title }
relay-unsafe-path = La ruta del programa tiene caracteres que no se pueden citar de forma segura. Pon sessiontower en PATH e inténtalo de nuevo.
relay-too-long = El mensaje de relevo supera los 1.200 caracteres. Instala sessiontower en una ruta más corta o añádelo a PATH.
relay-io = No se pudo iniciar el agente. { $detail }
new-folder-missing = La carpeta { $folder } no existe.
show-usage = Elige --brief, --transcript o --json.
transcript-io = No se pudo leer el historial de la sesión. { $detail }
transcript-page-range = La página { $page } no existe; este historial tiene { $total } páginas.
picker-relay-title = Relevar | { $title }
picker-new-title = Nueva sesión | { $folder }
picker-relay-notice = { $target } leerá esta conversación (los secretos conocidos se ocultan)
picker-new-notice = { $agent } inicia una nueva sesión en { $folder }
picker-disabled = { $agent } no está instalado, no se puede elegir.
picker-none = No hay agentes habilitados.
picker-checking = Comprobando qué agentes están instalados…
picker-checking-card = comprobando…
picker-not-installed = no instalado
picker-same-agent = nueva sesión
picker-card-relay = Relevar aquí
picker-card-new = Iniciar nueva
picker-help = 1–{ $last } Elegir | ←/→ Mover | Enter Elegir | Esc Volver
picker-pill-note = n Nota
picker-pill-slice = s Rango
picker-pill-folder = d Carpeta
picker-pill-copy = c Copiar
picker-pill-export = e Exportar
picker-copy-confirmed = Copiados { $chars } caracteres al portapapeles ({ $masked } secretos ocultos)
picker-copy-osc52 = Enviados { $chars } caracteres por OSC 52 (requiere soporte del terminal; { $masked } secretos ocultos)
picker-copy-fallback = Portapapeles no disponible; guardado en { $path }
picker-export-saved = Exportación guardada en { $path } ({ $chars } caracteres, { $masked } secretos ocultos)
picker-export-error = Error al exportar: { $detail }
picker-slice-smart = Inteligente
picker-slice-last = Últimos { $count }
picker-slice-top = Desde arriba
picker-slice-full = Completo
picker-folder-session = Sesión
picker-folder-current = Actual
picker-note-label = Nota:
picker-note-hint = Escribe instrucción, Enter guardar, Esc cancelar, Ctrl+U borrar
picker-note-limit = Límite de nota alcanzado (4.096 caracteres máx.); entrada ignorada
picker-anchor-fallback = Aviso: no se pudo identificar el turno superior; se usa el resumen inteligente.
plain-intro = sessiontower, modo lector de pantalla. Sesiones más recientes primero.
plain-matches = { $count ->
    [one] 1 sesión:
   *[other] { $count } sesiones:
}
plain-no-matches = No hay sesiones que coincidan.
plain-more = { $count } más; escribe palabras para acotar la lista.
plain-choose = Escribe un número para elegir, palabras para buscar, n para nueva sesión o q para salir:
plain-actions = Escribe r para reanudar, t para relevar a otro agente, p para vista previa, b para volver o q para salir:
plain-via-message = Coincidencia en un mensaje: { $line }
plain-relay-to = Relevar a:
plain-relay-notice = El agente que elijas leerá esta conversación (los secretos conocidos se ocultan).
plain-new-with = Nueva sesión con:
plain-agent-choose = Escribe el número de un agente o b para volver:
plain-relay-choose = Escribe el número de un agente, n para nota, s para rango, d para carpeta, c para copiar, e para exportar, o b para volver:
plain-note-prompt = Introduce la instrucción (vacío para borrar):
plain-note-saved = Nota guardada: { $note }
plain-note-cleared = Nota borrada.
plain-slice-prompt = Rango: 1 Inteligente, 2 Últimos 5, 3 Últimos 15, 4 Últimos 30, 5 Completo (b para cancelar):
plain-slice-set = Rango configurado: { $slice }
plain-folder-set = Carpeta destino: { $folder }
plain-invalid = Esa no es una opción válida.
skill-none = No hay agente para instalar la habilidad: ninguno está instalado o tiene carpeta inicial aquí.
skill-dry-run = Simulación: no se escribe nada.
skill-would-write = { $agent }: se escribiría la habilidad en { $folder }
skill-would-upgrade = { $agent }: se actualizaría la habilidad en { $folder }
skill-written = { $agent }: habilidad escrita en { $folder }
skill-upgraded = { $agent }: habilidad actualizada en { $folder }
skill-current = { $agent }: la habilidad en { $folder } está al día
skill-foreign = { $agent }: { $folder } existe y no fue escrita por sessiontower; no se modificó
skill-edited = { $agent }: { $file } en { $folder } cambió o se eliminó tras escribirlo; no se modificó
skill-io = { $agent }: no se pudo escribir la habilidad en { $folder }. { $detail }
doctor-skill-outdated = Aviso de habilidad | la habilidad de { $agent } en { $folder } es anterior a esta versión; ejecuta sessiontower skill install
skill-newer = { $agent }: la habilidad en { $folder } fue escrita por una versión más nueva; se deja intacta
skill-disabled = { $agent } está desactivado en la configuración (agents.{ $id }.enabled = false); no se escribió nada

# Ayuda de línea de comandos. Los nombres de opciones y valores (claude, shell) no se traducen.
cli-usage = Uso:
cli-commands = Comandos
cli-arguments = Argumentos
cli-options = Opciones
cli-about = Encuentra, reanuda y releva sesiones de agentes de código
cli-arg-screen-reader = Interfaz línea por línea en lugar de la lista a pantalla completa
cli-arg-lang = Idioma para esta ejecución, como en, ko, ja, zh o es (prioridad sobre ui.language)
cli-arg-after-exit = Qué queda abierto al salir el agente: shell o close (prioridad sobre launch.after_exit)
cli-arg-help = Mostrar ayuda
cli-arg-version = Mostrar versión
cli-help = Muestra este mensaje o la ayuda del comando indicado
cli-help-subcommand = Comando del que mostrar ayuda
cli-list = Sesiones más recientes primero
cli-arg-agents = Solo sesiones de este agente: claude, codex o agy; repetible
cli-arg-limit = Como máximo N sesiones
cli-arg-cwd = Solo sesiones iniciadas en esta carpeta
cli-arg-json = Imprimir JSON para otros programas
cli-search = Misma búsqueda que el filtro de la lista
cli-arg-query = Palabras a buscar en títulos, carpetas y mensajes (admite dir: y agent:)
cli-show = Ver sesión: resumen, historial por páginas o historial completo en JSON
cli-arg-reference = Sesión: agent:id como codex:019b2c4e, o prefijo único entre agentes
cli-arg-brief = Resumen breve, igual que el panel de vista previa
cli-arg-last = Últimos N turnos a incluir (resumen por defecto 8; también con --transcript)
cli-show-from-turn = Mostrar turnos conversacionales desde el turno N basado en 1 (con --transcript)
cli-arg-transcript = Historial limpio, una página cada vez
cli-arg-page = Página del historial (por defecto 1)
cli-resume = Reanudar una sesión en su agente y carpeta originales
cli-arg-print = Imprimir el comando en lugar de ejecutarlo
cli-relay = Iniciar otro agente (o nueva sesión del mismo) con esta sesión
cli-arg-to = Agente destino: claude, codex o agy
cli-relay-copy = Copiar el documento Markdown enmascarado al portapapeles (o OSC 52 en TTY SSH)
cli-relay-output = Guardar el documento Markdown enmascarado en PATH (o un archivo automático)
cli-relay-note = Instrucción opcional para incluir en el traspaso
cli-relay-last = Incluir solo los últimos N turnos de conversación
cli-relay-from-turn = Incluir turnos de conversación desde el turno N (base 1)
cli-relay-full = Incluir todos los turnos de conversación
cli-relay-cwd = Carpeta de ejecución o exportación: session, here o un PATH existente
cli-relay-no-bundle = Omitir archivos de paquete y usar el aviso basado en comandos
cli-relay-clean = Eliminar todos los paquetes de traspaso registrados y limpiar entradas ausentes
cli-relay-json = Imprimir JSON para --copy, --output, --clean o --to --print
cli-new = Iniciar una nueva sesión de un agente
cli-arg-agent = Agente: claude, codex o agy
cli-new-cwd = Carpeta de inicio (por defecto la actual)
cli-integrate = Imprimir el atajo para una terminal o shell
cli-arg-target = wezterm, tmux, zellij, ghostty, kitty, alacritty, rio, foot, wt (windows-terminal), zsh, bash, fish, pwsh (powershell), nushell (nu), elvish, xonsh o clink (cmd)
cli-skill = Habilidad complementaria opcional
cli-skill-install = Crear sessiontower/ en las carpetas de habilidades de los agentes
cli-skill-install-agents = Solo para este agente: claude, codex o agy; repetible (por defecto todos los activos)
cli-arg-dry-run = Mostrar qué se escribiría sin escribir
cli-doctor = Agentes detectados, rutas, conteos y tiempos del último inicio
