/**
 * Integración con Windows en Ajustes: las extensiones de la terminal, la
 * terminal predeterminada y las órdenes de «Ejecutar» y «Abrir con WTerminal».
 * Lógica pura, probada en `scripts/test-frontend-logic.mjs`; lo que toca el
 * registro está en `platform/script_associations.rs`.
 */
import type { DefaultTerminalChoice, ScriptAssociation } from './types';

export type AssociationVerb = 'run' | 'open' | 'default';
export const ASSOCIATION_VERBS: readonly AssociationVerb[] = ['run', 'open', 'default'];

/** El elemento de `windows_integration_item_set` / `wterminal integration set`. */
export function associationItem(ext: string, verb: AssociationVerb): string {
    return `assoc.${ext.replace(/^\.+/u, '').toLowerCase()}.${verb}`;
}

/** Lo mismo para todas las extensiones de un grupo a la vez. */
export function associationGroupItem(group: string, verb: AssociationVerb): string {
    return `assoc-group.${group}.${verb}`;
}

export function associationChecked(row: ScriptAssociation, verb: AssociationVerb): boolean {
    return verb === 'run' ? row.run : verb === 'open' ? row.open : row.defaultRun;
}

/** El doble clic de `.bat` y `.cmd` es el de la terminal predeterminada: sin
 *  Windows 11 22H2 no se puede cambiar. */
export function associationLocked(row: ScriptAssociation, verb: AssociationVerb): boolean {
    return verb === 'default' && !row.defaultAvailable;
}

const ASSOCIATION_GROUP_LABELS: Record<string, string> = {
    shells: 'Shells',
    windows: 'Windows',
    scripting: 'Lenguajes de scripts',
    jvm: 'Java y la JVM',
    compiled: 'Lenguajes que se compilan',
    functional: 'Lenguajes funcionales y lógicos',
    math: 'Cálculo y estadística',
    databases: 'Bases de datos',
    tools: 'Herramientas de construcción',
    machines: 'Máquinas virtuales y WSL',
    custom: 'Las que añades tú',
};

export type GroupState = 'all' | 'some' | 'none';

export interface AssociationGroup {
    id: string;
    /** Clave y texto de fábrica del nombre. */
    label: [string, string];
    rows: ScriptAssociation[];
    /** Cuántas tienen «Ejecutar en WTerminal». */
    active: number;
    /** Las que tienen cada verbo, sin contar las que no se pueden cambiar. */
    state: Record<AssociationVerb, GroupState>;
}

function groupState(rows: ScriptAssociation[], verb: AssociationVerb): GroupState {
    const switchable = rows.filter((row) => !associationLocked(row, verb));
    const on = switchable.filter((row) => associationChecked(row, verb)).length;
    if (on === 0) return 'none';
    return on === switchable.length ? 'all' : 'some';
}

/** Las extensiones por grupos, en el orden de la tabla. Con `query`, solo las
 *  que tienen cada palabra en la extensión, en el lenguaje o en el grupo. */
export function groupAssociations(
    rows: ScriptAssociation[],
    query = '',
    groupName: (group: string) => string = (group) => ASSOCIATION_GROUP_LABELS[group] ?? group
): AssociationGroup[] {
    const words = query.toLowerCase().split(/\s+/u).filter(Boolean);
    const groups = new Map<string, ScriptAssociation[]>();
    for (const row of rows) {
        const text = `.${row.ext} ${row.name} ${groupName(row.group)}`.toLowerCase();
        if (!words.every((word) => text.includes(word))) continue;
        const group = groups.get(row.group);
        if (group) group.push(row);
        else groups.set(row.group, [row]);
    }
    return [...groups].map(([id, found]) => ({
        id,
        label: associationGroupLabel(id),
        rows: found,
        active: found.filter((row) => row.run).length,
        state: {
            run: groupState(found, 'run'),
            open: groupState(found, 'open'),
            default: groupState(found, 'default'),
        },
    }));
}

export function associationGroupLabel(group: string): [string, string] {
    return [`settings.assocGroup.${group}`, ASSOCIATION_GROUP_LABELS[group] ?? group];
}

/** Quién la abre ahora con doble clic: su nombre, o clave y texto de fábrica. */
export function associationOpener(row: ScriptAssociation): string | [string, string] {
    switch (row.opener) {
        case 'wterminal': return 'WTerminal';
        case 'console': return ['settings.assocOpenerConsole', 'Windows, en una consola'];
        case 'other': return row.openerName || ['settings.assocOpenerUnknown', 'otra aplicación'];
        default: return ['settings.assocOpenerAsk', 'Windows pregunta'];
    }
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
