# `tests/e2e/suites.mjs`

[Documentación](../../../../README.md) › [Referencia del código](../../README.md) › `tests/e2e/suites.mjs`

**Qué es** (del [mapa del código](../../../../arquitectura/mapa-del-codigo/README.md)): Catálogo único de suites E2E y niveles de validación (`-FullTests`, `-ReleaseValidation`).

**Lo que dice el propio archivo:**

> Catálogo único de las validaciones E2E estandarizadas de WTerminal.
>
> Cada suite agrupa escenarios de `tests/e2e/smoke.mjs` (seleccionados por
> sus variables E2E_*) con un tiempo límite propio. Lo usan
> `scripts/run-e2e-suite.mjs`, el build de Windows (`-FullTests`,
> `-ReleaseValidation`) y la documentación: añadir aquí un escenario lo
> incorpora a todos ellos a la vez.

*JavaScript (Node) · 314 líneas*

## Funciones

| Nombre | Tipo | Qué hace |
|---|---|---|
| `SUITES` | constante | — |
| `VALIDATION_LEVELS` | constante | Suites que componen cada nivel de validación del build. |
| `INTERMITTENT_SCENARIOS` | constante | Las pruebas que alguna vez fallaron a ratos (22-11). La suite `intermitentes` las repite tres veces cada una (eran cinco hasta el 05-12: ~1 h 30 por build) para saber si un arreglo aguanta. Solo se pasa en las builds de release que ya salieron verdes en todo lo demás. Se sacan de focused y components, así que siempre son las mismas que en la release. |
| `INTERMITTENT_REPEAT` | constante | Repeticiones de cada intermitente: 28 pruebas × 3 = 84 pasadas, ~55 min. |
| `planSuites` | función | Expande los escenarios (con sus repeticiones) de las suites pedidas. Con `quick` cada escenario aplica su bloque `quick`, si lo tiene. |

## Relaciones

**Lo usan:** [`scripts/dev-test.mjs`](../../scripts/dev-test.mjs.md), [`scripts/run-dependency-audit.mjs`](../../scripts/run-dependency-audit.mjs.md), [`scripts/run-e2e-suite.mjs`](../../scripts/run-e2e-suite.mjs.md), [`scripts/test-e2e-suite.mjs`](../../scripts/test-e2e-suite.mjs.md), [`scripts/test-installer.mjs`](../../scripts/test-installer.mjs.md)
