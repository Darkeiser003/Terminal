// Lo que Ajustes enseña del sistema y no hace falta para usar el panel (25-12):
// la integración con Windows, el PATH, los plugins y los perfiles. Antes el
// panel esperaba a todo eso para enseñarse, y con 117 extensiones la primera
// consulta tardaba medio segundo: se veía «Cargando preferencias…» y un clic de
// ese rato no hacía nada. Ahora cada cosa se rellena sola cuando llega.

export interface Fill<T> {
    ask: () => Promise<T>;
    /** Lo que enseña el panel ahora mismo. */
    current: () => T;
    set: (value: T) => void;
    /** Si la carga que lo pidió sigue siendo la última. */
    alive: () => boolean;
    failed: (cause: unknown) => void;
}

/** Pide un dato y lo pone cuando llega. Si mientras tanto el usuario lo cambió
 *  con su interruptor, vale lo del interruptor: la respuesta es de antes. */
export async function fillWhenReady<T>({ ask, current, set, alive, failed }: Fill<T>): Promise<void> {
    const before = current();
    try {
        const value = await ask();
        if (alive() && current() === before) set(value);
    } catch (cause) {
        if (alive()) failed(cause);
    }
}
