// Los pasos de las guías (21-11; ampliadas el 04-12). Cada uno con su texto
// de fábrica en español (las traducciones van en `firstSteps.<id>.*` y
// `firstSteps.advanced.<id>.*`) y, si habla de un botón, el selector que lo
// resalta.
//
// - La básica sale sola en el primer arranque: lo justo para ubicarse, con
//   los atajos más útiles.
// - La avanzada (04-12, Romen: «un tutorial avanzado, opcional, que explique
//   con mucho más detalle comandos, usos, ajustes, apps») se abre desde el
//   último paso de la básica, Ajustes › Aplicación o la paleta. Enseña las
//   órdenes internas para copiarlas y ofrece abrir cada herramienta.
//
// Los textos llevan los atajos como `{shortcutNewTab}`: se rellenan con los
// que tiene el usuario (`fillShortcuts`), así que si los cambia la guía
// enseña los suyos.

export type GuideKind = 'basic' | 'advanced';

import type { SettingsTabId } from './settings-tabs';

/** Panel que abre el botón de un paso (`winslim:open-panel`). */
export interface StepAction {
    panel: 'deps' | 'scripts' | 'projects' | 'settings';
    /** Pestaña de Ajustes, si el panel es `settings`. */
    section?: SettingsTabId;
    /** Apartado de esa pestaña (su `data-testid`). */
    heading?: string;
    labelKey: string;
    label: string;
}

export interface FirstStep {
    id: string;
    title: string;
    text: string;
    /** Selector CSS del botón que se resalta, si está a la vista. */
    target?: string;
    /** Órdenes internas que el paso enseña y se pueden copiar (no se
     *  traducen: son lo que se escribe). */
    commands?: readonly string[];
    /** Botón que abre la herramienta de la que habla el paso. */
    action?: StepAction;
}

export const FIRST_STEPS: readonly FirstStep[] = [
    {
        id: 'welcome',
        title: 'Bienvenido a WTerminal',
        text: 'Unos pasos rápidos para ubicarte. Intro o → avanzan, ← vuelve y Esc los salta. Puedes volver a verlos cuando quieras desde Ajustes › Aplicación o la paleta de comandos, y al final hay una guía avanzada con todo en detalle.',
    },
    // Solo en una copia sin instalar que aún no lo ha preguntado (`windowsChoices`).
    {
        id: 'windows',
        title: 'WTerminal y Windows',
        text: 'Esta copia no se ha instalado y todavía no ha cambiado nada en Windows. Deja marcado lo que quieras activar. Si saltas la guía, no se cambia nada; todo está también en Ajustes › Integración.',
    },
    {
        id: 'tabs',
        title: 'Pestañas',
        text: 'El botón + ({shortcutNewTab}) abre otra pestaña en la carpeta donde estás; {shortcutCloseTab} o el clic central la cierran y {shortcutNextTab} pasa a la siguiente. El menú de cada pestaña permite dividirla, renombrarla o darle color.',
        target: '.tab-new',
    },
    {
        id: 'shells',
        title: 'Shells y REPL',
        text: 'Aquí cambias la shell de la pestaña (cmd, PowerShell, Git Bash, WSL…) o abres un REPL (Python, Node…) sin cerrarla. Escribe para buscar.',
        target: '.env-select',
    },
    {
        id: 'explorer',
        title: 'Explorador de archivos',
        text: 'El panel lateral sigue la carpeta de la terminal: doble clic abre un archivo y su menú crea, renombra o lleva la terminal a otra carpeta. {shortcutToggleExplorer} lo muestra u oculta.',
        target: '.explorer',
    },
    {
        id: 'palette',
        title: 'Paleta de comandos',
        text: '{shortcutCommandPalette} abre la paleta: busca cualquier acción o ajuste por su nombre y ejecútalo con Intro. Si no recuerdas dónde está algo, empieza por aquí.',
    },
    {
        id: 'shortcuts',
        title: 'Atajos que ahorran tiempo',
        text: 'Buscar en la salida: {shortcutSearchTerminal}. Buscar en las órdenes que ya ejecutaste: {shortcutSearchHistory}. Saltar entre órdenes: {shortcutPreviousCommand} y {shortcutNextCommand}. Letra más grande o más pequeña: {shortcutTerminalFontUp} y {shortcutTerminalFontDown}. Todos se cambian en Ajustes › Personalización.',
    },
    {
        id: 'commands',
        title: 'Órdenes internas',
        text: 'Lo que empieza por «:» lo atiende WTerminal y no llega a la shell. :help enseña la ayuda, :panes 2 pone dos terminales a la vista, :style cambia los colores y :set cambia cualquier ajuste sin abrir Ajustes.',
    },
    {
        id: 'catalog',
        title: 'Entorno y dependencias',
        text: 'Instala, actualiza o comprueba programas con un clic. Cada acción enseña la orden real antes de ejecutarla, y las que necesitan administrador lo avisan.',
        target: '[data-testid="toolbar-dependencies"]',
    },
    {
        id: 'ai',
        title: 'Chat con IA',
        text: 'El chat lateral ({shortcutToggleAgentChat}) pregunta a tu IA sin salir de la terminal; si una orden falla, puede proponerte el arreglo.',
        target: '[data-testid="toolbar-agent-chat"]',
    },
    {
        id: 'settings',
        title: 'Ajustes y avisos',
        text: 'Todo se configura aquí. Los avisos que cierres con «No volver a mostrar» se recuperan en Ajustes › Aplicación. Si quieres más, la guía avanzada explica órdenes, paneles, ajustes y herramientas con detalle.',
        target: '[data-testid="toolbar-settings"]',
    },
];

export const ADVANCED_STEPS: readonly FirstStep[] = [
    {
        id: 'intro',
        title: 'Guía avanzada',
        text: 'Aquí va todo con más detalle: órdenes internas, atajos, paneles, ajustes y las herramientas que trae WTerminal. Cada paso tiene a mano lo que explica: órdenes que puedes copiar y botones que abren la herramienta. Esc la cierra; si la dejas a medias, sigue donde estabas.',
    },
    {
        id: 'panes',
        title: 'Pestañas y terminales a la vista',
        text: '{shortcutNewTab} abre una pestaña, {shortcutCloseTab} la cierra y {shortcutNextTab} y {shortcutPreviousTab} cambian entre ellas. :panes 2, 3 o 4 pone varias pestañas a la vista a la vez sin cerrar ninguna; {shortcutPaneLeft}, {shortcutPaneRight}, {shortcutPaneUp} y {shortcutPaneDown} mueven el foco entre ellas, y :panes 1 vuelve a una sola.',
        target: '.tab-new',
        commands: [':panes 2', ':panes 4', ':panes cycle', ':panes 1'],
    },
    {
        id: 'shells',
        title: 'Shells, REPL y WSL',
        text: 'La lista de la barra junta las shells (cmd, PowerShell, Git Bash), las distros de WSL con su shell, los intérpretes (Python, Node, Ruby…), Docker y Android. Desde la terminal, :shell list las enseña, :shell <nombre> cambia la de la pestaña y :repl <nombre> abre un intérprete en otra. :reload vuelve a buscar lo que acabes de instalar.',
        target: '.env-select',
        commands: [':shell list', ':shell powershell', ':repl python', ':reload'],
    },
    {
        id: 'internal',
        title: 'Órdenes internas',
        text: 'Todo lo que empieza por «:» lo atiende WTerminal y no llega a la shell. :help enseña la ayuda completa y :alias tus alias. :panel abre Dependencias, Proyectos, la Biblioteca o Ajustes, :chat muestra el chat con IA y :explorer-here abre la carpeta actual en el Explorador de Windows.',
        commands: [':help', ':alias', ':panel deps', ':chat', ':explorer-here'],
    },
    {
        id: 'set',
        title: 'Ajustes desde la terminal',
        text: ':set list enseña todos los ajustes sencillos con su valor, y :set list <texto> solo los que lo contienen. :set <ajuste> <valor> lo cambia al momento, sin abrir Ajustes. :terminal list hace lo mismo con la letra, el cursor, el interlineado y el historial, y :style, :font y :language cambian el estilo, la fuente y el idioma.',
        commands: [':set list', ':set list banner', ':terminal list', ':style list', ':font list', ':language list'],
    },
    {
        id: 'banner',
        title: 'El banner de inicio',
        text: 'Al abrir una pestaña, WTerminal enseña los datos del equipo: sistema, CPU, memoria, discos… :banner list enseña los campos, :banner hide <campo> y :banner show <campo> los quitan o los ponen, y :banner preset compact lo deja en lo justo. También se elige en Ajustes › Terminal.',
        commands: [':banner list', ':banner hide gpu', ':banner preset compact', ':banner preset full'],
        action: { panel: 'settings', section: 'terminal', labelKey: 'firstSteps.action.settingsTerminal', label: 'Abrir Ajustes › Terminal' },
    },
    {
        id: 'marks',
        title: 'Marcas de orden',
        text: 'Cada orden que ejecutas queda marcada en el margen, y las que fallan se distinguen. {shortcutPreviousCommand} y {shortcutNextCommand} saltan de una a otra, puedes copiar solo la salida de una orden, y si una tarda mucho WTerminal te avisa al terminar.',
    },
    {
        id: 'search',
        title: 'Buscar, copiar y enlaces',
        text: '{shortcutSearchTerminal} busca en todo lo que ha salido en la terminal y {shortcutSearchHistory} en las órdenes que ya ejecutaste. Con texto seleccionado, el menú del clic derecho lo copia o lo busca, y Ctrl+clic en un enlace lo abre después de confirmarlo.',
    },
    {
        id: 'explorer',
        title: 'Explorador de archivos',
        text: 'El panel lateral sigue la carpeta de la terminal. Desde su menú creas, renombras, copias, pegas o mandas a la papelera, y llevas la terminal a otra carpeta. {shortcutToggleExplorer} lo muestra u oculta.',
        target: '.explorer',
        commands: [':explorer-here'],
    },
    {
        id: 'deps',
        title: 'Entorno y dependencias',
        text: 'El catálogo sabe qué tienes instalado y qué falta: lenguajes, compiladores, gestores de paquetes, bases de datos, WSL… Cada acción enseña la orden exacta antes de ejecutarla en una pestaña visible, lo que necesita administrador usa gsudo, y las herramientas van a la carpeta propia, que se gestiona en Ajustes › Entornos.',
        target: '[data-testid="toolbar-dependencies"]',
        commands: [':panel deps'],
        action: { panel: 'deps', labelKey: 'firstSteps.action.deps', label: 'Abrir Entorno y dependencias' },
    },
    {
        id: 'library',
        title: 'Biblioteca y LTools',
        text: 'Tus scripts y las LTools, herramientas listas para usar, en un solo panel: se ejecutan con un clic, con argumentos o como administrador. Las que fijes también salen en la paleta de comandos para tenerlas a mano.',
        target: '[data-testid="toolbar-library"]',
        commands: [':ltools'],
        action: { panel: 'scripts', labelKey: 'firstSteps.action.library', label: 'Abrir la Biblioteca' },
    },
    {
        id: 'projects',
        title: 'Proyectos y GitHub',
        text: 'Tus repositorios de GitHub y las copias que tienes en el equipo. Con gh conectado clonas, descargas cambios, creas ramas y commits, abres pull requests e issues y miras las ejecuciones de Actions. Cada botón dice qué orden usa y dónde actúa.',
        target: '[data-testid="toolbar-projects"]',
        action: { panel: 'projects', labelKey: 'firstSteps.action.projects', label: 'Abrir Proyectos' },
    },
    {
        id: 'ai',
        title: 'Inteligencia artificial',
        text: 'Las IA de terminal (Claude Code, Gemini, Codex, Qwen…) se abren como un entorno más desde la lista de shells. El chat lateral ({shortcutToggleAgentChat}) habla con la que elijas, y si una orden falla te propone el arreglo. Con tu permiso, las IA también pueden manejar WTerminal; en Ajustes › IA decides qué pueden hacer.',
        target: '[data-testid="toolbar-agent-chat"]',
        commands: [':chat'],
        action: { panel: 'settings', section: 'ai', labelKey: 'firstSteps.action.settingsAi', label: 'Abrir Ajustes › IA' },
    },
    {
        id: 'settings',
        title: 'Ajustes que conviene conocer',
        text: 'Personalización: temas, botones, clic derecho y atajos. Terminal: letra, cursor, sugerencias, banner y alias. IA: el chat y sus permisos. Entornos: qué shell se abre, la detección y tu carpeta propia. Programas: cmd, PowerShell y Git. Aplicación: idioma, actualizaciones y avisos. Integración: PATH, menús del Explorador y administrador. Perfiles: guardar y recuperar todo.',
        target: '[data-testid="toolbar-settings"]',
        action: { panel: 'settings', section: 'appearance', heading: 'settings-shortcuts', labelKey: 'firstSteps.action.settingsShortcuts', label: 'Abrir Ajustes › Personalización' },
    },
    {
        id: 'modes',
        title: 'Modos y perfiles',
        text: '{shortcutToggleTerminalOnly} deja solo la terminal, sin barras ni paneles. {shortcutUiScaleUp} y {shortcutUiScaleDown} agrandan o achican toda la interfaz. El modo de bajo consumo aligera la app en equipos modestos, y un perfil portable guarda todo tu WTerminal (ajustes, atajos, temas) para llevarlo a otro equipo, desde Ajustes › Perfiles.',
        action: { panel: 'settings', section: 'system', labelKey: 'firstSteps.action.settingsSystem', label: 'Abrir Ajustes › Integración' },
    },
    {
        id: 'done',
        title: 'Ya lo tienes',
        text: ':help en cualquier pestaña tiene la ayuda completa, y la paleta ({shortcutCommandPalette}) encuentra cualquier acción o ajuste por su nombre. Esta guía sigue en Ajustes › Aplicación y en la paleta de comandos.',
        commands: [':help'],
    },
];

/** Los pasos de cada guía. `askWindows`: queda por preguntar qué hacer con Windows. */
export function guideSteps(guide: GuideKind, askWindows = false): readonly FirstStep[] {
    if (guide === 'advanced') return ADVANCED_STEPS;
    return askWindows ? FIRST_STEPS : FIRST_STEPS.filter((step) => step.id !== 'windows');
}

/** Clave de catálogo del título o el texto de un paso. */
export function stepKey(guide: GuideKind, id: string, field: 'title' | 'text'): string {
    return guide === 'advanced' ? `firstSteps.advanced.${id}.${field}` : `firstSteps.${id}.${field}`;
}

/** `{shortcutNewTab}` → el atajo que tiene el usuario, ya formateado
 *  (`Ctrl+Shift+T`). Si lo dejó vacío, `missing` («sin atajo»), y si iba solo
 *  entre paréntesis se van con él. Lo que no es un atajo se queda como está. */
export function fillShortcuts(
    text: string,
    shortcuts: Record<string, unknown>,
    format: (raw: string) => string,
    missing: string,
): string {
    const shown = (name: string): string => format(String(shortcuts[name] ?? ''));
    return text
        .replace(/\s*\u200f?\(\{(shortcut[A-Za-z0-9]+)\}\)/gu, (whole, name: string) => name in shortcuts && !shown(name) ? '' : whole)
        .replace(/\{(shortcut[A-Za-z0-9]+)\}/gu, (whole, name: string) => name in shortcuts ? shown(name) || missing : whole);
}

/** Los atajos que nombra un texto (`{shortcutNewTab}` → `shortcutNewTab`). */
export function shortcutPlaceholders(text: string): string[] {
    return [...text.matchAll(/\{(shortcut[A-Za-z0-9]+)\}/gu)].map((match) => match[1]);
}

/** Evento de ventana que abre una guía (Ajustes y la paleta); `detail.guide`
 *  dice cuál, la básica si no dice nada. */
export const FIRST_STEPS_OPEN_EVENT = 'wterminal-open-first-steps';

/** Si la guía debe salir sola al arrancar. En las E2E no, salvo en la del
 *  primer arranque (`e2eFirstSteps`), que comprueba justo eso. */
export function shouldAutoShowFirstSteps(
    showFirstSteps: boolean | undefined,
    e2eTesting: boolean,
    e2eFirstSteps = false,
): boolean {
    return (!e2eTesting || e2eFirstSteps) && showFirstSteps !== false;
}

/** Abre una guía desde cualquier sitio. */
export function openFirstSteps(guide: GuideKind = 'basic'): void {
    if (typeof window !== 'undefined') {
        window.dispatchEvent(new CustomEvent(FIRST_STEPS_OPEN_EVENT, { detail: { guide } }));
    }
}
