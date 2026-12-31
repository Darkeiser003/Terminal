// La cola de instalaciones: lanza los programas de uno en uno, esperando a que
// termine cada uno (`INSTALL_FINISHED_EVENT`). La comparten los marcados en el
// instalador (`App`) y los de un perfil (`ProfileImport`), y sigue aunque se
// cierren los Ajustes. Corren en una pestaña propia, en la que no entra lo que
// se teclee (`install_queue.rs`): nada se mezcla con lo que haga el usuario.
import * as api from './api';
import { app } from './appState.svelte';
import type { InstallRunResult } from './types';

export interface QueuedProgram {
    id: string;
    label: string;
}

export interface FailedProgram extends QueuedProgram {
    error: string;
}

/** Cuánto se espera a que Ctrl+C corte un programa antes de terminarlo: un
 *  `.cmd` (npm, pip…) se queda en «¿Desea terminar el trabajo por lotes?». */
const SKIP_CUT_MS = 1500;
/** Y a que termine: uno de administrador no se deja, y la cola sigue sin él. */
const SKIP_LEAVE_MS = 8000;

class InstallQueue {
    waiting = $state<QueuedProgram[]>([]);
    current = $state<QueuedProgram | null>(null);
    installed = $state<QueuedProgram[]>([]);
    failed = $state<FailedProgram[]>([]);
    /** Lo de WSL, que espera a que Windows reinicie. */
    afterRestart = $state<QueuedProgram[]>([]);
    total = $state(0);
    /** La pestaña de la cola, mientras siga abierta. */
    tabId = $state<string | null>(null);
    skipping = $state(false);
    /** Se ha pedido cerrar la ventana a medias: hay que preguntar. */
    closing = $state(false);
    #keep: ((ids: string[]) => void) | undefined;

    constructor() {
        window.addEventListener(api.INSTALL_FINISHED_EVENT, (event) => {
            const { tabId, actionId, exitCode } = (event as CustomEvent<{ tabId: string; actionId: string; exitCode: number | null }>).detail;
            if (actionId !== this.current?.id || (this.tabId && tabId !== this.tabId)) return;
            if (this.skipping) this.#ended(app.t('queue.skipped', 'saltado'));
            else if (exitCode) this.#ended(app.t('queue.failed', 'terminó con un error (código {code})').replace('{code}', String(exitCode)));
            else this.#ended();
        });
    }

    /** `keep` recibe a cada paso lo que falta, para seguir otro día. */
    start(programs: QueuedProgram[], keep?: (ids: string[]) => void): void {
        if (this.current || programs.length === 0) return;
        this.installed = [];
        this.afterRestart = [];
        this.#keep = keep;
        this.#run(programs);
    }

    retry(): void {
        if (!this.current) this.#run(this.failed.map(({ id, label }) => ({ id, label })));
    }

    #run(programs: QueuedProgram[]): void {
        this.failed = [];
        this.waiting = programs;
        this.total = programs.length + this.installed.length + this.afterRestart.length;
        void this.#next();
    }

    #ended(error?: string): void {
        const program = this.current;
        if (!program) return;
        if (error) this.failed = [...this.failed, { ...program, error }];
        else this.installed = [...this.installed, program];
        void this.#next();
    }

    async #next(): Promise<void> {
        while (true) {
            this.skipping = false;
            const [program, ...rest] = this.waiting;
            this.waiting = rest;
            this.current = program ?? null;
            this.#save();
            if (!program) break;
            const outcome = await api.runQueuedInstall(this.tabId, program.id)
                .catch((cause) => ({ ok: false, error: String(cause) }) as Partial<InstallRunResult>);
            // Mientras tanto se cerró la pestaña o se paró: ya se ha apuntado.
            if (this.current !== program) return;
            if (outcome.needsRestart) {
                this.afterRestart = [...this.afterRestart, program];
            } else if (outcome.already) {
                this.installed = [...this.installed, program];
            } else if (outcome.ok && outcome.tabId) {
                this.tabId = outcome.tabId;
                if (outcome.created) await app.addTabBehind(outcome.tabId);
                return;
            } else {
                this.failed = [...this.failed, { ...program, error: outcome.error ?? app.t('deps.actionFailed', 'No se pudo preparar la acción.') }];
            }
        }
        this.closing = false;
        if (this.tabId) void api.releaseInstallQueue(this.tabId).catch(() => undefined);
        // Tarda: si mientras tanto está en otra ventana, la barra de tareas avisa.
        if (!document.hasFocus()) void api.requestWindowAttention();
    }

    #save(): void {
        const left = [...(this.current ? [this.current] : []), ...this.waiting, ...this.afterRestart];
        this.#keep?.(left.map(({ id }) => id));
    }

    /** Corta el que se está instalando y pasa al siguiente. */
    skip(): void {
        const program = this.current;
        const tabId = this.tabId;
        if (!program || !tabId) return;
        this.skipping = true;
        void api.sendInput(tabId, '\x03');
        const stuck = () => this.current === program && this.skipping && this.tabId === tabId;
        setTimeout(() => {
            if (stuck()) void api.cutInstallQueue(tabId).catch(() => undefined);
        }, SKIP_CUT_MS);
        setTimeout(() => {
            if (!stuck()) return;
            this.tabId = null;
            void api.releaseInstallQueue(tabId).catch(() => undefined);
            this.#ended(app.t('queue.skipped', 'saltado'));
        }, SKIP_LEAVE_MS);
    }

    /** El que está a medias termina; los demás no se lanzan. */
    stop(): void {
        const error = app.t('queue.stopped', 'no se ha instalado: paraste la cola');
        this.failed = [...this.failed, ...this.waiting.map((program) => ({ ...program, error }))];
        this.waiting = [];
        this.#save();
    }

    /** Se cerró la pestaña o terminó su shell. Lo que faltaba no se olvida:
     *  se puede reintentar ahora o sigue la próxima vez que se abra WTerminal. */
    tabGone(tabId: string): void {
        if (tabId !== this.tabId) return;
        this.tabId = null;
        if (!this.current) return;
        const error = app.t('queue.tabClosed', 'se cerró la pestaña donde se instalaba');
        this.failed = [...this.failed, ...[this.current, ...this.waiting].map((program) => ({ ...program, error }))];
        this.waiting = [];
        this.current = null;
        this.skipping = false;
        this.closing = false;
    }

    /** Se da por visto el resumen. */
    dismiss(): void {
        if (this.current) return;
        this.#save();
        this.total = 0;
        this.failed = [];
        this.installed = [];
        this.afterRestart = [];
    }
}

export const installQueue = new InstallQueue();
