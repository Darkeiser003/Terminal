# `src-tauri/src/platform/windows/path.rs`

[Documentación](../../../../../../README.md) › [Referencia del código](../../../../README.md) › `src-tauri/src/platform/windows/path.rs`

**Qué es** (del [mapa del código](../../../../../../arquitectura/mapa-del-codigo/README.md)): Rutas y localización de herramientas en Windows. Al releer el PATH del registro, una `%VAR%` que no está en el entorno del proceso se toma del registro (usuario y luego equipo, `lookup_env`), como hace Windows con los procesos nuevos: el instalador de Haxe pone `%HAXEPATH%` en el PATH de máquina y crea `HAXEPATH` con la app abierta, y la entrada quedaba literal (28-11, VM nueva).

*Rust · 243 líneas*

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `find_executable` | función | — |

## Lo que garantizan sus pruebas

5 pruebas de Rust en este archivo (`cargo test`). Cada nombre es la regla que comprueba:

- Busca en el path sin lanzar where
- Rechaza nombres con saltos de linea
- Conserva variables desconocidas
- Un porcentaje suelto no rompe la expansion
- Una variable del registro entra en el path aunque el proceso no la tenga
