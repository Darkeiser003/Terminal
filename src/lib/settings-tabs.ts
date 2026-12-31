// Las categorías de Ajustes, en su orden. Es la única lista: la usan el panel,
// «Restablecer», los avisos apagados, la guía y sus pruebas, así que un ajuste
// que cambie de sitio cambia en todos a la vez. Los ids no se renombran: los
// usan las pruebas y los enlaces (`settings-tab-<id>`).

export const SETTINGS_TABS = [
    { id: 'appearance', labelKey: 'settings.personalization', label: 'Personalización',
        descriptionKey: 'settings.tabHint.appearance', description: 'Colores, tema de la ventana, tamaños, botones, clic derecho y atajos.' },
    { id: 'terminal', labelKey: 'settings.terminal', label: 'Terminal',
        descriptionKey: 'settings.tabHint.terminal', description: 'Texto, órdenes, sugerencias al escribir, banner y alias.' },
    { id: 'ai', labelKey: 'settings.aiTab', label: 'IA',
        descriptionKey: 'settings.tabHint.ai', description: 'El chat, su historial, la ayuda cuando falla una orden y sus permisos.' },
    { id: 'environments', labelKey: 'settings.environmentsTab', label: 'Entornos',
        descriptionKey: 'settings.tabHint.environments', description: 'Qué shell se abre, cuáles salen en el menú y dónde se guarda lo que descargan.' },
    { id: 'programs', labelKey: 'settings.programs', label: 'Programas',
        descriptionKey: 'settings.tabHint.programs', description: 'Cambia la configuración de tus programas, también fuera de WTerminal.' },
    { id: 'behavior', labelKey: 'settings.application', label: 'Aplicación',
        descriptionKey: 'settings.tabHint.behavior', description: 'Idioma, arranque, carpetas, bajo consumo, red, actualizaciones y avisos.' },
    { id: 'system', labelKey: 'settings.integration', label: 'Integración',
        descriptionKey: 'settings.tabHint.system', description: 'Lo que WTerminal cambia en el sistema, sus permisos de administrador y los plugins.' },
    { id: 'profiles', labelKey: 'settings.profilesTab', label: 'Perfiles',
        descriptionKey: 'settings.tabHint.profiles', description: 'Guarda tu configuración en un archivo para llevarla a otro equipo.' },
    { id: 'about', labelKey: 'settings.about', label: 'Información',
        descriptionKey: 'settings.tabHint.about', description: 'Versión, actualizaciones, autores y dónde está tu configuración.' },
] as const;

export type SettingsTabId = (typeof SETTINGS_TABS)[number]['id'];

export function settingsTabLabel(id: SettingsTabId, t: (key: string, fallback: string) => string): string {
    const tab = SETTINGS_TABS.find((item) => item.id === id)!;
    return t(tab.labelKey, tab.label);
}

/** Qué hay en la pestaña, en una frase: la cabecera de Ajustes. */
export function settingsTabDescription(id: SettingsTabId, t: (key: string, fallback: string) => string): string {
    const tab = SETTINGS_TABS.find((item) => item.id === id)!;
    return t(tab.descriptionKey, tab.description);
}
