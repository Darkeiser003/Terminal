/**
 * Integración con Windows en Ajustes (11-12): las asociaciones de scripts,
 * la terminal predeterminada y las órdenes de «Ejecutar» y «Abrir con
 * WTerminal». Lógica pura, probada en `scripts/test-frontend-logic.mjs`; lo
 * que toca el registro está en `platform/windows_shell_extras.rs`.
 */
import type { DefaultTerminalChoice, ScriptAssociation } from './types';

export type AssociationVerb = 'run' | 'open' | 'default';
export const ASSOCIATION_VERBS: readonly AssociationVerb[] = ['run', 'open', 'default'];

/** El elemento de `windows_integration_item_set` / `wterminal integration set`. */
export function associationItem(ext: string, verb: AssociationVerb): string {
    return `assoc.${ext.replace(/^\.+/u, '').toLowerCase()}.${verb}`;
}

export function associationChecked(row: ScriptAssociation, verb: AssociationVerb): boolean {
    return verb === 'run' ? row.run : verb === 'open' ? row.open : row.defaultRun;
}

/** El doble clic no se puede encender si el usuario eligió otra aplicación
 *  en «Abrir con › Siempre» (Windows no deja cambiarlo por programa); sí
 *  apagarlo si ya estaba. */
export function associationLocked(row: ScriptAssociation, verb: AssociationVerb): boolean {
    return verb === 'default' && !row.defaultAvailable && !row.defaultRun;
}

const DEFAULT_TERMINAL_LABELS: Record<DefaultTerminalChoice, [string, string]> = {
    windows: ['settings.defaultTerminalWindows', 'que decida Windows'],
    conhost: ['settings.defaultTerminalConhost', 'la consola de Windows (conhost)'],
    'windows-terminal': ['settings.defaultTerminalWt', 'Windows Terminal'],
    'windows-terminal-dev': ['settings.defaultTerminalWtDev', 'Windows Terminal Dev'],
    wterminal: ['settings.defaultTerminalWterminal', 'WTerminal'],
    other: ['settings.defaultTerminalOther', 'otra terminal'],
    unsupported: ['settings.defaultTerminalUnsupported', 'no disponible en este sistema'],
};

/** Clave y texto de fábrica de la terminal predeterminada que hay ahora. */
export function defaultTerminalLabel(choice: DefaultTerminalChoice | string): [string, string] {
    return DEFAULT_TERMINAL_LABELS[choice as DefaultTerminalChoice] ?? DEFAULT_TERMINAL_LABELS.other;
}

export interface RunCommand {
    ext: string;
    template: string;
}

/** `scriptRunCommands`: las líneas `ext=orden {file}` que valen y las que se
 *  ignorarán, con las mismas reglas que `open_contract::parse_run_overrides`. */
export function parseRunCommands(text: string): { valid: RunCommand[]; invalid: string[] } {
    const valid: RunCommand[] = [];
    const invalid: string[] = [];
    for (const raw of text.split(/\r?\n/u)) {
        const line = raw.trim();
        if (!line || line.startsWith('#')) continue;
        const at = line.indexOf('=');
        const ext = at < 0 ? '' : line.slice(0, at).trim().replace(/^\.+/u, '').toLowerCase();
        const template = at < 0 ? '' : line.slice(at + 1).trim();
        if (ext && ext.length <= 16 && /^[a-z0-9]+$/u.test(ext) && template) {
            valid.push({ ext, template });
        } else {
            invalid.push(line);
        }
    }
    return { valid, invalid };
}

/** Cómo quedará una plantilla con `{file}` (la ruta va citada; sin `{file}`,
 *  al final), con las comillas de PowerShell, para enseñarla en Ajustes. */
export function templatePreview(template: string, file: string): string {
    const quoted = `'${file.replaceAll("'", "''")}'`;
    const trimmed = template.trim();
    if (!trimmed) return '';
    return trimmed.includes('{file}') ? trimmed.replaceAll('{file}', quoted) : `${trimmed} ${quoted}`;
}
