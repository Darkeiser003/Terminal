// El aviso de guardar en el perfil los ajustes cambiados (21-11, Romen:
// «cuando cambias algún ajuste, no ofrece guardarlo»).
//
// Se compara la huella de los ajustes al abrir Ajustes con la de al cerrarlo.
// No cuenta lo que la app escribe sola (el tamaño de la terminal y el gestor
// de archivos detectado), igual que `customized_preferences` en el backend.

import type { Preferences, ProfileEntry } from './types';

export const SELF_WRITTEN_PREFERENCES = ['viewportCols', 'viewportRows', 'fileManagerId'] as const;

/** Huella estable de los ajustes que elige el usuario. */
export function preferencesFingerprint(preferences: Partial<Preferences> | null | undefined): string {
    if (!preferences) return '';
    const copy: Record<string, unknown> = { ...preferences };
    for (const key of SELF_WRITTEN_PREFERENCES) delete copy[key];
    return JSON.stringify(Object.keys(copy).sort().map((key) => [key, copy[key]]));
}

/** La huella de los ajustes en cuanto acaben los guardados que ya estaban en
 *  marcha (`pending`), sin esperar a los que se encolen después. Al cerrar
 *  Ajustes con un cambio, su guardado automático sigue en vuelo; si se vuelve
 *  a abrir enseguida, la huella «de antes» salía sin ese cambio y, al deshacer
 *  algo en la nueva sesión, no se ofrecía guardar en el perfil (build 120,
 *  intermitentes, 08-12). `read` se registra ya en la cola: corre antes que
 *  cualquier guardado posterior. */
export function fingerprintWhenSettled(pending: Promise<unknown>, read: () => string): Promise<string> {
    return pending.then(read, read);
}

/** Qué ajustes cambian de una huella a otra (para el registro: por qué se
 *  ofreció o no guardar en el perfil). */
export function fingerprintDiff(before: string, after: string): string[] {
    try {
        const a = new Map<string, unknown>(JSON.parse(before || '[]'));
        const b = new Map<string, unknown>(JSON.parse(after || '[]'));
        return [...new Set([...a.keys(), ...b.keys()])]
            .filter((key) => JSON.stringify(a.get(key)) !== JSON.stringify(b.get(key)))
            .sort();
    } catch {
        return [];
    }
}

/** El perfil que se ofrece actualizar: el guardado más reciente. */
export function latestProfile(profiles: readonly ProfileEntry[]): ProfileEntry | null {
    let latest: ProfileEntry | null = null;
    for (const profile of profiles) {
        if (!latest || profile.modifiedMs > latest.modifiedMs) latest = profile;
    }
    return latest;
}

/** Si al cerrar Ajustes hay que ofrecer guardar en el perfil. */
export function shouldOfferProfileUpdate(
    before: string,
    after: string,
    profiles: readonly ProfileEntry[],
    enabled: boolean,
): boolean {
    return enabled && before !== '' && before !== after && profiles.length > 0;
}
