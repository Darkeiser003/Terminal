# `src-tauri/src/platform/windows_shell_extras.rs`

[Documentación](../../../../../README.md) › [Referencia del código](../../../README.md) › `src-tauri/src/platform/windows_shell_extras.rs`

**Qué es** (del [mapa del código](../../../../../arquitectura/mapa-del-codigo/README.md)): Lo que completa la integración con el Explorador (11-12): verbos `WTerminal.Run` («Ejecutar en WTerminal») y `WTerminal.Open` («Abrir con WTerminal») en `SystemFileAssociations\.<ext>` para `.bat`, `.cmd`, `.ps1`, `.py`, `.sh` y `.mysh`, el doble clic (verbo predeterminado del ProgID, con lo anterior guardado para devolverlo, y la elección de «Abrir con» con su hash donde no había ninguna, 15-12), `WTerminal.Admin` con escudo en carpetas, el acceso «Terminal (WTerminal)» del menú Inicio y `terminal.exe` en App Paths, y la lectura de `HKCU\Console\%%Startup` (terminal predeterminada). Todo por usuario y cada cosa por separado; `ensure_defaults_once` y `uninstall_cleanup`.

**Lo que dice el propio archivo:**

> Lo que completa la integración con el Explorador (11-12, Romen): abrir
> aquí como administrador, que «terminal» en el buscador de Windows abra
> WTerminal, las asociaciones de scripts (.bat, .cmd, .ps1, .py, .sh, .mysh)
> y el estado de la terminal predeterminada de Windows.
>
> Todo es por usuario (HKCU y el menú Inicio del usuario) y cada cosa se
> enciende y se apaga por separado (Ajustes › General › Integración de
> Windows, o `wterminal integration set <elemento> on|off`). El estado es
> lo que hay en el registro: lo que se ve en Ajustes es lo que Windows usa.
>
> - **Ejecutar en WTerminal** (`WTerminal.Run`) y **Abrir con WTerminal**
>   (`WTerminal.Open`): verbos de `SystemFileAssociations\.<ext>`, que se
>   añaden al menú del archivo sin cambiar con qué se abre al hacer doble
>   clic. Ejecutar no es editar: cada verbo va por separado.
> - **Doble clic ejecuta en WTerminal**: el verbo predeterminado del tipo de
>   archivo (su ProgID) pasa a ser `WTerminal.Run`; al apagarlo vuelve el
>   que había. Si nadie eligió en «Abrir con › Siempre» (UserChoice), se
>   escribe esa elección con el tipo de archivo de la extensión (15-12): si
>   no, con otras apps en `OpenWithProgids` (VS Code, Cursor, Zed…)
>   Windows pregunta con qué abrirlo y no hace caso del verbo. Si el
>   usuario eligió una app suelta (`Applications\…`), se respeta y se dice.
> - **Abrir aquí como administrador** (`WTerminal.Admin`): carpetas y
>   fondo de carpeta, con el escudo; siempre pasa por el UAC.
> - **«terminal» en el buscador**: un acceso directo «WTerminal»
>   en el menú Inicio del usuario y `terminal.exe` en App Paths (Win+R).
> - **Terminal predeterminada**: solo se lee (`HKCU\Console\%%Startup`). El
>   traspaso lo conecta la parte del sistema (`terminal/handoff.rs`).

*Rust · 1074 líneas*

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `SCRIPT_EXTENSIONS` | constante | Las extensiones de script que WTerminal sabe asociar. |
| `DEFAULT_ON` | constante | Las que se encienden de fábrica, con los dos verbos del menú y el doble clic (13-12, Romen: «habilitar el doble clic para los scripts… ¿por qué no lo ponemos de fábrica?»). `.mysh` también: su orden de ejecutar es `scriptRunCommands` (`mysh {file}`), y mientras no exista el intérprete la pestaña lo dice. |
| `VERB_RUN` | constante | Los verbos que registra WTerminal. |
| `VERB_OPEN` | constante | — |
| `VERB_ADMIN` | constante | — |
| `SEARCH_SHORTCUT` | constante | El nombre del acceso directo que encuentra el buscador: solo el nombre del programa (13-12, Romen: «que salga WTerminal, no Terminal, no paréntesis»). |
| `LEGACY_SEARCH_SHORTCUTS` | constante | Los nombres que tuvo antes: se borran al ponerlo con el nombre nuevo. |
| `SEARCH_APP_PATH` | constante | — |
| `DELEGATION_LET_WINDOWS_DECIDE` | constante | Los CLSID que se conocen de `HKCU\Console\%%Startup`, comprobados en el código de Windows Terminal (`src/propslib/DelegationConfig.hpp` y su `Package.appxmanifest`). Cualquier otro sale como `other`. |
| `DELEGATION_CONHOST` | constante | — |
| `DELEGATION_WT_CONSOLE` | constante | — |
| `DELEGATION_WT_TERMINAL` | constante | — |
| `DELEGATION_WT_DEV_CONSOLE` | constante | Los de la build de desarrollo de Windows Terminal (`DelegationConfig.hpp`). |
| `DELEGATION_WT_DEV_TERMINAL` | constante | — |
| `HANDOFF_KEY` | constante | El contrato con la parte del sistema (WinSlim), 13-12: cuando registra su servidor COM de `ITerminalHandoff`, escribe aquí su CLSID. Solo entonces Ajustes enseña la terminal predeterminada (Romen: «no podemos incluir funciones que funcionaran en una pequeña parte de los equipos solo»); sin él, solo la orden `:default-terminal`. |
| `HANDOFF_CLSID_VALUE` | constante | — |
| `normalize_clsid` | función | Un CLSID con llaves (`{8-4-4-4-12}` hexadecimal), en mayúsculas; si no lo es, `None`. Lo que escribe otro programa nunca se usa sin pasar por aquí. |
| `classify_delegation_with_own` | función | Como `classify_delegation`, y `wterminal` si `DelegationTerminal` es el CLSID que registró la parte del sistema. |
| `ScriptAssociation` | estructura | Una extensión de script y lo que tiene puesto. |
| `DefaultTerminalStatus` | estructura | La terminal predeterminada de Windows, tal como está. |
| `ShellExtrasStatus` | estructura | — |
| `command_points_to` | función | Si la orden de un verbo (o el valor de App Paths) lanza `exe`: su primer argumento, con o sin comillas, es esa ruta (sin distinguir mayúsculas). Al desinstalar una copia sirve para quitar lo que escribió ella aunque App Paths sea de otra (15-12: el portable de `release\` tenía App Paths y el desinstalador de la instalada dejaba sus verbos apuntando a nada). |
| `verb_key` | función | La clave del verbo de una extensión en `SystemFileAssociations`. |
| `admin_keys` | función | Las claves del verbo de administrador (carpeta y fondo de carpeta). |
| `verb_command` | función | La orden de cada verbo, con el contrato público. |
| `own_prog_id` | función | El ProgID propio para una extensión que no tiene ninguno (`.mysh`). |
| `effective_prog_id` | función | Qué ProgID cambiar para el doble clic: el de UserChoice si el usuario eligió uno normal, el de la extensión si no. `None` si una elección de «Abrir con» lo impide (una aplicación suelta). |
| `classify_delegation` | función | Lo que hay en `%%Startup`, con nombre. |
| `parse_association_item` | función | `assoc.<ext>.<run\|open\|default>`, o `None`. |
| `status` | función | — |
| `admin_menu_registered` | función | — |
| `set_admin_menu` | función | — |
| `search_registered` | función | — |
| `set_search` | función | — |
| `associations` | función | — |
| `set_association` | función | — |
| `default_terminal` | función | — |
| `status` | función | — |
| `ensure_defaults_once` | función | Una vez por usuario, con los demás menús de fábrica: abrir como administrador, el buscador y los verbos de los scripts de [`DEFAULT_ON`]. Si los menús se apagaron, nada. |
| `uninstall_cleanup_pointing_to` | función | Desinstalación cuando App Paths es de otra copia que sigue existiendo: lo de esa copia se queda, pero lo que apunta a `exe` (lo escribió la copia que se va) se quita, y su doble clic se devuelve. El acceso del buscador del menú del usuario solo lo crea una copia sin acceso para todos (un portable), así que se deja. |
| `uninstall_cleanup` | función | Desinstalación: quita todo lo de este módulo y devuelve los doble clic que se cambiaron. |

## Relaciones

**Usa:** [`src-tauri/src/app/open_contract.rs`](../app/open_contract.rs.md), [`src-tauri/src/config/i18n.rs`](../config/i18n.rs.md), [`src-tauri/src/platform/mod.rs`](mod.rs.md), [`src-tauri/src/platform/user_choice_hash.rs`](user_choice_hash.rs.md)

**Lo usan:** [`src-tauri/src/platform/default_terminal.rs`](default_terminal.rs.md)

## Lo que garantizan sus pruebas

7 pruebas de Rust en este archivo (`cargo test`). Cada nombre es la regla que comprueba:

- Cada verbo tiene su clave y su orden del contrato
- De fabrica todas las extensiones con doble clic y nombres sin parentesis
- El doble clic se cambia en el tipo de archivo que manda
- La terminal predeterminada se reconoce por sus clsid
- La terminal de la parte del sistema solo cuenta con un clsid valido
- Al desinstalar se reconoce lo que apunta a esta copia
- Los elementos de asociacion se leen y se validan
