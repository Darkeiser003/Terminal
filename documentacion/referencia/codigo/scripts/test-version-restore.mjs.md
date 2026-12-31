# `scripts/test-version-restore.mjs`

[Documentación](../../../README.md) › [Referencia del código](../README.md) › `scripts/test-version-restore.mjs`

**Qué es** (del [mapa del código](../../../arquitectura/mapa-del-codigo/README.md)): Restauración de metadatos de versión, también con `package.json` abierto por otro programa.

*JavaScript (Node) · 208 líneas · lo ejecuta `npm run test:version-restore`*

## Funciones

| Nombre | Tipo | Qué hace |
|---|---|---|
| `snapshot` | función | — |
| `run` | función | — |
| `runMissingBackup` | función | — |
| `holdOpen` | función | Otro programa que, en cuanto el archivo contiene `needle`, lo abre como un antivirus (proyectado en memoria): Windows niega la escritura mientras tanto. |
| `writeWhileOpen` | función | Lo que se escribe mientras otro programa tiene abierto el archivo. |

## Relaciones

**Usa:** [`scripts/lib/write-source.mjs`](lib/write-source.mjs.md)
