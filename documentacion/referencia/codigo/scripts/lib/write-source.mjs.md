# `scripts/lib/write-source.mjs`

[Documentación](../../../../README.md) › [Referencia del código](../../README.md) › `scripts/lib/write-source.mjs`

**Qué es** (del [mapa del código](../../../../arquitectura/mapa-del-codigo/README.md)): Escribe un archivo del proyecto solo si cambia algo y reintenta unos segundos si un antivirus o un indexador lo tiene abierto. Lo usan el cambio de versión, los metadatos y el contenido del informe.

*JavaScript (Node) · 18 líneas*

## Funciones

| Nombre | Tipo | Qué hace |
|---|---|---|
| `writeSource` | función | Escribe un archivo del proyecto solo si cambia algo, y reintenta unos segundos si otro programa lo tiene abierto (indexador, antivirus): en Windows sale como UNKNOWN, EBUSY o EPERM y paraba la build entera. |

## Relaciones

**Lo usan:** [`scripts/build-report.mjs`](../build-report.mjs.md), [`scripts/report-fill.mjs`](../report-fill.mjs.md), [`scripts/set-package-version.mjs`](../set-package-version.mjs.md), [`scripts/sync-package-metadata.mjs`](../sync-package-metadata.mjs.md), [`scripts/test-version-restore.mjs`](../test-version-restore.mjs.md)
