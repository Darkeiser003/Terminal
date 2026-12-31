# `scripts/run-checks.mjs`

[Documentación](../../../README.md) › [Referencia del código](../README.md) › `scripts/run-checks.mjs`

**Qué es** (del [mapa del código](../../../arquitectura/mapa-del-codigo/README.md)): La batería de `npm run check` como la pasa la build: las comprobaciones de Node de cuatro en cuatro (la que cambia la versión, sola y al final) y después svelte-check y Cargo.

**Lo que dice el propio archivo:**

> Pasa la batería de un script encadenado de package.json (`check` si no se
> dice otro) en menos tiempo: sus comprobaciones de Node, de cuatro en cuatro,
> y lo demás (svelte-check y Cargo), después y en su orden. La lista es la del
> propio script. Encadenadas con &&, la primera que falla esconde las demás;
> aquí se ven todas las de Node antes de parar.
>
>   node scripts/run-checks.mjs [check]

*JavaScript (Node) · 71 líneas*

## Funciones

| Nombre | Tipo | Qué hace |
|---|---|---|
| `splitChain` | función | Las partes de un script encadenado: lo que va de cuatro en cuatro y lo que va detrás. |
| `runScripts` | función | Ejecuta cada script de npm, cuatro a la vez, y avisa de cada uno en el orden de la lista. |

## Relaciones

**Lo usan:** [`scripts/github-suite.mjs`](github-suite.mjs.md), [`scripts/test-github-suite.mjs`](test-github-suite.mjs.md)
