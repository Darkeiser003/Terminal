# `src-tauri/src/config/programs_more.rs`

[Documentación](../../../../../README.md) › [Referencia del código](../../../README.md) › `src-tauri/src/config/programs_more.rs`

**Qué es** (del [mapa del código](../../../../../arquitectura/mapa-del-codigo/README.md)): Más programas de esa pestaña: Git Bash (`.bashrc`/`.inputrc`), npm, pip, WinGet (`settings.json` con copia), Python y Node (variables de usuario), Claude Code (`settings.json`) y Codex (`config.toml`), cada uno solo con sus claves.

**Lo que dice el propio archivo:**

> Más programas para la pestaña Programas (22-11, Romen: «todas las
> posibles… git, sesiones de las IA, herramientas, tools»): Git Bash, npm,
> pip, WinGet, Python, Node, Claude Code y Codex. Igual que en
> `programs.rs`, cada valor se guarda donde lo lee el propio programa.
>
> WTools/LTools no tienen un archivo de ajustes propio: su integración está
> en Ajustes › Sistema y sus acciones fijadas en la Biblioteca.

*Rust · 836 líneas*

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `sections_template` | función | Las secciones nuevas, sin valores. |
| `number_range` | función | Rango de los ajustes numéricos de estas secciones. |
| `BLOCK_START` | constante | — |
| `BLOCK_END` | constante | — |
| `block_values` | función | Valores guardados en un bloque marcado: `# wt:<id>=<valor>`. |
| `with_block` | función | El texto con el bloque puesto al día; lo de fuera no se toca y, sin valores, el bloque desaparece. `render` da la línea de cada ajuste. |
| `gitbash_line` | función | — |
| `json_get` | función | Lee `a.b.c` de un JSON (cadena, número o booleano, como texto). |
| `json_set` | función | Pone o quita `a.b.c`, sin tocar el resto. `typed` decide el tipo JSON. |
| `strip_line_comments` | función | Quita los comentarios de línea `//` fuera de cadenas (el settings.json de WinGet los lleva) para poder leerlo como JSON. |
| `toml_get` | función | Valor de una clave de primer nivel (antes de la primera tabla `[x]`). |
| `toml_set` | función | Pone o quita una clave de primer nivel, sin tocar tablas ni comentarios. |
| `available` | función | — |
| `read` | función | — |
| `write` | función | — |
| `user_env_set` | función | — |
| `user_env_set` | función | — |

## Relaciones

**Usa:** [`src-tauri/src/infrastructure/path_env.rs`](../infrastructure/path_env.rs.md), [`src-tauri/src/infrastructure/process.rs`](../infrastructure/process.rs.md), [`src-tauri/src/platform/path_integration.rs`](../platform/path_integration.rs.md)

## Lo que garantizan sus pruebas

4 pruebas de Rust en este archivo (`cargo test`). Cada nombre es la regla que comprueba:

- El bloque de git bash no toca lo demas
- El json cambia solo su clave
- El settings de winget se lee con sus comentarios
- El toml de codex cambia solo su clave
