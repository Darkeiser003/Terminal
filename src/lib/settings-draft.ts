// El borrador de Ajustes mientras se cargan los valores (09-12).
//
// Al abrir Ajustes el panel sigue enseñando el borrador de la vez anterior
// mientras pide los valores al backend (y, desde la build 120, mientras acaba
// un guardado que seguía en vuelo). Al terminar, el borrador se rehacía con lo
// recién leído y lo que el usuario hubiera tocado en ese rato se perdía sin
// decir nada (build 121: la prueba marcó una casilla a los 80 ms de abrir y el
// cambio no llegó a guardarse). Ahora lo tocado mientras cargaba se vuelve a
// poner encima de lo recién leído.

/** Los campos de `current` que no valen lo mismo en `base`. */
export function changedFields<T extends object>(base: T, current: T): Partial<T> {
    const before = base as Record<string, unknown>;
    return Object.fromEntries(
        Object.entries(current as Record<string, unknown>)
            .filter(([key, value]) => JSON.stringify(value) !== JSON.stringify(before[key])),
    ) as Partial<T>;
}

/** El borrador al acabar de cargar: lo recién leído (`fresh`), encima lo que
 *  la sesión anterior cambió y aún no se había guardado (`unsaved`: cargar
 *  cancela su guardado automático) y encima lo que el usuario cambió mientras
 *  cargaba (de `atStart` a `now`). `edited` dice si hay algo que guardar.
 *  Volver a poner algo que ya llegó al backend no cambia nada. */
export function draftAfterLoad<T extends object>(
    fresh: T,
    atStart: T | null,
    now: T | null,
    unsaved: Partial<T> = {},
): { draft: T; edited: boolean } {
    const edits = atStart && now ? changedFields(atStart, now) : {};
    const pending = { ...unsaved, ...edits };
    return { draft: { ...fresh, ...pending }, edited: Object.keys(changedFields(fresh, { ...fresh, ...pending })).length > 0 };
}
