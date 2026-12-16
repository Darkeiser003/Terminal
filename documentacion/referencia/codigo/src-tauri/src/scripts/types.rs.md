# `src-tauri/src/scripts/types.rs`

[Documentación](../../../../../README.md) › [Referencia del código](../../../README.md) › `src-tauri/src/scripts/types.rs`

**Qué es** (del [mapa del código](../../../../../arquitectura/mapa-del-codigo/README.md)): Tipos de scripts, filtros y contexto de ejecución.

**Lo que dice el propio archivo:**

> Qué clases de archivo reconoce el lanzador y cómo se agrupan en el panel.
>
> Port de las tablas de la cabecera de `electron/main/scriptLauncher.js`.

*Rust · 540 líneas*

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `ScriptType` | enumeración | Cómo se ejecuta (o se abre) un archivo. No es lo mismo que su extensión: un archivo sin extensión con shebang `#!/bin/bash` es `Shell`. |
| `FileCategory` | enumeración | El grupo con el que el panel filtra. Varios tipos comparten categoría: Ruby, PHP, Perl, Lua y R caben todos en "otros scripts". |
| `FileCategory::id` | función | — |
| `FileCategory::from_id` | función | — |
| `FileFilter` | estructura | — |
| `FILE_FILTERS` | estática | — |
| `filters_for_platform` | función | Orden y valor de fábrica son parte de la experiencia de cada plataforma, no del formato de los archivos. Linux enseña primero sus herramientas nativas; Windows conserva las suyas al inicio. Mantener aquí una única tabla evita duplicar extensiones, lanzadores o validadores. |
| `file_filters` | función | — |
| `all_categories` | función | — |
| `default_categories_for` | función | — |
| `default_categories` | función | — |
| `default_here_categories` | función | — |
| `normalize_categories` | función | Convierte lo que mande el frontend en una lista de categorías válidas. Una entrada que no sea una lista cae a las de fábrica; dentro de una lista, los identificadores desconocidos se descartan sin más. |
| `SCRIPT_TYPES` | estática | Extensión -> tipo declarado. Es el primer criterio; el shebang solo manda cuando la extensión no dice nada. |
| `EXT_INTERPRETERS` | estática | Extensión -> intérprete por defecto, cuando el archivo no trae shebang. |
| `script_type_for_ext` | función | — |
| `interpreter_for_ext` | función | — |
| `ScriptType::category` | función | — |
| `ScriptType::instruction` | función | Qué se le dice al usuario sobre cómo se va a lanzar. |
| `ScriptType::runnable` | función | Se lanza escribiendo un comando en la terminal. |
| `ScriptType::openable` | función | Se abre con la aplicación que el sistema tenga asociada. |
| `RESOURCE_TYPES` | estática | Archivos que no son scripts pero que el panel puede ofrecer: programas y contenido que el sistema sabe abrir. |
| `resource_type_for_ext` | función | — |

## Relaciones

**Usa:** [`src-tauri/src/platform/mod.rs`](../platform/mod.rs.md), [`src-tauri/src/platform/traits.rs`](../platform/traits.rs.md)

**Lo usan:** [`src-tauri/src/scripts/launch.rs`](launch.rs.md), [`src-tauri/src/scripts/pins.rs`](pins.rs.md), [`src-tauri/src/scripts/scan.rs`](scan.rs.md), [`src-tauri/src/terminal/tabs.rs`](../terminal/tabs.rs.md)

## Lo que garantizan sus pruebas

9 pruebas de Rust en este archivo (`cargo test`). Cada nombre es la regla que comprueba:

- Cada extension conocida tiene su tipo
- Los lenguajes menos comunes comparten categoria
- Lo que se abre no se ejecuta y al reves
- Los recursos se reconocen por extension
- De fabrica se ofrecen los scripts y no los recursos
- Cada plataforma ordena primero sus herramientas
- Una categoria desconocida se descarta sin tirar las demas
- Sin lista se usan las de fabrica
- Los identificadores viajan como en la version electron
