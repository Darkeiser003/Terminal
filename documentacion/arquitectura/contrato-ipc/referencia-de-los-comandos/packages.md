# WTerminal · `packages` (12)

[WTerminal](../../../../README.md) › [Documentación](../../../README.md) › [Arquitectura](../../README.md) › [Contrato IPC](../README.md) › [Referencia de los comandos IPC](README.md)

## `packages` (12)

| Comando | Archivo | Parámetros | Devuelve | En `api.ts` | Qué hace |
|---|---|---|---|---|---|
| `install_list` | `packages/commands.rs` | — | `InstallList` | `listInstallActions` | compatibilidad histórica para el frontend. |
| `install_catalog` | `packages/commands.rs` | — | `InstallList` | `loadInstallCatalog` | Catálogo navegable sin sondas. |
| `install_check` | `packages/commands.rs` | `action_id: String` | `InstallList` | `checkInstallAction` | Comprueba solamente la herramienta que acaba de abrirse. |
| `install_detection_stage` | `packages/commands.rs` | — | `Option<String>` | `installDetectionStage` | La fase de la detección de Dependencias en curso, como clave de traducción. |
| `install_refresh` | `packages/commands.rs` | — | `InstallList` | `refreshInstallActions` | vuelve a detectarlo todo y devuelve la lista al día. |
| `install_run` | `packages/commands.rs` | `tab_id: String`<br>`action_id: String` | `InstallRunResult` | `runInstallAction` | Escribe la acción en la terminal. |
| `install_queue_run` | `packages/install_queue.rs` | `tab_id: Option<String>`<br>`action_id: String` | `InstallRunResult` | `runQueuedInstall` | Lanza un elemento de la cola en su pestaña reservada, o en una nueva; dice si ya estaba o si espera a que Windows reinicie. |
| `install_queue_cut` | `packages/install_queue.rs` | `tab_id: String` | `()` | `cutInstallQueue` | «Saltar este» cuando Ctrl+C no basta: termina lo que corre en la pestaña y deja viva su shell. |
| `install_queue_release` | `packages/install_queue.rs` | `tab_id: String` | `()` | `releaseInstallQueue` | La cola ha acabado: en su pestaña ya se puede escribir. |
| `install_queue_keep_open` | `packages/install_queue.rs` | — | `()` | `keepInstallQueueOpen` | El usuario prefiere no cerrar a medias: la próxima vez se vuelve a preguntar. |
| `ltools_actions_list` | `packages/ltools.rs` | `language: Option<String>` | `LToolsActionList` | `listLToolsActions` | Lee el catálogo ltools-actions-v1 del CLI instalado, sin instalar ni ejecutar nada. |
| `ltools_action_run` | `packages/ltools.rs` | `tab_id: String`<br>`action_id: String` | `LToolsRunResult` | `runLToolsAction` | Revalida el catálogo y escribe la acción elegida en una shell visible. |

---

[← `environments` (21)](environments.md) · [`platform` (17) →](platform.md)
