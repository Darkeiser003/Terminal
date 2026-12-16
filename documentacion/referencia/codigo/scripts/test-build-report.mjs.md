# `scripts/test-build-report.mjs`

[Documentación](../../../README.md) › [Referencia del código](../README.md) › `scripts/test-build-report.mjs`

**Qué es** (del [mapa del código](../../../arquitectura/mapa-del-codigo/README.md)): Firma del informe (autor y coautores), cuál es la publicación más reciente de GitHub y qué se lee del diff: funciones, pruebas, escenarios, contratos, ajustes, acciones, textos y apartados del README.

**Lo que dice el propio archivo:**

> Prueba del informe de la versión sin una build ni conexión: la firma (autor
> y coautores), cuál es la publicación más reciente de GitHub y qué se lee del
> diff (funciones, pruebas, escenarios, contratos, ajustes, acciones, textos
> y apartados del README). 08-12: el informe compara con lo publicado en
> GitHub, no con otras builds, y lo firma el desarrollador.

*JavaScript (Node) · 227 líneas · lo ejecuta `npm run test:build-report`*

## Relaciones

**Usa:** [`scripts/build-report.mjs`](build-report.mjs.md), [`scripts/lib/release-coverage.mjs`](lib/release-coverage.mjs.md), [`scripts/lib/zip-entry.mjs`](lib/zip-entry.mjs.md), [`scripts/release-changes.mjs`](release-changes.mjs.md), [`scripts/report-content.mjs`](report-content.mjs.md), [`scripts/verify-mermaid.mjs`](verify-mermaid.mjs.md)
