// Las capturas que el informe enseña en «Funciones» y «Ajustes», elegidas entre
// las que ya sacan las pruebas: «escenario/etiqueta» y lo que se ve en ella.
// Las demás siguen en su prueba, plegadas.

const tour = (tab) => [[`visual-tour/comfortable-ajustes-${tab}`, 'La pestaña en Ajustes']];

export const REPORT_CAPTURES = {
    functions: {
        instalacion: [
            ['installer/instalador-01-Instalación-de-WTerminal', 'El asistente, en tres pasos'],
            ['installer/instalador-03-Instalación-de-WTerminal', '1. Integración con Windows'],
            ['installer/instalador-04-Instalación-de-WTerminal', '2. Cómo arranca, por apartados'],
            ['installer/instalador-05-Instalación-de-WTerminal', '3. Qué instalar, todo opcional'],
            ['first-start/primer-arranque-guia-windows', 'Sin instalador, la guía del primer arranque pregunta lo mismo'],
            ['installer/desinstalador-02-Desinstalación-de-WTerminal', 'Al desinstalar, se elige qué más borrar'],
        ],
        pestanas: [
            ['pane-matrix/matriz-enfocada-3-a-4', 'Cuatro terminales a la vista'],
            ['busy-tabs/pestanas-ocupadas-aviso', 'Una orden larga avisa al terminar'],
            ['keep-work/pegar-pregunta', 'Antes de pegar varias líneas, las enseña'],
            ['keep-work/cerrar-ventana-pregunta', 'Antes de cerrar, dice qué se cortará'],
            ['keep-work/pestanas-recuperadas', 'Al volver a abrir, las pestañas con su nombre, color y división'],
        ],
        atajos: [
            ['shortcuts-all/ajustes-atajos', 'Cada atajo se graba en su campo'],
            ['terminal-links/enlaces-confirmacion', 'Ctrl+clic en un enlace de la salida: enseña a dónde lleva'],
        ],
        'paleta-de-comandos': [['command-palette/paleta-de-comandos-abierta', 'Cada acción, con su orden y su atajo']],
        'ordenes-y-alias': [
            ['internal-commands/internal-configuration-commands', 'Órdenes «:» y lo que contesta cada una'],
            ['compilar-desempaquetado/help-colores-saltos', 'La ayuda, con los créditos'],
            ['terminal-only/terminal-only-mode', 'El modo de terminal limpia, con el banner'],
        ],
        'marcas-de-orden': [['command-marks/marcas-powershell', 'La marca roja señala la orden que falló']],
        'entornos-y-shells': [
            ['admin-real/menu-entornos-estable', 'Las shells del equipo, por grupos'],
            ['fastfetch-matrix/fastfetch-wsl-Ubuntu-imagen', 'Una distribución de WSL'],
            ['admin-real/administrador-real-gsudo-powershell', 'PowerShell de administrador en una pestaña'],
        ],
        'entorno-y-dependencias': [
            ['visual-tour/comfortable-dependencias', 'Lo que se puede actualizar'],
            ['compilar-desempaquetado/dependencias-secciones-plegadas', 'El catálogo, por secciones'],
        ],
        'proyectos-y-github': [
            ['github-account/mi-github-con-sesion', 'Mi GitHub, con los repositorios de la cuenta'],
            ['github-account/mi-github-gestionar-codigo', '«Gestionar…»: el código de un repositorio'],
            ['import-suggestion/importar-sugerencia', 'Al entrar en un repositorio, ofrece añadirlo'],
        ],
        biblioteca: [
            ['visual-tour/comfortable-biblioteca', 'La carpeta de scripts, por tipos de archivo'],
            ['components-library-at-once/biblioteca-de-una-vez', 'Un script lanzado desde la Biblioteca'],
        ],
        explorador: [['compilar-desempaquetado/explorador-menu', 'El explorador con el menú de una carpeta']],
        'inteligencia-artificial': [
            ['notices/chat-de-ayuda', 'El chat lateral, con la orden que ha fallado'],
            ['ai-real/ia-real-claude', 'Claude Code en su propia pestaña'],
        ],
        configuracion: [
            ['installable-themes/temas-lista', 'Los temas de fábrica, con su vista previa'],
            ['installable-themes/temas-muelle-explorador-y-chat', 'Tema Muelle'],
            ['installable-themes/temas-puesto-de-mando-explorador-y-chat', 'Tema Puesto de mando'],
            ['installable-themes/temas-consola-retro-dos-terminales', 'Tema Consola retro'],
        ],
        'perfiles-y-plugins': [
            ['notices/aviso-profile-offer', 'Sin perfil guardado, ofrece hacer uno'],
            ['settings-search/ajustes-guardar-en-perfil', 'Al cambiar ajustes, ofrece guardarlos en el perfil'],
        ],
        idiomas: [
            ['ui-scale/escala-100-menu-idioma', 'El menú de idiomas'],
            ['visual-tour/compact-ajustes-appearance', 'La interfaz en inglés'],
        ],
    },
    settings: {
        personalizacion: [
            ...tour('appearance'),
            ['skin-editor/editor-pieza', 'El editor de temas, pieza a pieza'],
            ['accessibility/contraste-de-windows', 'La ventana con un tema de contraste de Windows'],
        ],
        terminal: [
            ...tour('terminal'),
            ['banner-image/banner-imagen-completo', 'Qué enseña el banner'],
            ['shell-assist/sugerencia-historial-pwsh', 'La sugerencia del historial, en morado'],
        ],
        ia: tour('ai'),
        entornos: [
            ...tour('environments'),
            ['toolchain-store/ajustes-entornos-y-descargas', 'La carpeta propia, con lo que ocupa cada caché'],
        ],
        programas: tour('programs'),
        aplicacion: tour('behavior'),
        integracion: tour('system'),
        perfiles: tour('profiles'),
        informacion: tour('about'),
    },
};

/** Las elegidas que hay en esta pasada, y en `missing` las que su prueba ya no
 * saca. Una prueba que no se ha pasado no cuenta como falta. */
export function reportCaptures(suites, chosen = REPORT_CAPTURES) {
    const scenarios = new Map(suites.flatMap((suite) => suite.scenarios).filter((scenario) => scenario.captures?.length).map((scenario) => [scenario.id, scenario]));
    const missing = [];
    const pick = ([where, text]) => {
        const at = where.indexOf('/');
        const scenario = scenarios.get(where.slice(0, at));
        if (!scenario) return [];
        const capture = scenario.captures.find(({ label }) => label === where.slice(at + 1));
        if (!capture) missing.push(where);
        return capture ? [{ label: text, file: capture.file, thumb: capture.thumb, folder: scenario.folder }] : [];
    };
    const shown = Object.fromEntries(Object.entries(chosen).map(([section, items]) =>
        [section, Object.fromEntries(Object.entries(items).map(([id, list]) => [id, list.flatMap(pick)]))]));
    return { shown, missing };
}
