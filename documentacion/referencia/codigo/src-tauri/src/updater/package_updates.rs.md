# `src-tauri/src/updater/package_updates.rs`

[Documentación](../../../../../README.md) › [Referencia del código](../../../README.md) › `src-tauri/src/updater/package_updates.rs`

**Qué es** (del [mapa del código](../../../../../arquitectura/mapa-del-codigo/README.md)): Sondeos de actualizaciones de gestores, solo lectura.

**Lo que dice el propio archivo:**

> Detección pasiva de actualizaciones de aplicaciones administradas por el
> gestor nativo del sistema. Nunca instala ni solicita actualizar índices;
> algunos gestores pueden refrescar sus propias cachés como parte de la consulta.

*Rust · 275 líneas*

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `PackageUpdateStatus` | estructura | — |
| `host_manager` | función | Gestor nativo que la aplicación puede consultar de forma no interactiva. En Linux se reutiliza el resultado del inventario rápido; no se inicia otra detección de shells, WSL, Docker ni ADB. |
| `check` | función | Comprueba solo con el gestor ya seleccionado por el host. La salida del proceso se analiza localmente y todos los comandos tienen timeout; una fuente lenta o rota no retrasa la ventana ni bloquea su hilo principal. |

## Relaciones

**Usa:** [`src-tauri/src/infrastructure/path_env.rs`](../infrastructure/path_env.rs.md), [`src-tauri/src/infrastructure/process.rs`](../infrastructure/process.rs.md), [`src-tauri/src/platform/mod.rs`](../platform/mod.rs.md), [`src-tauri/src/platform/traits.rs`](../platform/traits.rs.md)

## Lo que garantizan sus pruebas

6 pruebas de Rust en este archivo (`cargo test`). Cada nombre es la regla que comprueba:

- Apt cuenta solo lineas de instalacion simulada
- Winget reconoce filas y no confunde el pie de tabla
- Los listados de pacman brew y apk solo avisan si hay filas
- Zypper ignora la cabecera y detecta filas de paquetes
- Dnf codifica su estado de salida de actualizaciones
- Cada sonda usa su comando de consulta permitido
