# `scripts/report-content.mjs`

[Documentación](../../../README.md) › [Referencia del código](../README.md) › `scripts/report-content.mjs`

**Qué es** (del [mapa del código](../../../arquitectura/mapa-del-codigo/README.md)): La plantilla del informe: saca de la guía de uso las funciones, las pestañas de Ajustes y todos los ajustes, y de la build las suites; deja como `RELLENAR: …` lo que solo puede contar una persona, conserva lo ya rellenado por id y cuenta lo que falta.

**Lo que dice el propio archivo:**

> Contenido explicado del informe de la versión: la plantilla que se rellena a
> mano (14-12, Romen: «que genere automáticamente la plantilla, los datos que
> pueda recopilar, y deje listo para que tú, o yo, podamos rellenarlo»).
>
> Lo que se puede saber solo sale de la guía de uso y de la build:
> - Funciones: cada página de `documentacion/uso/README.md` (salvo glosario,
>   comparativa, empezar y problemas conocidos), con su resumen y las páginas
>   que incluye;
> - Ajustes: las pestañas de `configuracion/las-pestanas-de-ajustes.md` y la
>   tabla de todos los ajustes con su tipo y su valor de fábrica;
> - Pruebas: cada suite que ha corrido, con sus escenarios.
> Lo que solo puede contar una persona (para qué sirve, los pasos, qué
> garantiza cada suite, el resumen, las notas) queda como «RELLENAR: …».
>
> El contenido rellenado vive en `documentacion/versiones/<versión>.json`: cada
> build vuelve a sacar lo automático, conserva lo ya rellenado (por id), añade
> lo nuevo por rellenar y quita lo que ya no existe. La build avisa de lo que
> falte y la release no sale con campos sin rellenar.

*JavaScript (Node) · 179 líneas*

## Funciones

| Nombre | Tipo | Qué hace |
|---|---|---|
| `PENDING` | constante | Marca de un campo por rellenar; detrás va qué hay que poner. |
| `isPending` | constante | — |
| `plain` | función | Quita el Markdown que no se ve en una frase: enlaces, negritas, código. |
| `contentsTable` | función | Las filas de la tabla «Contenido» de un README: el enlace de la primera columna (título y ruta) y el resumen de la segunda. |
| `tableRows` | función | Tabla de Markdown cualquiera → filas de celdas (sin cabecera ni separador). |
| `collectTemplate` | función | Lo que se sabe solo, sin nada rellenado. |
| `mergeContent` | función | La plantilla nueva con lo ya rellenado encima (por id). Devuelve también lo que se ha quitado porque ya no existe. |
| `pendingFields` | función | Rutas de los campos aún por rellenar («functions[3].steps[0]»). |
| `contentPath` | constante | Dónde vive el contenido rellenado de una versión. |

## Relaciones

**Lo usan:** [`scripts/build-report.mjs`](build-report.mjs.md), [`scripts/test-build-report.mjs`](test-build-report.mjs.md), [`scripts/verify-test-surface.mjs`](verify-test-surface.mjs.md)
