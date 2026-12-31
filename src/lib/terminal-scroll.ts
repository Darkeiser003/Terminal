/** Convierte las unidades DOM de rueda a píxeles CSS para el scroll horizontal. */
export function normalizeWheelDelta(
    delta: number,
    deltaMode: number,
    lineHeight: number,
    pageWidth: number,
): number {
    if (!Number.isFinite(delta) || delta === 0) return 0;

    if (deltaMode === 1) {
        const safeLineHeight = Number.isFinite(lineHeight) ? Math.max(1, lineHeight) : 16;
        return delta * safeLineHeight;
    }
    if (deltaMode === 2) {
        const safePageWidth = Number.isFinite(pageWidth) ? Math.max(1, pageWidth) : 1;
        return delta * safePageWidth;
    }
    // DOM_DELTA_PIXEL and unknown values are already pixel-like units.
    return delta;
}

export interface HorizontalScrollBeforeResize {
    /** La barra la movió el usuario (puntero o rueda). */
    userScrolled: boolean;
    /** Se está escribiendo en el prompt. */
    editing: boolean;
    previousScrollLeft: number;
    /** La vista estaba en el extremo derecho antes de recalcular. */
    wasAtEnd: boolean;
}

/** Dónde dejar el scroll horizontal tras recalcular las columnas.
 *  - Barra movida por el usuario: donde la dejó, o en el extremo si lo estaba.
 *    El extremo es el del texto (`textEnd`): mientras se vuelve a medir una
 *    salida, el ancho publicado puede ser el de la rejilla de 1024 columnas y
 *    su final es una pantalla en blanco (build 31, 27-12).
 *  - Escribiendo sin gesto: donde estaba; después manda el cursor
 *    (`keepCursorHorizontallyVisible`). Llevarla «al extremo» saltaba al final
 *    del hueco que se reserva por delante de la línea, lejos del cursor, si el
 *    ancho publicado coincidía con el borde del cursor (build 116, 07-12).
 *  - Si no: al principio, con el prompt y la salida desde la primera columna. */
export function horizontalScrollAfterResize(before: HorizontalScrollBeforeResize, maximum: number, textEnd = Infinity): number {
    const limit = Number.isFinite(maximum) ? Math.max(0, maximum) : 0;
    const previous = Number.isFinite(before.previousScrollLeft) ? Math.max(0, before.previousScrollLeft) : 0;
    if (before.userScrolled) return before.wasAtEnd ? Math.min(limit, Math.max(0, textEnd)) : Math.min(previous, limit);
    if (before.editing) return Math.min(previous, limit);
    return 0;
}

/** Un recálculo recoloca la vista también en los dos fotogramas siguientes. Si
 *  en medio el usuario mueve la barra, manda lo suyo: devolver lo apuntado antes
 *  deshacía el gesto (27-12). `placed` es donde la dejó la app. Quedar por
 *  detrás y pegado al máximo no es un gesto, sino el lienzo que ha encogido. */
export function horizontalScrollAfterGesture(
    before: HorizontalScrollBeforeResize, current: number, placed: number, userScrolled: boolean, maximum: number, textEnd = Infinity,
): HorizontalScrollBeforeResize {
    const clamped = current < before.previousScrollLeft && current >= maximum - 1;
    if (!userScrolled || Math.abs(current - placed) <= 1 || clamped) return before;
    return { ...before, userScrolled, previousScrollLeft: current, wasAtEnd: current >= Math.min(maximum, textEnd) - 2 };
}
