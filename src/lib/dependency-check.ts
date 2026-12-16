import type { InstallAction } from './types';

/** Qué hace el panel de «Entorno y dependencias» con la respuesta de
 *  `install_check` para una herramienta. Vive aparte del componente para que
 *  `scripts/test-frontend-logic.mjs` lo pruebe con casos reales. */

/** «Instalar»: la acción sin verbo o con el verbo «Instalar»/«Install». */
export function isInstallAction(action: Pick<InstallAction, 'verb'>): boolean {
    return action.verb === null
        || /^(?:Instalar|Install)$/i.test(action.verb ?? '');
}

/** Diagnóstico: estado, versión, listas, dispositivos o reiniciar un
 *  servicio, por su verbo o por el final de su id. Una sonda tardía no debe
 *  convertirlos en tarjetas desaparecidas. */
export function isDiagnosticAction(action: Pick<InstallAction, 'verb' | 'id'>): boolean {
    return /^(?:Comprobar|Check|Ver(?:\s+versión)?|Mostrar|View|Listar|List|Reiniciar|Restart)$/i
        .test(action.verb ?? '')
        || /(?:-check|-version|-list|-devices|-restart)$/i.test(action.id);
}

/** Diagnóstico que se queda aunque la comprobación confirme que la
 *  herramienta falta: solo el que no depende de ella. Si el backend lo
 *  ofrece con `requires` («Ver versión de Ant» pide `ant`), no volver en
 *  una respuesta confirmada quiere decir que la herramienta ya no está, y
 *  conservarlo dejaba «Ver versión instalada» tras quitarla, con un botón
 *  que solo daba «no se reconoce» (05-12, build 110). El backend tampoco la
 *  devuelve ya (`is_version_action`). La lista de WSL o la comprobación de CrossOver
 *  no llevan `requires` y siguen. Los timeouts no pasan por aquí: vuelven
 *  como `unknown` y los resuelve `finalizeUnknownActions`. */
export function keepsWhenAbsent(action: Pick<InstallAction, 'verb' | 'id' | 'requiresCmd'>): boolean {
    return isDiagnosticAction(action) && !action.requiresCmd;
}

/** Aplica una respuesta confirmada (no vacía) de `install_check` a la lista
 *  del panel. `familyIds` son las acciones de la herramienta sondeada y
 *  `checked` lo que el backend ofrece ahora para ella.
 *
 *  La respuesta confirma la familia completa. Si una acción no vuelve, es
 *  porque no es aplicable en el estado confirmado (por ejemplo,
 *  actualizar/desinstalar cuando GitHub CLI falta), no una acción que deba
 *  quedarse eternamente en «Comprobar». Su «Instalar» y los diagnósticos que
 *  no dependen de la herramienta se quedan, marcados como ausentes. Con
 *  `addNew` (las herramientas que acaban de cambiar) entran también las
 *  acciones que antes no aplicaban: el «Instalar» de lo que se acaba de quitar
 *  o el «Desinstalar» y el «Ver versión» de lo que se acaba de poner. */
export function mergeConfirmedCheck(
    actions: InstallAction[],
    familyIds: ReadonlySet<string>,
    checked: InstallAction[],
    addNew: boolean,
): InstallAction[] {
    const checkedById = new Map(checked.map((action) => [action.id, action]));
    const merged = actions
        .filter((action) => !familyIds.has(action.id)
            || checkedById.has(action.id)
            || isInstallAction(action)
            || keepsWhenAbsent(action))
        .map((action) => {
            const confirmed = checkedById.get(action.id);
            if (confirmed) return confirmed;
            if (familyIds.has(action.id)
                && (isInstallAction(action) || keepsWhenAbsent(action))) {
                return { ...action, installed: false, detectionStatus: null };
            }
            return action;
        });
    if (!addNew) return merged;
    const shown = new Set(merged.map((action) => action.id));
    return [...merged, ...checked.filter((action) => !shown.has(action.id))];
}
