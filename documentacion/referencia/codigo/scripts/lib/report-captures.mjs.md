# `scripts/lib/report-captures.mjs`

[Documentación](../../../../README.md) › [Referencia del código](../../README.md) › `scripts/lib/report-captures.mjs`

**Qué es** (del [mapa del código](../../../../arquitectura/mapa-del-codigo/README.md)): Qué capturas de las pruebas enseña el informe en cada función y cada pestaña de Ajustes.

**Lo que dice el propio archivo:**

> Las capturas que el informe enseña en «Funciones» y «Ajustes», elegidas entre
> las que ya sacan las pruebas: «escenario/etiqueta» y lo que se ve en ella.
> Las demás siguen en su prueba, plegadas.

*JavaScript (Node) · 114 líneas*

## Funciones

| Nombre | Tipo | Qué hace |
|---|---|---|
| `REPORT_CAPTURES` | constante | — |
| `reportCaptures` | función | Las elegidas que hay en esta pasada, y en `missing` las que su prueba ya no saca. Una prueba que no se ha pasado no cuenta como falta. |

## Relaciones

**Lo usan:** [`scripts/build-report.mjs`](../build-report.mjs.md), [`scripts/test-build-report.mjs`](../test-build-report.mjs.md)
