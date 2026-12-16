# `src-tauri/src/platform/first_run.rs`

[Documentación](../../../../../README.md) › [Referencia del código](../../../README.md) › `src-tauri/src/platform/first_run.rs`

**Qué es** (del [mapa del código](../../../../../arquitectura/mapa-del-codigo/README.md)): Une el instalador modular con la app: aplica una vez por usuario lo elegido en la página de componentes (`first-run.json`: PATH y menú del Explorador con `wterminal://`) y escribe para el desinstalador el informe `--wterminal-uninstall-report` (INI en UTF-16 con lo que ocupan los datos y la carpeta propia, y si esta es de WTerminal).

**Lo que dice el propio archivo:**

> Lo que conecta el instalador modular con la app (diseño del 23-10, punto 7).
>
> - **Primer arranque** ([`apply`]): la página de componentes del instalador
>   deja `first-run.json` junto al ejecutable (`hooks.nsh`) con lo elegido:
>   WTerminal en el PATH y el menú del Explorador con el protocolo
>   `wterminal://`. Cada usuario lo aplica una vez, en su primer arranque; lo
>   aplicado se apunta en sus datos (la carpeta del programa es de solo
>   lectura para él). Sin el archivo (instalación silenciosa, portable o
>   actualización) queda lo de fábrica: el PATH y los menús se añaden solos
>   (los menús, desde el 04-12; antes no).
>   Desinstalar borra el archivo (`hooks.nsh`) y lo apuntado
>   ([`forget_applied`]).
> - **Desinstalar** ([`uninstall_report`]): el desinstalador pregunta cuánto
>   ocupan los datos de la app y la carpeta propia, y si esta es de WTerminal
>   (la de fábrica o una con su marca y nada más), para ofrecer borrarla con
>   su tamaño. Nunca la raíz entera: solo las subcarpetas de lo que se
>   recupera solo o desde WTerminal ([`store_plan`]).

*Rust · 993 líneas*

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `UNINSTALL_REPORT_ARG` | constante | Argumento con el que el desinstalador pide el informe (`installer.nsi`). |
| `FIRST_RUN_FILE` | constante | Nombre del archivo que deja la página de componentes. |
| `FirstRun` | estructura | — |
| `parse_first_run` | función | — |
| `FirstRunPlan` | estructura | Qué hay que cambiar de lo elegido: `Some(valor)` se aplica y `None` se deja como está. |
| `plan` | función | La primera vez (`reapply = false`) basta con lo que no es de fábrica: quitar del PATH o los menús del Explorador (los dos se activan solos si no se dice lo contrario; los menús, desde el 04-12). Si ya se había aplicado otro `first-run.json` (reinstalación con otras casillas), se aplica en los dos sentidos: marcar el PATH tiene que volver a añadirlo aunque la vez anterior se guardara «desactivado», y desmarcar el Explorador tiene que quitar los menús. |
| `forget_applied` | función | Desinstalar olvida lo aplicado (`platform::uninstall_cleanup`): la limpieza quita el PATH y los menús, y una reinstalación con las mismas casillas escribe un `first-run.json` idéntico, que con la marca vieja ya no se aplicaba. |
| `apply` | función | Aplica `first-run.json` una vez por usuario. Se llama al arrancar, antes de `path_integration::ensure_default_enabled`, para que «sin PATH» se respete. |
| `STORE_SUBDIRS` | constante | La subcarpeta de cada categoría dentro de la raíz: la de `Category::dir` en `toolchain_store` (la prueba lo comprueba). «Borrar la carpeta propia» solo borra estas, una a una y con los mismos nombres fijos en `hooks.nsh` (`WT_DELETE_STORE_DIR`), nunca la raíz entera: lo demás se queda. |
| `StorePlan` | estructura | Lo que hace «Borrar la carpeta propia» con lo que hay en la raíz. |
| `store_plan` | función | Decide qué subcarpetas se borran. `adopted`: categorías con algo traído con «Traer lo ya instalado». `protected`: carpetas que no se pueden llevar por delante aunque caigan dentro de una subcarpeta que se borra (la de cada categoría que se conserva, que puede ser otra, y la de Proyectos de Ajustes). Las carpetas propias de cada categoría fuera de la raíz (`toolchainStoreCategoryDirs`) nunca se borran: las eligió el usuario, no llevan marca y pueden ser una carpeta de siempre (`~\.cache`). |
| `measure_plan` | función | Mide lo que se borra (`plan.bytes`). Aparte de [`store_plan`] y solo si se ofrece la casilla: en una carpeta propia grande (185 GB en la VM, con imágenes de Docker y discos de WSL) medir tardaba minutos, y el desinstalador no enseñaba nada mientras tanto. |
| `data_keep` | función | La subcarpeta de `%LOCALAPPDATA%\WTerminal` (`local`) que «Borrar los datos» tiene que respetar porque es la carpeta propia o la contiene: su primer componente bajo `local`. `*` si la carpeta propia es la propia `local` (entonces no se toca nada de ella) y vacío si está fuera. |
| `StoreReport` | estructura | Lo que el informe dice de la carpeta propia. |
| `report_text` | función | El contenido del INI: - `[data]`: lo que ocupan ajustes, registros y datos locales sin la carpeta propia, y en `keep` la subcarpeta de `%LOCALAPPDATA%\WTerminal` que «Borrar los datos» respeta ([`data_keep`]). - `[store]`: la carpeta propia, lo que se borra de ella (`bytes`, `label`) y lo que se queda (`kept`). `deletable=1` solo si es de WTerminal ([`store_is_ours`]). - `[delete]`: `<subcarpeta>=1` para cada una que se borra; el desinstalador lo lee en la sección Uninstall. |
| `profiles_report` | función | `[profiles]`: dónde están los perfiles portables y cuántos hay (`commands::profiles_dir`). El desinstalador lo dice debajo de las casillas: se conservan siempre, porque viven en la configuración de la carpeta propia, y con ellos se recupera todo al reinstalar (17-11). |
| `store_deletions` | función | Lo que «Borrar la carpeta propia» se lleva: las subcarpetas que el informe marca como borrables (`[delete] <nombre>=1`). Con ellas decide la limpieza previa qué herramientas quitar del entorno del usuario; lo demás se queda. |
| `uninstall_report` | función | Escribe el informe en `path` en UTF-16 con BOM (lo que lee bien `ReadINIStr` con rutas que no son ASCII) y devuelve el código de salida. |
| `uninstall_report_argument` | función | `--wterminal-uninstall-report <ruta>`: la ruta que sigue al argumento. |

## Ajustes que lee

Cada uno está explicado, con su valor de fábrica, en [todos los ajustes](../../../../../uso/configuracion/todos-los-ajustes-con-su-tipo-y-su-valor-de-fabrica.md).

`toolchainStoreDir`

## Relaciones

**Usa:** [`src-tauri/src/app/commands.rs`](../app/commands.rs.md), [`src-tauri/src/config/paths.rs`](../config/paths.rs.md), [`src-tauri/src/config/preferences.rs`](../config/preferences.rs.md), [`src-tauri/src/config/store_adopt.rs`](../config/store_adopt.rs.md), [`src-tauri/src/config/toolchain_store.rs`](../config/toolchain_store.rs.md), [`src-tauri/src/projects/github.rs`](../projects/github.rs.md)

## Lo que garantizan sus pruebas

10 pruebas de Rust en este archivo (`cargo test`). Cada nombre es la regla que comprueba:

- El informe dice donde se quedan los perfiles
- El archivo del instalador se lee y dice que cambiar
- Con otra huella anterior se aplica en los dos sentidos
- La terminal predeterminada solo se enciende si se marca
- La huella cambia si cambian las elecciones
- Las subcarpetas son las de cada categoria
- El informe solo ofrece borrar una carpeta propia de wterminal
- Solo se borra lo que se recupera y nunca lo que hay que conservar
- La marca no basta en una carpeta con otras cosas ni en una raiz
- Borrar los datos respeta la carpeta propia que cuelga de ellos
