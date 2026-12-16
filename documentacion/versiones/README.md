# WTerminal · Versiones

[WTerminal](../../README.md) › [Documentación](../README.md) › Versiones

> Lo que cuenta el informe de cada versión: funciones, ajustes y pruebas explicados.

## Qué hay aquí

Un archivo por versión, `<versión>.json`, con el contenido explicado del
**informe de la versión** que va en cada release: qué es la versión, qué cubre
el informe, cada función con para qué sirve y cómo se usa, cada pestaña de
Ajustes con un ejemplo, qué garantiza cada suite de pruebas y cómo lo
comprueba, las notas del autor y lo siguiente.

| Versión | Contenido | Estado |
|---|---|---|
| 1.0.0 | [1.0.0.json](1.0.0.json) | Primera versión (prerelease): todas las funciones son nuevas, así que se explican enteras y no hay apartado «Nuevas». |

## Cómo se rellena

1. La build hace el informe al terminar (`scripts/build-report.mjs`) y pone al
   día este archivo: saca solo lo que puede saber (las funciones y los ajustes
   de la [guía de uso](../uso/README.md), las suites que han corrido) y deja
   como `"RELLENAR: …"`, con lo que hay que poner, lo que solo puede contar una
   persona. Lo ya rellenado se conserva de una build a otra, por id.
2. La build **avisa** de cuántos campos faltan y cuáles, y la página del
   informe lo dice arriba y marca cada uno «Por rellenar».
3. Se sustituye cada `"RELLENAR: …"` (aquí, a mano o con una IA) y se rehace la
   página sin repetir la build:

   ```bash
   npm run report:build -- --label <etiqueta> --solo-pagina
   ```

4. Con todo rellenado, el informe va a la release:

   ```bash
   npm run report:build -- --label <etiqueta> --release
   ```

   Copia la página y su zip a `release/` y vuelve a firmar `SHA256SUMS.txt`
   con los dos dentro. Se niega si queda algo por rellenar, y también se niegan
   `assemble-release.mjs` y `publish-github-release.mjs`: una plantilla no se
   publica. Ver [Publicar una release](../desarrollo/compilacion-y-distribucion/publicar-una-release.md#14-publicar-una-release).

En el texto valen `` `código` `` y `**negrita**`. Desde la versión siguiente a
la 1.0.0 aparece `news`: lo nuevo respecto a la anterior, también por rellenar.
