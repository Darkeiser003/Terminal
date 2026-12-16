# WTerminal · Flujo: ejecutar un script de la Biblioteca

[WTerminal](../../README.md) › [Documentación](../README.md) › [Flujos](README.md) › Ejecutar un script

> De pulsar «Ejecutar» en un script de la Biblioteca a verlo correr en la shell
> adecuada.

## Lo que ve el usuario

1. Abre la Biblioteca (`:panel scripts`), busca el script y pulsa
   «Ejecutar» (con argumentos si quiere, o como administrador).
2. Si es un `.ps1` y la pestaña activa es cmd, el script **no** se escribe en
   cmd: se usa una pestaña de PowerShell (o se abre una).
3. El script corre a la vista, en su carpeta.

## La cadena, paso a paso

| # | Dónde | Qué pasa |
|---|---|---|
| 1 | [`ScriptsPanel.svelte`](../referencia/codigo/src/components/ScriptsPanel.svelte.md) | La lista sale del último escaneo (`scripts_list`, o `scripts_list_here` para «Ruta actual»): solo lo que el backend encontró en las carpetas permitidas, con sus filtros y profundidad. |
| 2 | `api.ts` › `runScript` → [`panel_commands.rs`](../referencia/codigo/src-tauri/src/app/panel_commands.rs.md) › `scripts_run` | **La ruta tiene que estar en la lista blanca del último escaneo** (`visible_item`): una ruta que no enseñó el panel se rechaza. Es la regla de todo el módulo: la ventana nunca manda una ruta que el backend no le haya dado antes. |
| 3 | `scripts_run` | Decide la shell: un REPL no puede lanzarlo; el tipo de script pide una familia ([`scripts`](../referencia/codigo/src-tauri/src/scripts/launch.rs.md) › `environment_kinds_for_script`: PowerShell para `.ps1`, cmd para `.bat`/`.cmd`, una shell POSIX para `.sh`, prefiriendo WSL a Git Bash si la hay). Si la pestaña no la habla, busca otra que sí o crea una (`create_tab`). |
| 4 | [`scripts/launch.rs`](../referencia/codigo/src-tauri/src/scripts/launch.rs.md) | Construye la orden: el intérprete, la ruta citada para esa shell y los argumentos; con «como administrador», envuelta con gsudo. Para extensiones propias, la plantilla de `scriptRunCommands` (`mysh=mysh {file}`). |
| 5 | [`tabs.rs`](../referencia/codigo/src-tauri/src/terminal/tabs.rs.md) | La escribe en la pestaña elegida, a la vista, y la activa. Los scripts reciben `LTERMINAL_LANGUAGE` con el idioma de la interfaz para elegir sus textos. |

## Qué lo prueba

- Rust: las de `scripts/` (tipos reconocidos, la orden de cada intérprete, citado de rutas con espacios y comillas, el escáner con sus topes).
- E2E: `components-library-at-once` (varios scripts de la Biblioteca seguidos) y `full`.

## Para profundizar

- [Biblioteca de scripts](../uso/biblioteca/README.md) y [dónde se ejecuta un script](../uso/biblioteca/donde-se-ejecuta-un-script.md)
- «Ejecutar en WTerminal» desde el Explorador usa la misma regla: [abrir desde fuera](abrir-desde-fuera.md)
