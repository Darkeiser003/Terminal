# `src-tauri/src/scripts/launch.rs`

[Documentación](../../../../../README.md) › [Referencia del código](../../../README.md) › `src-tauri/src/scripts/launch.rs`

**Qué es** (del [mapa del código](../../../../../arquitectura/mapa-del-codigo/README.md)): Planificación de comando de ejecución y elevación.

**Lo que dice el propio archivo:**

> Construye el comando que lanza un script desde el entorno activo.
>
> Port de `buildLaunchCommand`, `buildCdCommand`, `environmentKindsForScript`
> y `resolveScriptAliases` de `electron/main/scriptLauncher.js`.
>
> El comando resultante SIEMPRE se escribe en la terminal visible (igual que
> el resto de acciones de la app): nunca se ejecuta nada oculto ni con
> permisos elevados a espaldas del usuario.

*Rust · 1343 líneas*

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `LaunchContext` | estructura | Contexto de la pestaña desde la que se lanza. |
| `with_active_language` | función | Añade el idioma activo de WinSlim al comando que se escribe en la shell. El ejecutable y sus argumentos no se traducen: los scripts reciben `LTERMINAL_LANGUAGE` para que puedan escoger sus textos. |
| `build_launch_command` | función | El comando a escribir en la terminal para lanzar `script` desde una shell de tipo `kind`, con la opción de pedir elevación a administrador. |
| `build_cd_command` | función | Cambia la pestaña activa a una carpeta. La ruta se traduce con las mismas reglas que los scripts (WSL, Git Bash y Docker). |
| `environment_kinds_for_script` | función | Con qué shells conviene abrir (o reutilizar una pestaña) para ejecutar este script. Los runtimes como Python/Node se quedan en la terminal actual: no son shells interactivas de la app. |
| `resolve_script_aliases` | función | Agrupa los scripts por su nombre de alias (nombre de archivo sin ruta ni extensión, saneado a caracteres válidos) y resuelve las colisiones prefiriendo el tipo nativo de `kind`. |

## Relaciones

**Usa:** [`src-tauri/src/config/i18n.rs`](../config/i18n.rs.md), [`src-tauri/src/environments/mod.rs`](../environments/mod.rs.md), [`src-tauri/src/platform/mod.rs`](../platform/mod.rs.md), [`src-tauri/src/platform/traits.rs`](../platform/traits.rs.md), [`src-tauri/src/scripts/types.rs`](types.rs.md), [`src-tauri/src/terminal/shell_paths.rs`](../terminal/shell_paths.rs.md)

## Lo que garantizan sus pruebas

43 pruebas de Rust en este archivo (`cargo test`). Cada nombre es la regla que comprueba:

- En lterminal los scripts de windows van por wine
- En winslim los scripts de windows van con lo del sistema
- En lterminal pwsh usa los binarios de linux
- En winslim git bash usa el python de windows
- Cada familia entrecomilla a su manera
- Un ps1 se lanza saltandose la politica de ejecucion
- Como administrador se usa start process con runas
- Desde cmd la elevacion se envuelve en un command
- Un bat usa call en cmd y el operador de llamada en powershell
- Desde una shell unix un bat se delega a cmd exe
- Dentro de wsl los binarios de windows llevan exe
- Un sh se lanza con bash
- Como administrador se usa sudo
- Como administrador en fish se usa sudo
- Un sh desde bash y desde fish usa bash
- En ruta unix no hay exe de windows
- Un sh usa el interprete de su shebang
- Un interprete desconocido cae a bash
- Desde cmd un sh se delega al interprete con ruta msys
- En unix la elevacion es sudo
- Python es python3 en wsl y python en git bash
- El idioma se expone a los scripts sin traducir el comando
- El identificador de idioma no permite inyeccion de shell
- Los argumentos se anexan tal cual
- En argumentlist cada argumento va por separado
- En un contenedor no se lanzan scripts de windows
- En un contenedor la ruta se traduce a la carpeta montada
- Una ruta fuera de la carpeta montada no se traduce
- Un appimage se hace ejecutable antes de lanzarlo
- Un appimage no se ofrece en una shell del propio windows
- Un exe no se ofrece dentro de un contenedor
- Un recurso no tiene comando de lanzamiento
- Cd sobre un archivo va a su carpeta
- Cd sobre una carpeta no sube un nivel
- Cada shell tiene su forma de cambiar de carpeta
- El nombre del alias se sanea
- Ante una colision gana el tipo nativo de la shell
- Cmd y powershell tratan los aliases sin distinguir mayusculas
- Bash y fish conservan aliases con mayusculas distintas
- Sin colision cada script conserva su nombre
- Cada script prefiere las shells que lo entienden
- Un sh prefiere su interprete y luego los compatibles
- La categoria del script viaja al frontend
