# WTerminal · Programas (cmd, PowerShell y Git)

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Guía de uso](../README.md) › [Configuración](README.md)

## 14. Programas (cmd, PowerShell y Git)

Desde el 22-11 Ajustes tiene la pestaña **Programas**: ajustes de los
programas que se usan en la terminal, no de la terminal. Romen: «se podrían
añadir ajustes para las aplicaciones de la terminal y no solo para la
terminal».

### 14.1 Qué hay

| Programa | Ajustes | Dónde se guarda |
|---|---|---|
| cmd | Texto del prompt (con plantillas: normal, en dos líneas, con la hora), expansión retardada de variables, extensiones de órdenes | La variable `PROMPT` del usuario y `HKCU\Software\Microsoft\Command Processor` |
| Windows PowerShell 5 y PowerShell 7 | Modo de edición (Windows, Emacs, Vi), sin órdenes repetidas en el historial, tamaño del historial, pitido, salida en UTF-8 y el perfil `.ps1` de WTerminal (`Open-WTerminal`, `Invoke-WTerminalScript`; ver «Integración con Windows: contrato para el sistema») | Un bloque marcado «WTerminal» al final de `Documentos\WindowsPowerShell\profile.ps1` o `Documentos\PowerShell\profile.ps1`; lo de fuera del bloque no se toca |
| Git | Nombre, correo, rama inicial, finales de línea, editor, pull con rebase, subir ramas nuevas sin más, limpiar ramas borradas, rutas largas, colores | `git config --global` |
| Git Bash | Tamaño del historial, no guardar repetidas, modo de edición (Emacs/Vi), pitido, completar sin mayúsculas | Bloque «WTerminal» en `~\.bashrc` (historial) y `~\.inputrc` (línea) |
| npm | Mensajes de financiación, auditoría al instalar, aviso de versiones nuevas, registro | `npm config --location=user` |
| pip | Aviso de versiones nuevas, tiempo de descarga, índice | `pip config --user` |
| WinGet | Barra de progreso, telemetría, instalar para el usuario o el equipo | Su `settings.json` (copia `settings.json.wterminal-bak` antes del primer cambio; se leen sus comentarios `//`) |
| Python | Modo UTF-8 (`PYTHONUTF8`), sin `__pycache__` | Variables de usuario |
| Node.js | Historial del REPL (`NODE_REPL_HISTORY_SIZE`) | Variable de usuario |
| Claude Code | Modelo, modo de permisos (sin «Omitir permisos»), firmar commits, días de conversaciones | `~\.claude\settings.json` (solo esas claves) |
| Codex | Modelo, intensidad, cuándo pide permiso, qué puede tocar (sin acceso total) | `~\.codex\config.toml` (solo esas claves de primer nivel) |

### 14.2 Por qué solo esos

Están los que **se notan dentro de WTerminal**. Los de la ventana clásica de
cmd (fuente, tamaño, colores del clic derecho › Propiedades) no: WTerminal
pinta su propia terminal y esos se ajustan en Apariencia y Terminal. Tampoco el
«AutoRun» de cmd (WTerminal abre cmd con `/d`) ni la directiva de ejecución de
PowerShell (WTerminal abre PowerShell con `-ExecutionPolicy Bypass`): solo se
notarían fuera. El prompt de cmd se respeta (WTerminal solo le añade las marcas
de orden) y WTerminal ya pone UTF-8 en cmd.

### 14.3 Seguridad y deshacer

- Cada valor se valida antes de guardarlo (opciones cerradas, números en su
  rango, sin saltos de línea; un valor no puede colar una orden en el perfil).
- Antes de cada cambio se apunta el valor anterior en
  `USER_DATA_DIR/programas/deshacer.json`; **Deshacer el último cambio**
  devuelve, programa a programa, el anterior.
- El prompt de cmd vale en las pestañas nuevas sin reiniciar: además de
  guardarse, se pone en el entorno de WTerminal, del que nacen las pestañas.
- Solo salen los programas instalados; Linux, por ahora, sin esta pestaña.
- **Valores recomendados** (`applyProgramDefaults`, encendido de fábrica,
  23-11): a cada programa instalado, también si se instala después, WTerminal
  le pone UNA vez y sin pisar lo que tuviera el usuario: Git Bash completa sin
  distinguir mayúsculas, npm sin mensajes de financiación, WinGet sin
  telemetría, Windows PowerShell 5 y PowerShell 7 con salida en UTF-8, Python
  en modo UTF-8 (`PYTHONUTF8=1`, lo que Python 3.15 trae de serie) y Git con
  rutas largas (`core.longpaths`) (`RECOMMENDED`; lo ya mirado en
  `programas/recomendados.json`). Se hace al arrancar (en segundo plano, 45 s
  después) y al abrir la pestaña. Los cuatro últimos, desde el 07-12: Romen los
  ponía a mano en su equipo. Las pestañas de WTerminal ya iban en UTF-8; lo
  del perfil es para PowerShell fuera de WTerminal. No se tocan los demás
  ajustes de Git (rebase, ramas, limpieza), que cambian cómo se trabaja, ni
  «Firmar los commits como coautor» de Claude Code: declarar que un commit lo
  hizo una IA lo decide cada usuario.
- **Salida en UTF-8 sin BOM** (07-12): el bloque del perfil ponía
  `[Text.Encoding]::UTF8`, con BOM, y Windows PowerShell 5 lo metía delante de
  lo que se pasa por tubería a otro programa. Ahora pone
  `[Text.UTF8Encoding]::new($false)`, como las pestañas de WTerminal
  (`aliases.rs`). Al arrancar, el bloque escrito por una versión anterior se
  reescribe en su sitio con las órdenes de esta, sin tocar lo de fuera ni los
  valores (`refreshed_profile`, `refresh_profile_blocks`), aunque los
  recomendados estén apagados.
- **Caché** (23-11): lo último leído se guarda en `programas/cache.json`; la
  pestaña lo enseña al momento y lo de ahora llega detrás («Comprobando los
  valores actuales…»). Los programas se leen a la vez, cada uno en su hilo, y
  tras un cambio solo se relee ese programa (antes la casilla quedaba
  deshabilitada varios segundos mientras se releían npm y pip).
- **Aspecto:** cada programa en su desplegable, con cuántos ajustes has
  cambiado; los desplegables enseñan el valor que rige (por ejemplo «master»)
  y «Lo que trae el programa» solo cuando no se sabe cuál es.

### 14.4 Lo que falta

Falta: bash y zsh dentro de WSL (sin hipervisor en la VM no se pueden probar),
Gemini y Qwen (sus ajustes cambian mucho entre versiones) y Docker. WTools y
LTools no tienen un archivo de ajustes propio: su integración está en Sistema y
sus acciones fijadas en la Biblioteca (`config/programs_more.rs`).

---

[← Las pestañas de Ajustes](las-pestanas-de-ajustes.md)
