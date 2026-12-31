# `scripts/lib/check-count.mjs`

[Documentación](../../../../README.md) › [Referencia del código](../../README.md) › `scripts/lib/check-count.mjs`

**Qué es** (del [mapa del código](../../../../arquitectura/mapa-del-codigo/README.md)): La línea `Comprobaciones: N` con la que cada script dice cuántas ha pasado, para el total del informe. `package-scripts.mjs` lo carga en los que prueban con `assert` y las cuenta solo.

*JavaScript (Node) · 63 líneas*

## Funciones

| Nombre | Tipo | Qué hace |
|---|---|---|
| `reportChecks` | constante | Cuántas comprobaciones ha pasado un script, para el total del informe (`parseCheckLog`). Cuenta como una lo que puede fallar por separado: un enlace, un diagrama, un programa de WinGet o un `assert`. |
| `COUNT_OPTION` | constante | Lo que `package-scripts.mjs` pone en `NODE_OPTIONS` para que los scripts que prueban con `assert` digan su cuenta sin tener que llevarla. |
| `countingAssert` | función | Envuelve `assert`: cada uno que se ejecuta cuenta una vez, aunque esté en un bucle; la misma función de ayuda llamada desde dos sitios son dos. |

## Relaciones

**Lo usan:** [`scripts/generate-docs-reference.mjs`](../generate-docs-reference.mjs.md), [`scripts/package-scripts.mjs`](../package-scripts.mjs.md), [`scripts/test-build-report.mjs`](../test-build-report.mjs.md), [`scripts/verify-build-scripts.mjs`](../verify-build-scripts.mjs.md), [`scripts/verify-docs.mjs`](../verify-docs.mjs.md), [`scripts/verify-encoding.mjs`](../verify-encoding.mjs.md), [`scripts/verify-flow-documentation.mjs`](../verify-flow-documentation.mjs.md), [`scripts/verify-github-security.mjs`](../verify-github-security.mjs.md), [`scripts/verify-i18n.mjs`](../verify-i18n.mjs.md), [`scripts/verify-install-sources.mjs`](../verify-install-sources.mjs.md), [`scripts/verify-links.mjs`](../verify-links.mjs.md), [`scripts/verify-logic-surface.mjs`](../verify-logic-surface.mjs.md), [`scripts/verify-mermaid.mjs`](../verify-mermaid.mjs.md), [`scripts/verify-test-surface.mjs`](../verify-test-surface.mjs.md), [`scripts/verify-winget-catalog.mjs`](../verify-winget-catalog.mjs.md)
