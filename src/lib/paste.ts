// Pegar en la terminal: qué se limpia y cuándo se pregunta antes
// (`pasteWarning` y `pasteWarningHeld`, Ajustes › Terminal).

/** Sin caracteres de control, salvo tabulador y saltos de línea: un texto
 *  copiado de una web puede esconder el código que cierra el pegado protegido
 *  (`ESC[201~`) y que lo siguiente se ejecute. */
export function cleanPaste(text: string): string {
    return text.replace(/[\x00-\x08\x0b\x0c\x0e-\x1f\x7f-\x9f]/gu, '');
}

/** Las líneas de un texto. El salto del final no cuenta como otra. */
export function pasteLines(text: string): string[] {
    return text.replace(/(?:\r\n?|\n)$/u, '').split(/\r\n?|\n/u);
}

/** `held`: la shell pidió el pegado protegido (DECSET 2004) y no ejecuta nada
 *  hasta el Intro. Un programa a pantalla completa que lo pide (un editor, una
 *  IA) recibe texto, no órdenes: ahí no se pregunta. */
export function asksBeforePaste(
    warn: { pasteWarning: boolean; pasteWarningHeld: boolean } | null,
    lines: number,
    held: boolean,
    fullScreen: boolean,
): boolean {
    if (warn?.pasteWarning === false || lines < 2) return false;
    return !held || (warn?.pasteWarningHeld !== false && !fullScreen);
}
