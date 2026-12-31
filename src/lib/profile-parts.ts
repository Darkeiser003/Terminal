// Qué guarda un perfil portable, por partes (20-12, Romen: «modularizar los
// perfiles… que el usuario elija qué guardará: ajustes (global o de forma
// más concreta), programas (ofreciendo autoinstalar todos los programas que
// ya tenías instalados), proyectos (GitHub), biblioteca (scripts)»).
//
// La misma lista está en `app/profile_parts.rs` (`PROFILE_PARTS`) y
// `test-frontend-logic` comprueba que coinciden. Los apartados de ajustes son
// los del diálogo de «Restablecer» (`settings-reset.ts`): elegir unos guarda
// sus claves en `profileSettingsKeys`; ninguno elegido («todos») lo deja vacío,
// y así entran también los ajustes de versiones futuras.

import { keysForGroups, RESET_GROUPS } from './settings-reset';

export const PROFILE_PARTS = ['settings', 'plugins', 'programs', 'projects', 'library'] as const;
export type ProfilePart = (typeof PROFILE_PARTS)[number];

export const PROFILE_PARTS_DEFAULT = PROFILE_PARTS.join(',');

/** Nombre y explicación de cada parte (`profile.part.<id>` y `…Hint`). */
export const PROFILE_PART_LABELS: Record<ProfilePart, { label: string; hint: string }> = {
    settings: {
        label: 'Ajustes',
        hint: 'Tema, terminal, atajos, alias, avisos… Todos, o solo los apartados que elijas.',
    },
    plugins: {
        label: 'Plugins',
        hint: 'Los manifiestos de los plugins instalados.',
    },
    programs: {
        label: 'Programas',
        hint: 'La lista de lo que instalaste desde Entorno y dependencias. Al importar, se ofrece instalar lo que falte (a la vista, en una pestaña). No lleva los programas en sí.',
    },
    projects: {
        label: 'Proyectos de GitHub',
        hint: 'Perfiles y repositorios anclados, y qué repositorios tenías descargados: al importar se anclan para clonarlos desde Proyectos.',
    },
    library: {
        label: 'Biblioteca',
        hint: 'Tus scripts de texto (hasta 512 KiB cada uno y 8 MiB en total). Al importar no se pisa ninguno: si ya hay otro con ese nombre, se guarda al lado.',
    },
};

/** Las partes del ajuste, en orden. Sin ninguna válida, todas (como el backend). */
export function profileParts(value: string | null | undefined): ProfilePart[] {
    const wanted = new Set((value ?? '').split(',').map((part) => part.trim().toLowerCase()));
    const kept = PROFILE_PARTS.filter((part) => wanted.has(part));
    return kept.length > 0 ? kept : [...PROFILE_PARTS];
}

/** El ajuste con una parte puesta o quitada. La última no se quita: un
 *  perfil sin nada no sirve. */
export function withProfilePart(value: string | null | undefined, part: ProfilePart, on: boolean): string {
    const current = new Set(profileParts(value));
    if (on) current.add(part);
    else if (current.size > 1) current.delete(part);
    return PROFILE_PARTS.filter((item) => current.has(item)).join(',');
}

/** Los apartados de ajustes cuyas claves están todas en `keys`. Con `keys`
 *  vacío no hay ninguno: se guardan todos. */
export function settingsGroupsFromKeys(keys: string | null | undefined): Set<string> {
    const chosen = new Set((keys ?? '').split(',').map((key) => key.trim()).filter(Boolean));
    if (chosen.size === 0) return new Set();
    return new Set(RESET_GROUPS.filter((group) => group.keys.every((key) => chosen.has(key))).map((group) => group.id));
}

/** `profileSettingsKeys` para unos apartados (vacío = todos los ajustes). */
export function settingsKeysForGroups(ids: Iterable<string>): string {
    return keysForGroups(ids).join(',');
}

/** Lo que dice el resumen de un perfil para cada parte. */
export function partCount(summary: Record<string, number>, part: ProfilePart): number {
    if (part === 'projects') return (summary.pinned ?? 0) + (summary.repositories ?? 0);
    return summary[part] ?? 0;
}
