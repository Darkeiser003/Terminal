# `src/lib/paste.ts`

[Documentación](../../../../README.md) › [Referencia del código](../../README.md) › `src/lib/paste.ts`

**Qué es** (del [mapa del código](../../../../arquitectura/mapa-del-codigo/README.md)): Pegar en la terminal: `cleanPaste` quita los controles, `pasteLines` cuenta las líneas y `asksBeforePaste` decide si se pregunta.

**Lo que dice el propio archivo:**

> Pegar en la terminal: qué se limpia y cuándo se pregunta antes
> (`pasteWarning` y `pasteWarningHeld`, Ajustes › Terminal).

*TypeScript · 28 líneas*

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `cleanPaste` | función | Sin caracteres de control, salvo tabulador y saltos de línea: un texto copiado de una web puede esconder el código que cierra el pegado protegido (`ESC[201~`) y que lo siguiente se ejecute. |
| `pasteLines` | función | Las líneas de un texto. El salto del final no cuenta como otra. |
| `asksBeforePaste` | función | `held`: la shell pidió el pegado protegido (DECSET 2004) y no ejecuta nada hasta el Intro. Un programa a pantalla completa que lo pide (un editor, una IA) recibe texto, no órdenes: ahí no se pregunta. |

## Relaciones

**Lo usan:** [`scripts/test-frontend-logic.mjs`](../../scripts/test-frontend-logic.mjs.md), [`src/components/TerminalPane.svelte`](../components/TerminalPane.svelte.md)
