/** Utilidades puras de idioma e identidad compartidas por todos los paneles.
 * Mantenerlas aquí evita que cada vista fije por su cuenta el español o una
 * de las dos marcas de la aplicación. */

function safeLocale(locale?: string): string {
    const candidate = locale?.trim();
    if (!candidate || candidate === 'auto') return 'en';
    try {
        // Obliga al motor a validar el identificador antes de que llegue a las
        // búsquedas y ordenaciones reactivas de la interfaz.
        return Intl.getCanonicalLocales(candidate)[0] ?? 'en';
    } catch {
        return 'en';
    }
}

export function foldLocalized(value: string, locale?: string): string {
    return value.normalize('NFKC').toLocaleLowerCase(safeLocale(locale));
}

export function includesLocalized(value: string, query: string, locale?: string): boolean {
    return foldLocalized(value, locale).includes(foldLocalized(query.trim(), locale));
}

export function compareLocalized(left: string, right: string, locale?: string): number {
    return left.localeCompare(right, safeLocale(locale), {
        sensitivity: 'base',
        numeric: true,
    });
}

/** Traduce los mensajes que redacta Rust con las frases de
 * `locales/messages/`: `{}` es lo que rellena cada mensaje, que a su vez puede
 * ser otro («No se pudo leer X: la carpeta ya no existe»). */
export function messageTranslator(phrases: Record<string, string>): (text: string) => string {
    const templates = Object.keys(phrases)
        .filter((phrase) => phrase.includes('{}'))
        // La más concreta primero: «{}; …» también encaja con las demás.
        .sort((left, right) => right.length - left.length)
        .map((phrase) => ({
            pattern: new RegExp(`^${phrase.split('{}').map((part) => part.replace(/[.*+?^${}()|[\]\\]/gu, '\\$&')).join('([\\s\\S]*?)')}$`, 'u'),
            english: phrases[phrase].split('{}'),
        }));
    const translate = (text: string): string => {
        if (Object.hasOwn(phrases, text)) return phrases[text];
        for (const { pattern, english } of templates) {
            const found = pattern.exec(text);
            if (found) return english.map((part, index) => part + (index + 1 < english.length ? translate(found[index + 1]) : '')).join('');
        }
        return text;
    };
    return translate;
}

/** Los textos de una respuesta de Rust que se enseñan tal cual. */
const SHOWN_FIELD = /^(?:message|error|reason|note|notes|detail|label|description|role|warnings?)$/u;

export function translateMessages<T>(value: T, translate: (text: string) => string, field = ''): T {
    if (typeof value === 'string') return (SHOWN_FIELD.test(field) ? translate(value) : value) as T;
    if (Array.isArray(value)) return value.map((item) => translateMessages(item, translate, field)) as T;
    if (!value || typeof value !== 'object') return value;
    return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, translateMessages(item, translate, key)])) as T;
}

/** Adapta textos compartidos a la identidad real de la build. Los reemplazos
 * largos van primero para no convertir “WTerminal Projects” en “LTerminals”. */
export function platformBrandText(text: string, platform?: string, appName?: string): string {
    if (platform === 'windows') {
        const name = appName || 'WTerminal';
        return text
            .replaceAll('LTerminal Projects', 'WTerminal Projects')
            .replaceAll('WinSlim Projects', 'WTerminal Projects')
            .replaceAll('WinSlim Terminal', name)
            .replaceAll('WinSlimTerminal', name)
            .replaceAll('winslim://', 'wterminal://')
            .replaceAll('WinSlim', 'WTerminal')
            .replaceAll('LTerminal', name);
    }

    if (platform === 'linux' || platform === 'macos') {
        const name = appName || 'LTerminal';
        return text
            .replaceAll('WTerminal Projects', `${name} Projects`)
            .replaceAll('WTerminal', name);
    }

    return text;
}
