import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(fileURLToPath(new URL('..', import.meta.url)));
const read = (file) => readFileSync(resolve(root, file), 'utf8');

const backend = read('src-tauri/src/packages/ltools.rs');
const api = read('src/lib/api.ts');
const panel = read('src/components/ScriptsPanel.svelte');
const settingsPanel = read('src/components/SettingsPanel.svelte');
const selection = read('src/lib/ltools-selection.ts');
const catalog = JSON.parse(read('src-tauri/config/project-catalog.json'));

assert.match(backend, /ltools-actions-v1/);
assert.match(backend, /"actions"\.to_string\(\)/);
assert.match(backend, /"list"\.to_string\(\)/);
assert.match(backend, /"--format"\.to_string\(\)/);
assert.match(backend, /args\.splice\(0\.\.0, \["--lang"\.to_string\(\), language\.to_string\(\)\]\)/);
assert.match(backend, /action\.executable/);
assert.match(backend, /action\.args/);
assert.match(backend, /action\.shell == "none"/);
assert.match(backend, /requirements_available/);
assert.match(backend, /quick: bool/);
assert.match(backend, /optional_safe_text/);
assert.match(backend, /short_label/);
assert.match(backend, /action_key/);
assert.match(backend, /scope/);
assert.match(backend, /operation/);
assert.match(backend, /run_ltools_command_owned/);
assert.match(backend, /SUPPORTED_LANGUAGES/);
assert.match(backend, /--lang/);
assert.match(backend, /quote_for_shell/);
assert.match(backend, /descarta_acciones_que_podrian_inyectar_otra_shell/);
assert.match(backend, /LTOOLS_PATH/);
assert.match(backend, /discovery_directories/);
assert.match(backend, /is_supported_filename/);
assert.match(backend, /-linux-/);
assert.match(backend, /appimage/);

assert.match(api, /ltools_actions_list/);
assert.match(api, /listLToolsActions = \(language\?: string\)/);
assert.match(api, /ltools_action_run/);
assert.match(panel, /loadLToolsSelection/);
assert.match(selection, /lterminal\.ltools\.quick-actions\.v1/);
assert.match(panel, /runLToolsAction/);
assert.match(settingsPanel, /async function openLToolsConfiguration/);
assert.match(settingsPanel, /await saveDraft\(\)/,
    'Configurar desde Ajustes debe guardar la activación antes de abrir la Biblioteca');
assert.match(settingsPanel, /ltoolsEnabledAfterSave/,
    'Configurar desde Ajustes debe comprobar que la activación quedó persistida');
assert.match(settingsPanel, /disabled=\{saving\} onclick=\{\(\) => void openLToolsConfiguration\(\)\}/,
    'la acción de configuración no debe competir con un guardado en curso');
assert.match(panel, /Obtener LTools/);
assert.match(panel, /installLTools/);
assert.match(panel, /ltoolsReleaseAsset/);
assert.match(panel, /requirementsAvailable/);
assert.match(selection, /reconcileLToolsSelection/);
assert.match(selection, /knownIds/);
assert.match(selection, /newRecommended/);
assert.doesNotMatch(selection, /MAX_PINNED_LTOOLS_ACTIONS/);
assert.doesNotMatch(panel, /DEFAULT_LTOOLS_ACTIONS/);
assert.match(panel, /scripts-ltools-selection-count/);
assert.match(panel, /filteredLToolsActions/);
assert.match(panel, /ltoolsActionLabel/);
assert.match(panel, /scripts\.ltools\.filterPlaceholder/);
assert.match(panel, /scripts-file-section-title/);
// El título de la sección no repite el del desplegable «Tipos de archivo».
assert.match(panel, /data-testid="scripts-file-section-title">\s*\{app\.t\('scripts\.filesSection'/);
assert.match(panel, /data-testid="scripts-ltools-filter"/);
assert.match(panel, /data-testid="scripts-ltools-action"/);
assert.match(panel, /data-testid="scripts-ltools-run"/);
// 20-12: Tools ya no va anclado de fábrica (solo el perfil); LTools se
// instala desde la Biblioteca consultando el repositorio, sin anclarlo.
assert.deepEqual(catalog.repositories, []);
assert.match(panel, /lookupProject\('Darkeiser003\/Tools'\)/);
// La terminal debe aguantar los cambios de Tools sin tocarse: acciones con
// otra forma se descartan una a una, un catálogo largo se recorta, gana la
// copia más reciente y la salida grande del CLI se lee sin bloquearlo.
assert.match(backend, /una_accion_mal_formada_no_deja_sin_las_demas/);
assert.match(backend, /un_catalogo_mas_largo_que_el_tope_se_recorta_en_vez_de_rechazarse/);
assert.match(backend, /los_campos_nuevos_del_catalogo_se_ignoran/);
assert.match(backend, /fn order_candidates\(/);
assert.match(backend, /CATALOG_TIMEOUT/);
assert.doesNotMatch(backend, /supera el límite de acciones permitido/);
assert.match(read('src-tauri/src/infrastructure/process.rs'), /fn drain_in_background\(/);
assert.match(read('src-tauri/src/infrastructure/process.rs'), /una_salida_mayor_que_la_tuberia_llega_entera_y_sin_timeout/);

const liveE2e = read('scripts/test-ltools-e2e.mjs');
const smokeE2e = read('tests/e2e/smoke.mjs');
const reportVerifier = read('scripts/verify-e2e-report.mjs');
assert.match(liveE2e, /E2E_LTOOLS_ONLY/);
assert.match(smokeE2e, /E2E_LTOOLS_SETTINGS_ROUTE_ONLY/);
assert.match(smokeE2e, /ltools-settings-route/);
assert.match(liveE2e, /E2E_LTOOLS_INTEGRATION/);
assert.match(liveE2e, /LTOOLS_PATH/);
assert.match(liveE2e, /e2eCandidates/);
assert.match(liveE2e, /existsSync/);
assert.match(liveE2e, /SKIP: E2E LTools omitida/);
assert.match(liveE2e, /'wtools-cli\.exe'/, 'la E2E real debe encontrar el CLI que publica WTools');
assert.match(smokeE2e, /\? \['wtools-cli\.exe'/, 'el smoke debe consultar wtools-cli.exe');
assert.match(smokeE2e, /missingPickerIds/, 'la E2E real exige que se vean todas las acciones compatibles');
assert.match(smokeE2e, /findFreePort/);
assert.match(smokeE2e, /createServer/);
assert.match(smokeE2e, /nativeResizeSupported/);
assert.match(smokeE2e, /native-resize-skipped/);
assert.match(smokeE2e, /executionCompleted/);
assert.match(smokeE2e, /resultPromptVisible/);
assert.match(smokeE2e, /selectionStorageVerified/);
assert.match(smokeE2e, /unexpectedPickerIds/);
assert.match(smokeE2e, /catalogMatch: true/);
assert.doesNotMatch(smokeE2e, /selectedAfterToggle\.length\s*>\s*compatibleCount/);
assert.match(reportVerifier, /ltools-catalog-integration/);

// Permite probar el CLI real sin convertirlo en una dependencia obligatoria
// del checkout. Las builds/CI pueden pasar LTOOLS_TEST_BINARY; el check local
// sigue siendo reproducible cuando LTools aún no está instalado.
const liveBinary = process.env.LTOOLS_TEST_BINARY;
if (liveBinary && existsSync(liveBinary)) {
    const liveEnvironment = {
        ...process.env,
        // La release Linux se distribuye como AppImage. En hosts de auditoría
        // mínimos puede no estar cargado FUSE; el modo oficial de AppImage
        // conserva la misma aplicación y evita confundir ese detalle del host
        // con un fallo del contrato LTools.
        ...(liveBinary.toLowerCase().endsWith('.appimage')
            ? { APPIMAGE_EXTRACT_AND_RUN: '1' }
            : {}),
    };
    const result = spawnSync(liveBinary, ['actions', 'list', '--format', 'json'], {
        encoding: 'utf8',
        timeout: 7000,
        env: liveEnvironment,
    });
    assert.equal(result.status, 0, result.stderr || 'El CLI de LTools terminó con error.');
    const live = JSON.parse(result.stdout);
    assert.equal(live.schema, 'ltools-actions-v1');
    assert.ok(Array.isArray(live.actions) && live.actions.length > 0);
    assert.ok(live.actions.some((action) => action.target === 'none'));
    assert.ok(live.actions.every((action) => typeof action.id === 'string' && Array.isArray(action.args)));
    console.log(`CLI LTools real verificado: ${live.actions.length} acciones publicadas.`);
}

console.log('Contrato LTools verificado: catálogo, selección, validación, ejecución visible y proyecto oficial.');
