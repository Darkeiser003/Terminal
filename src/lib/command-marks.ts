// Marcas OSC 133: dónde empieza cada orden, dónde acaba su salida y cómo terminó.
//
// La shell escribe `A` al empezar el prompt, `B` al acabarlo, `C` cuando la
// orden empieza a correr y `D;código` cuando termina. Las marcas se leen dentro
// de xterm porque así caen en la fila exacta: el evento del backend llega por
// otro canal y su posición en el búfer ya no se puede saber.
//
// Una shell que no las emite no hace pasar nada por aquí y la terminal se
// comporta igual que siempre. El módulo es puro (solo importa tipos) para
// poder probarlo en Node con `scripts/test-frontend-logic.mjs`.

/** Lo que usa de un `IMarker` de xterm: se mueve solo al entrar más salida. */
export interface LineMark {
    readonly line: number;
}

export interface CommandRecord {
    prompt: LineMark;
    input: LineMark | null;
    /** Columna donde empieza lo escrito, en la fila de `input`. */
    inputColumn: number;
    output: LineMark | null;
    end: LineMark | null;
    exitCode: number | null;
    startedAt: number | null;
    durationMs: number | null;
    /** La orden, cuando la escribió la app (un botón de un panel): su línea
     *  en pantalla puede llevar el marco o haberse borrado (cmd). */
    command?: string;
}

/** Cuánto espera una orden de la app a que la shell pinte su prompt (cuando
 *  llega con otra orden en marcha o con una pausa por cerrar). */
const APP_COMMAND_WAIT_MS = 15_000;

/** Cuánto espera la pestaña el prompt que pide un Intro de la app (una orden
 *  interna). Una shell sin marcas no lo pinta nunca: pasado este tiempo, ese
 *  Intro deja de contar y las órdenes vuelven a ir solas. */
const APP_ENTER_WAIT_MS = 5_000;

/** Suficiente para saltar por una sesión larga sin retener marcas sin fin. */
const MAX_RECORDS = 500;

const markIsLive = (mark: LineMark | null): mark is LineMark => mark !== null && mark.line >= 0;

export function parseExitCode(payload: string | undefined): number | null {
    const code = Number.parseInt((payload ?? '').split(';')[0] ?? '', 10);
    return Number.isNaN(code) ? null : code;
}

/** La cortó el usuario con Ctrl+C: 130 en las shells y STATUS_CONTROL_C_EXIT en
 *  un programa de Windows. No es un fallo por el que preguntar. */
export function wasCancelled(code: number): boolean {
    return code === 130 || code >>> 0 === 0xC000013A;
}

/** El código que deja cmd cuando la orden no existe. */
export const CMD_NOT_FOUND_CODE = 9009;

/** cmd no da el código de salida en su marca `D`. Si la salida de la orden
 *  lleva el texto de Windows para «no se reconoce como un comando…» (leído del
 *  sistema en su idioma), la orden falló con 9009, como haría `ERRORLEVEL`.
 *  Se compara sin espacios: la terminal parte las filas largas y, si parte
 *  justo en un espacio, ese espacio se pierde al leer el búfer. */
export function inferCmdExitCode(output: string, notFoundText: string | null): number | null {
    const squeeze = (text: string) => text.replace(/\s+/gu, '');
    const needle = squeeze(notFoundText ?? '');
    if (needle.length < 8) return null;
    return squeeze(output).includes(needle) ? CMD_NOT_FOUND_CODE : null;
}

export class CommandTracker {
    private records: CommandRecord[] = [];
    private current: CommandRecord | null = null;
    /** Una orden de la app que llegó sin prompt libre: se ata al siguiente. */
    private queuedAppCommand: { command: string; at: number } | null = null;
    /** Intros que mandó la app sobre una línea que no es una orden (una orden
     *  interna como `:set`) y cuyo prompt no ha llegado todavía. */
    private appEnters: number[] = [];
    /** El Intro del usuario que llegó antes que esos prompts: es del último. */
    private deferredSubmit: { blank: boolean; at: number } | null = null;
    /** La shell emite marcas: sin ellas (un REPL) un Intro no pinta prompt. */
    private sawMarks = false;

    /** `createMark` recibe cuántas filas por debajo del cursor va la marca. */
    constructor(
        private readonly createMark: (offset: number) => LineMark | undefined,
        private readonly now: () => number,
    ) {}

    /** Hay un prompt esperando una orden. */
    get atPrompt(): boolean {
        // Con un Intro de la app en camino, lo que se teclea va al prompt que
        // ese Intro va a pintar.
        if (this.appEntersPending() && this.current?.startedAt == null) return true;
        return this.current !== null && this.current.input !== null && this.current.startedAt === null;
    }

    get inputLine(): { line: number; column: number } | null {
        const input = this.current?.input ?? null;
        return markIsLive(input) ? { line: input.line, column: this.current?.inputColumn ?? 0 } : null;
    }

    /** Devuelve la orden que acaba de terminar, si `D` cerró una de verdad. */
    mark(data: string, cursorColumn: number): CommandRecord | null {
        const [kind, ...rest] = data.split(';');
        this.sawMarks = true;
        if (kind === 'A') {
            const mark = this.createMark(0);
            if (mark) this.current = { prompt: mark, input: null, inputColumn: 0, output: null, end: null, exitCode: null, startedAt: null, durationMs: null };
        } else if (kind === 'B' && this.current) {
            this.current.input = this.createMark(0) ?? null;
            this.current.inputColumn = cursorColumn;
            // Aún faltan prompts de Intros de la app: este no es el del usuario.
            if (this.appEntersPending()) return null;
            const deferred = this.deferredSubmit;
            this.deferredSubmit = null;
            if (deferred && this.now() - deferred.at <= APP_ENTER_WAIT_MS) this.submitted(deferred.blank);
            const queued = this.queuedAppCommand;
            this.queuedAppCommand = null;
            if (queued && this.now() - queued.at <= APP_COMMAND_WAIT_MS) this.startAppCommand(queued.command);
        } else if (kind === 'C' && this.current) {
            this.current.output = this.createMark(0) ?? null;
            this.current.startedAt ??= this.now();
        } else if (kind === 'D') {
            // La `D` que cierra la línea de un Intro de la app no es una orden,
            // aunque se le hubiera adelantado el Intro de la siguiente.
            if (this.appEntersPending()) {
                this.appEnters.shift();
                this.current = null;
                return null;
            }
            return this.finish(parseExitCode(rest.join(';')), cursorColumn);
        }
        return null;
    }

    /** Intro sobre el prompt. Las shells sin `C` (PowerShell) cuentan el tiempo
     *  desde aquí. Una línea en blanco no es una orden: `D` repetiría el código
     *  de la anterior y marcaría como fallido un Intro vacío. */
    submitted(blank: boolean): void {
        // El prompt de esta línea aún no ha llegado (va detrás de los que pide
        // la app): el Intro se aplica cuando llegue.
        if (this.appEntersPending()) {
            this.deferredSubmit = { blank, at: this.now() };
            return;
        }
        if (!this.atPrompt || !this.current) return;
        if (blank) {
            this.current = null;
            return;
        }
        this.current.startedAt = this.now();
    }

    /** La app escribió una orden por su cuenta (un botón): cuenta como una
     *  orden igual que si se hubiera tecleado, aunque la pestaña no viera su
     *  Intro. Sin prompt libre (otra orden en marcha, una pausa por cerrar)
     *  espera al siguiente. */
    appCommand(command: string): void {
        if (!command.trim()) return;
        if (this.atPrompt && !this.appEntersPending()) this.startAppCommand(command);
        else this.queuedAppCommand = { command, at: this.now() };
    }

    /** La app va a mandar un Intro sobre una línea que no es una orden de la
     *  shell: el de una orden interna (`:set …`), que pide un prompt nuevo, o
     *  el `ayuda …` de `:help`. La `D` con la que la shell cierra esa línea
     *  no cuenta, y un Intro del usuario que llegue antes que ese prompt es
     *  del prompt siguiente (build 93 con Clink: bajo carga, el prompt pedido
     *  llegaba después del Intro de la orden siguiente y su `D` la cerraba,
     *  sin código y antes de su salida). Con una orden en marcha el Intro es
     *  de ese programa y no habrá prompt. */
    appEnter(): void {
        if (!this.sawMarks) return;
        if (this.current?.startedAt != null && !this.appEntersPending()) return;
        this.appEnters.push(this.now());
    }

    private appEntersPending(): boolean {
        const now = this.now();
        while (this.appEnters.length > 0 && now - this.appEnters[0] > APP_ENTER_WAIT_MS) this.appEnters.shift();
        return this.appEnters.length > 0;
    }

    private startAppCommand(command: string): void {
        if (!this.current) return;
        this.current.startedAt = this.now();
        this.current.command = command;
    }

    private finish(exitCode: number | null, cursorColumn: number): CommandRecord | null {
        const record = this.current;
        this.current = null;
        if (!record || record.startedAt === null) return null;
        // Una salida sin salto de línea final deja el cursor en su última fila.
        record.end = this.createMark(cursorColumn > 0 ? 1 : 0) ?? null;
        record.exitCode = exitCode;
        record.durationMs = Math.max(0, this.now() - record.startedAt);
        this.records.push(record);
        if (this.records.length > MAX_RECORDS) this.records.shift();
        return record;
    }

    /** Las órdenes que siguen en el búfer: las demás se fueron del historial. */
    private live(): CommandRecord[] {
        return this.records.filter((record) => markIsLive(record.prompt));
    }

    lastFinished(): CommandRecord | null {
        return this.live().at(-1) ?? null;
    }

    /** La fila del prompt anterior o siguiente a `fromLine`. */
    jumpTarget(fromLine: number, direction: 'previous' | 'next'): number | null {
        const lines = this.live().map((record) => record.prompt.line);
        if (direction === 'previous') return lines.filter((line) => line < fromLine).at(-1) ?? null;
        return lines.find((line) => line > fromLine) ?? null;
    }

    clear(): void {
        this.records = [];
        this.current = null;
        this.queuedAppCommand = null;
        this.appEnters = [];
        this.deferredSubmit = null;
        this.sawMarks = false;
    }
}

/** La fila donde se pinta la marca de una orden fallida: la de lo escrito.
 *  Con un prompt de varias filas (el de Git Bash empieza con un salto de
 *  línea) `A` cae en la fila en blanco de encima, lejos de la orden. */
export function failureLine(record: CommandRecord): LineMark {
    return markIsLive(record.input) ? record.input : record.prompt;
}

/** Filas `[inicio, fin]` de la salida, o null si la orden no escribió nada.
 *  Sin marca `C`, la salida empieza tras la última fila de la línea escrita. */
export function outputRange(record: CommandRecord, isWrapped: (line: number) => boolean): [number, number] | null {
    if (!markIsLive(record.end)) return null;
    let start: number;
    if (markIsLive(record.output)) {
        start = record.output.line;
    } else if (markIsLive(record.input)) {
        start = record.input.line;
        while (isWrapped(start + 1)) start += 1;
        start += 1;
    } else {
        return null;
    }
    const end = record.end.line - 1;
    return end >= start ? [start, end] : null;
}

/** «820 ms», «4,2 s» o «3 min 12 s», con el separador decimal del idioma. */
export function formatDuration(durationMs: number, locale?: string): string {
    if (durationMs < 1000) return `${Math.round(durationMs)} ms`;
    const seconds = durationMs / 1000;
    if (seconds < 60) return `${seconds.toLocaleString(locale, { maximumFractionDigits: 1 })} s`;
    const minutes = Math.floor(seconds / 60);
    return `${minutes} min ${Math.round(seconds - minutes * 60)} s`;
}
