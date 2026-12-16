# `scripts/build-report.mjs`

[Documentación](../../../README.md) › [Referencia del código](../README.md) › `scripts/build-report.mjs`

**Qué es** (del [mapa del código](../../../arquitectura/mapa-del-codigo/README.md)): Informe de la versión (`npm run report:build -- --label <etiqueta>`): un solo zip con nombre por sistema (`WTerminal-<v>-informe-windows-x64.zip`) con dentro `Informe.html` (una página sola, sin nada externo) y `Adjuntos/` (capturas, vídeos, resúmenes e informes de cada suite, registros, diagramas y `SHA256SUMS.txt`); las dos piezas quedan también sueltas en la carpeta del informe para revisarlo. Lee `artifacts/build-stages/<etiqueta>`, `artifacts/release-validation/…-build-<etiqueta>` y, con `--pipeline-dir`, el orquestador de la VM. Pone al día la plantilla `documentacion/versiones/<versión>.json` y avisa de los campos por rellenar; `--solo-pagina` rehace la página tras rellenarla y `--release` la mete en `release/` y vuelve a firmar (se niega con campos por rellenar).

**Lo que dice el propio archivo:**

> Informe de la versión, para subirlo junto a la release de GitHub: un solo
> zip con la página (sin nada externo) y sus adjuntos al lado. Lo firma el desarrollador
> y cuenta qué trae la versión respecto a lo que ya hay publicado en GitHub y
> cómo se ha validado.
>
>   node scripts/build-report.mjs --label <etiqueta> [--coautor <usuario>]...
>        [--autor <usuario>] [--base <commit o etiqueta>] [--notes notas.json]
>        [--pipeline-dir <carpeta>] [--out <carpeta>] [--no-zip] [--no-thumbs]
>        [--solo-pagina | --release [--keys-dir <carpeta>]]
>
> `windows/build-stages.ps1` lo hace solo al terminar cada build. Al empezar,
> `--git-snapshot` guarda en `artifacts/build-stages/<etiqueta>/cambios.json`
> qué trae el código que se va a compilar respecto a lo publicado
> (`scripts/release-changes.mjs`): así el informe describe lo compilado
> aunque el código cambie mientras dura la build.
>
> Deja en `artifacts/release-report/<etiqueta>/` (o en --out):
> - `WTerminal-<versión>-informe-windows-x64.zip` (o `LTerminal-…-linux-
>   x86_64.zip`), con nombre por sistema para que Windows y Linux convivan en
>   una release. Es lo que se publica (14-12) y lleva dentro, tal cual quedan
>   en la carpeta, las dos piezas siguientes:
> - `Informe.html`: qué es la versión y qué cubre, las funciones, los ajustes y
>   cada suite explicados (la plantilla de `report-content.mjs`, rellenada en
>   `documentacion/versiones/<versión>.json`), veredicto, etapas con sus
>   tiempos, cada prueba con sus capturas, los vídeos con sus marcas de tiempo,
>   los diagramas de la documentación y los archivos de la release. No enseña
>   commits ni líneas (14-12: «a nadie le interesan los commit»);
> - `Adjuntos/`: capturas a tamaño completo, vídeos, resúmenes e informes
>   JSON de cada suite, registros de la build, lo que trae respecto a lo
>   publicado (`cambios.json`), los diagramas en SVG y SHA256SUMS de la
>   release. La página abre de ahí sus vídeos, aquí y con el zip extraído;
> - `datos.json` y `miniaturas.json`: lo recogido, para rehacer la página.
> Avisa de los campos por rellenar. `--solo-pagina` rehace la página con lo
> rellenado (y el zip con ella); `--release` además copia el zip a `release/` y vuelve a
> firmar `SHA256SUMS.txt` (se niega si falta algo por rellenar).
> Los diagramas Mermaid se dibujan al hacer el informe (`verify-mermaid.mjs`):
> la página los enseña dibujados y dice si alguno no compila.
> Firma: Darkeiser003 de serie; `--coautor` (una vez por cada uno) añade
> coautores, con su enlace de GitHub. Las miniaturas necesitan ffmpeg.
> `notas.json` (opcional, escrito por el autor): { "analysis": [...],
> "changes": [...], "next": [...] } en HTML sencillo.

*JavaScript (Node) · 572 líneas · lo ejecuta `npm run report:build`*

## Funciones

| Nombre | Tipo | Qué hace |
|---|---|---|
| `DEFAULT_AUTHOR` | constante | Quien firma de serie el informe. |
| `parseArgs` | función | — |
| `parseStages` | función | «etapa codigo N fecha» → { stage, code, endedAt }. |
| `platformOf` | función | Para qué sistema es este informe: Windows y Linux salen en la misma release y cada uno trae el suyo, con su nombre, sin pisarse. |
| `reportNames` | función | Los nombres del informe: el zip que se publica, con el nombre del sistema (`WTerminal-1.0.0-informe-windows-x64.zip`), y dentro `Informe.html` con `Adjuntos/` al lado: de ahí lee la página los vídeos. |
| `inlineJson` | función | Escapa el JSON para meterlo en un <script type="application/json">. |
| `SUITE_ORDER` | constante | El nombre de cada suite tal como se lee en el informe. |
| `diagramContext` | función | De qué va un diagrama, según su documento: el título de la página, el del apartado donde está y el párrafo que lo presenta (el último antes del bloque `mermaid`). |
| `renderPage` | función | — |
| `readSavedContent` | función | El contenido ya rellenado de la versión, o `null` si aún no existe. Acepta un BOM; cualquier otro fallo de lectura es un error, no un vacío. |

## Relaciones

**Usa:** [`scripts/lib/release-coverage.mjs`](lib/release-coverage.mjs.md), [`scripts/release-changes.mjs`](release-changes.mjs.md), [`scripts/report-content.mjs`](report-content.mjs.md), [`scripts/verify-mermaid.mjs`](verify-mermaid.mjs.md)

**Lo usan:** [`scripts/test-build-report.mjs`](test-build-report.mjs.md), [`scripts/verify-test-surface.mjs`](verify-test-surface.mjs.md)
