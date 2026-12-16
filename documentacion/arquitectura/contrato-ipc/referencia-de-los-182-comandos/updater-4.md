# WTerminal · `updater` (4)

[WTerminal](../../../../README.md) › [Documentación](../../../README.md) › [Arquitectura](../../README.md) › [Contrato IPC](../README.md) › [Referencia de los 182 comandos](README.md)

## `updater` (4)

| Comando | Archivo | Parámetros | Devuelve | En `api.ts` | Qué hace |
|---|---|---|---|---|---|
| `update_check` | `updater/commands.rs` | — | `UpdateStatus` | `checkForUpdate` | Consulta la última release del repositorio de la app y la compara con la versión que está corriendo. |
| `update_check_on_startup` | `updater/commands.rs` | — | `UpdateStatus` | `checkForUpdateOnStartup` | Comprobación automática: las copias de desarrollo no consultan la red ni muestran un aviso que no podrían instalar. |
| `package_updates_check` | `updater/commands.rs` | — | `package_updates::PackageUpdateStatus` | `checkPackageUpdatesOnStartup` | Consulta el gestor nativo de paquetes en segundo plano. |
| `update_install` | `updater/commands.rs` | — | `UpdateResult` | `installUpdate` | Descarga la release, la deja junto a la instalación, la aplica y reinicia. |

---

[← `terminal` (4)](terminal-4.md)
