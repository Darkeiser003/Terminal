import * as api from './api';

/** Por debajo de estos GB, «Actualizar todo» pide confirmación antes de
 *  empezar. El de fábrica de `lowDiskWarnGb` (0: nunca). */
export const LOW_DISK_GB = 5;

/** Las que actualizan de golpe todo un origen (o todos): las que pueden
 *  llenar el disco. 23-12 (ESTANDARIZAR): todas las de actualizar por origen,
 *  y la misma comprobación en Entorno y dependencias y en el aviso. */
export const BULK_UPDATE_IDS = new Set([
    'winget-upgrade', 'upgrade-everything', 'msstore-upgrade', 'choco-upgrade-all', 'scoop-update-all',
    'official-upgrade', 'pip-upgrade', 'npm-upgrade', 'rustup-upgrade', 'cargo-upgrade',
    'pipx-upgrade', 'dotnet-upgrade', 'composer-upgrade', 'ghcup-upgrade', 'msys2-upgrade',
    'pkg-update', 'aur-update', 'flatpak-update', 'snap-refresh', 'brew-update', 'mas-upgrade',
]);

type Translate = (key: string, fallback: string) => string;

/** «Actualizar todo» llegó a dejar C: con 0,03 GB y programas rotos. Si no
 *  se puede medir el disco, no se molesta con un aviso. */
export async function confirmLowDisk(actionId: string, t: Translate, limitGb = LOW_DISK_GB): Promise<boolean> {
    if (limitGb <= 0 || !BULK_UPDATE_IDS.has(actionId)) return true;
    const free = await api.systemDriveFreeBytes().catch(() => null);
    if (free === null || free >= limitGb * 1024 ** 3) return true;
    return window.confirm(t('deps.lowDiskConfirm', 'Solo quedan {free} GB libres en el disco del sistema. Actualizar todo puede llenarlo y dejar programas a medias. ¿Quieres continuar?')
        .replace('{free}', (free / 1024 ** 3).toFixed(1)));
}
