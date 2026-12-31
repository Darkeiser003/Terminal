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
>
> `together`: la prueba solo usa su propia ventana (ni portapapeles, ni registro,
> ni foco de Windows, ni mide tiempos) y puede ir a la vez que otra igual.

*JavaScript (Node) · 419 líneas*

## Funciones

| Nombre | Tipo | Qué hace |
|---|---|---|
| `SUITES` | constante | — |
| `EXTRA_RELEASE_SUITES` | constante | Suites que antes no corría ningún nivel y que la release pasa ahora (el build las añade con -ExtraSuites, que -ReleaseValidation enciende). |
| `MANUAL_ONLY_SUITES` | constante | Suites que no entran en ningún nivel: cambian el equipo para siempre o lo reinician, preparan la máquina, pueden tumbar Windows (wsl1) o repiten con más detalle lo que otra ya comprueba (dependency-audit, a-fondo). Se lanzan a mano. |
| `VALIDATION_LEVELS` | constante | Suites que componen cada nivel de validación del build. |
| `splitPlan` | función | Dos tandas: las que pueden ir a la vez, de más a menos larga para que las dos ventanas acaben juntas, y las demás, una a una y en su orden. |
| `INTERMITTENT_SCENARIOS` | constante | Las pruebas que han fallado a ratos. La suite `intermitentes` las repite tres veces cada una para saber si un arreglo aguanta, y la pasa toda release (EXTRA_RELEASE_SUITES). Se sacan de focused y components, así que siempre son las mismas que en la release. Entra la que falle; sale tras cinco builds seguidas bien y sigue pasando una vez en su suite. El 29-12 salieron 26 de 30: 24 sin un fallo desde la build 14 y dos con uno antiguo. |
| `INTERMITTENT_REPEAT` | constante | Repeticiones de cada intermitente. |
| `planSuites` | función | Expande los escenarios (con sus repeticiones) de las suites pedidas. Con `quick` cada escenario aplica su bloque `quick`, si lo tiene. |

## Relaciones

**Lo usan:** [`scripts/build-report.mjs`](../../scripts/build-report.mjs.md), [`scripts/dev-test.mjs`](../../scripts/dev-test.mjs.md), [`scripts/run-dependency-audit.mjs`](../../scripts/run-dependency-audit.mjs.md), [`scripts/run-e2e-suite.mjs`](../../scripts/run-e2e-suite.mjs.md), [`scripts/test-build-report.mjs`](../../scripts/test-build-report.mjs.md), [`scripts/test-e2e-suite.mjs`](../../scripts/test-e2e-suite.mjs.md), [`scripts/test-installer.mjs`](../../scripts/test-installer.mjs.md)
