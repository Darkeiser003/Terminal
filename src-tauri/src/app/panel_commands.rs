//! Los comandos de los dos paneles laterales: Scripts y Explorador.
//!
//! Port de los canales `scripts:*` y `explorer:*` de `electron/main.js`.
//!
//! Regla que atraviesa todo el módulo: el frontend nunca manda una ruta que el
//! backend no le haya dado antes. Lo que se ejecuta, se abre o se borra tiene
//! que estar en la lista blanca del último escaneo (`visible_item`), dentro de
//! la carpeta que el explorador está enseñando o ser una ruta que el panel
//! acaba de mostrar. Una ruta suelta se rechaza.

use std::path::Path;
use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use super::run_rule::RunRule;
use crate::environments::{Environment, ShellKind, Transport};
use crate::file_explorer::{self, EntryKind};
use crate::file_viewers;
use crate::preferences;
use crate::scripts::{self, FileGroup, FileTypes, LaunchContext, ScanOptions, Scope, ScriptEntry};
use crate::state::AppState;

/// Tope de la cadena de argumentos que el usuario escribe para un script.
const MAX_SCRIPT_ARGS_CHARS: usize = 8192;

pub(crate) fn launch_context(env: &Environment) -> LaunchContext {
    LaunchContext {
        transport: Some(env.transport),
        host_root: env.host_root.clone(),
        container_root: env.container_root.clone(),
        // En producción manda el sistema donde se compiló.
        windows_host: None,
        // Desde Git Bash también: su consola de administrador es un cmd.
        git_bash: matches!(env.transport, Transport::Native | Transport::Msys)
            .then(crate::environments::git_bash_behind_wsl)
            .flatten(),
    }
}

// ---- Panel de scripts ----

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptsPanel {
    /// `library` o `here`.
    pub mode: &'static str,
    pub dir: String,
    pub scripts: Vec<ScriptEntry>,
    /// Los tipos de archivo que se pueden marcar, por grupos.
    pub filters: Vec<FileGroup>,
    /// Solo en modo «Aquí»: hasta dónde se ha bajado y los topes del control.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub depth: Option<u32>,
    pub min_depth: u32,
    pub max_depth: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scan: Option<scripts::scan::ScanInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Los scripts anclados, con su carpeta y su tipo. En Ruta actual se usan
    /// para marcar correctamente las estrellas; su lista se renderiza en
    /// Acceso rápido, por encima de los dos ámbitos.
    pub pinned: Vec<ScriptEntry>,
}

/// Los anclados que siguen existiendo. De paso poda de `settings.json` los que
/// ya no están: un script borrado no tiene por qué sobrevivir en la lista para
/// siempre.
fn pinned_scripts(state: &AppState, types: &FileTypes) -> Vec<ScriptEntry> {
    let guardados = scripts::pins::load(&crate::settings::load_settings());
    if guardados.is_empty() {
        return Vec::new();
    }
    let (entradas, vivas) = scripts::pins::resolve(&guardados, &|ruta| {
        scripts::scan::describe_path(ruta, types)
    });
    if vivas.len() != guardados.len() {
        crate::settings::save_settings(&scripts::pins::patch(&vivas));
    }
    // Un anclado se puede lanzar aunque no esté en el escaneo visible: entra en
    // la misma lista blanca que el resto de lo que el panel enseña.
    state.allow_visible_items(&entradas);
    entradas
}

impl ScriptsPanel {
    fn empty(
        mode: &'static str,
        dir: &str,
        types: &FileTypes,
        error: Option<String>,
    ) -> ScriptsPanel {
        ScriptsPanel {
            mode,
            dir: dir.to_string(),
            scripts: Vec::new(),
            filters: types.groups.clone(),
            depth: None,
            min_depth: scripts::MIN_HERE_DEPTH,
            max_depth: scripts::MAX_HERE_DEPTH,
            scan: None,
            error,
            // Los rellena quien tenga el estado a mano; `empty` no lo tiene.
            pinned: Vec::new(),
        }
    }
}

fn library_panel(state: &AppState, categories: Option<Vec<String>>) -> ScriptsPanel {
    let types = FileTypes::here();
    let folder = crate::tabs::scripts_folder();
    // Las operaciones de sistema pertenecen al catálogo declarativo de LTools.
    // La Biblioteca de LTerminal solo muestra scripts del usuario; así una
    // release no duplica ni conserva una copia antigua de cada herramienta.
    let found = scripts::list_all_scripts(&folder, &types, &types.chosen(categories));
    state.remember_visible_items(&found);
    ScriptsPanel {
        dir: folder.to_string_lossy().to_string(),
        scripts: found,
        // Después de `remember_visible_items`, que vacía la lista blanca: los
        // anclados se añaden encima para poder lanzarse desde cualquier modo.
        pinned: pinned_scripts(state, &types),
        ..ScriptsPanel::empty("library", "", &types, None)
    }
}

/// `scripts:list`
#[tauri::command(async)]
pub fn scripts_list(
    state: State<'_, Arc<AppState>>,
    categories: Option<Vec<String>>,
) -> ScriptsPanel {
    library_panel(&state, categories)
}

fn here_panel(
    state: &AppState,
    tab_id: &str,
    categories: Option<Vec<String>>,
    depth: u32,
) -> ScriptsPanel {
    let types = FileTypes::here();
    let Some(dir) = state.tabs.here_dir(tab_id) else {
        return ScriptsPanel::empty(
            "here",
            "",
            &types,
            Some(
                "No se pudo traducir el directorio actual a una carpeta del host. \
                 Puedes usar el Explorador para revisar la ruta disponible."
                    .into(),
            ),
        );
    };
    if !Path::new(&dir).is_dir() {
        state.remember_visible_items(&[]);
        return ScriptsPanel {
            depth: Some(depth),
            pinned: pinned_scripts(state, &types),
            ..ScriptsPanel::empty(
                "here",
                &dir,
                &types,
                Some(
                    "No se pudo traducir el directorio actual a una carpeta del host. \
                     Puedes usar el Explorador para revisar la ruta disponible."
                        .into(),
                ),
            )
        };
    }

    state.tabs.set_here_dir(tab_id, &dir, false);
    let scan_request = state.begin_script_scan();
    let _scan_guard = state.script_scan_guard();
    // Otra petición puede haber llegado mientras esperábamos el turno. No
    // merece la pena tocar el disco para una respuesta que el frontend ya no
    // mostrará.
    if !state.script_scan_is_current(scan_request) {
        return ScriptsPanel {
            depth: Some(depth),
            ..ScriptsPanel::empty("here", &dir, &types, None)
        };
    }
    let total_started = std::time::Instant::now();
    let scan_started = std::time::Instant::now();
    let result = scripts::list_scripts(
        Path::new(&dir),
        &ScanOptions {
            scope: Scope::Here,
            types: &types,
            wanted: &types.chosen(categories),
            max_depth: depth,
            source: "Aquí".to_string(),
            cancel_generation: Some((state.script_scan_generation(), scan_request)),
        },
    );
    if !state.script_scan_is_current(scan_request) {
        return ScriptsPanel {
            depth: Some(depth),
            ..ScriptsPanel::empty("here", &dir, &types, None)
        };
    }
    let scan_ms = scan_started.elapsed().as_millis() as u64;
    let whitelist_started = std::time::Instant::now();
    state.remember_visible_items(&result.scripts);
    let whitelist_ms = whitelist_started.elapsed().as_millis() as u64;
    let pinned_started = std::time::Instant::now();
    let pinned = pinned_scripts(state, &types);
    let pinned_ms = pinned_started.elapsed().as_millis() as u64;
    log_info!(
        "Escaneo de scripts Aquí completado",
        serde_json::json!({
            "tabId": tab_id,
            "dir": dir,
            "depth": depth,
            "results": result.scripts.len(),
            "visitedDirectories": result.info.visited_directories,
            "skippedDirectories": result.info.skipped_directories,
            "stopReason": result.info.stop_reason,
            "scanMs": scan_ms,
            "whitelistMs": whitelist_ms,
            "pinnedMs": pinned_ms,
            "elapsedMs": total_started.elapsed().as_millis() as u64,
        })
    );
    ScriptsPanel {
        dir,
        scripts: result.scripts,
        depth: Some(depth),
        scan: Some(result.info),
        pinned,
        ..ScriptsPanel::empty("here", "", &types, None)
    }
}

fn selected_here_depth(requested: Option<i64>) -> u32 {
    let fallback = crate::preferences::current().scripts_here_depth as u32;
    scripts::normalize_here_depth(requested, fallback.min(scripts::MAX_HERE_DEPTH))
}

/// `scripts:listHere`
#[tauri::command(async)]
pub fn scripts_list_here(
    state: State<'_, Arc<AppState>>,
    tab_id: String,
    categories: Option<Vec<String>>,
    depth: Option<i64>,
) -> ScriptsPanel {
    if !state.tabs.exists(&tab_id) {
        let translator = crate::i18n::Translator::new(&crate::i18n::active_language());
        return ScriptsPanel::empty(
            "here",
            "",
            &FileTypes::here(),
            Some(translator.t("error.noTab", "No hay una pestaña activa.")),
        );
    }
    here_panel(&state, &tab_id, categories, selected_here_depth(depth))
}

/// Diálogo nativo de carpeta. El plugin de Tauri es asíncrono con callback;
/// aquí se espera su respuesta para poder devolverla en el mismo comando, como
/// hacía `dialog.showOpenDialog`.
fn pick_folder(app: &AppHandle, start_at: Option<&str>) -> Option<String> {
    let mut builder = app.dialog().file();
    if let Some(start) = start_at.filter(|path| Path::new(path).is_dir()) {
        builder = builder.set_directory(start);
    }
    builder.blocking_pick_folder().map(|path| path.to_string())
}

fn pick_file(app: &AppHandle) -> Option<String> {
    app.dialog()
        .file()
        .blocking_pick_file()
        .map(|p| p.to_string())
}

/// `scripts:pickTarget`. Elegir el archivo o la carpeta sobre la que actuará un
/// script: muchas de las utilidades importadas esperan una ruta como argumento
/// y sin ella no hacen nada útil.
#[tauri::command(async)]
pub fn scripts_pick_target(app: AppHandle, mode: String) -> Option<String> {
    if mode == "directory" {
        pick_folder(&app, None)
    } else {
        pick_file(&app)
    }
}

/// Guarda el historial de una terminal. La ruta sale del diálogo nativo y no de
/// la interfaz: así un comando IPC no puede escribir en una ruta sin que nadie
/// la haya elegido. El E2E, que no puede pulsar el diálogo, usa su propia ruta.
#[tauri::command(async)]
pub fn terminal_save_output(
    app: AppHandle,
    file_name: String,
    text: String,
) -> Result<Option<String>, String> {
    let name = Path::new(&file_name)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("terminal.txt")
        .to_string();
    let chosen = e2e_save_output_path().or_else(|| {
        app.dialog()
            .file()
            .set_file_name(name)
            .add_filter("Texto", &["txt", "log"])
            .blocking_save_file()
            .map(|path| path.to_string())
    });
    let Some(path) = chosen else {
        return Ok(None);
    };
    std::fs::write(&path, text).map_err(|error| error.to_string())?;
    Ok(Some(path))
}

/// Una orden larga terminó con la ventana en segundo plano: la barra de tareas
/// avisa sin robar el foco.
#[tauri::command]
pub fn window_request_attention(window: tauri::WebviewWindow) {
    let _ = window.request_user_attention(Some(tauri::UserAttentionType::Informational));
}

/// Bytes libres en la unidad del sistema, o `None` si no se puede medir.
#[tauri::command(async)]
pub fn system_drive_free_bytes() -> Option<u64> {
    let root = if cfg!(windows) {
        format!("{}\\", std::env::var("SystemDrive").ok()?)
    } else {
        "/".to_string()
    };
    sysinfo::Disks::new_with_refreshed_list()
        .list()
        .iter()
        .find(|disk| {
            disk.mount_point()
                .to_string_lossy()
                .eq_ignore_ascii_case(&root)
        })
        .map(|disk| disk.available_space())
}

pub(crate) fn e2e_save_output_path() -> Option<String> {
    if std::env::var("LTERMINAL_E2E_TESTING").as_deref() != Ok("1") {
        return None;
    }
    let path = std::env::var("LTERMINAL_E2E_SAVE_OUTPUT_PATH").ok()?;
    Path::new(&path).is_absolute().then_some(path)
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionResult {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Qué visor haría falta instalar, cuando el sistema no supo abrir el
    /// archivo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<file_viewers::ViewerSuggestion>,
    /// El comando que se ha escrito en la terminal, para poder enseñarlo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// La pestaña donde se ha lanzado, que puede no ser la que lo pidió.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tab_id: Option<String>,
}

impl ActionResult {
    pub(crate) fn ok() -> ActionResult {
        ActionResult {
            ok: true,
            ..Default::default()
        }
    }

    pub(crate) fn failed(error: impl Into<String>) -> ActionResult {
        ActionResult {
            ok: false,
            error: Some(error.into()),
            ..Default::default()
        }
    }

    /// Errores fijos que se muestran directamente en los paneles. Se
    /// resuelven antes de cruzar IPC; los diagnósticos de procesos externos
    /// siguen viajando tal cual porque no son frases del catálogo.
    pub(crate) fn failed_t(key: &str, fallback: &str) -> ActionResult {
        let translator = crate::i18n::Translator::new(&crate::i18n::active_language());
        Self::failed(translator.t(key, fallback))
    }
}

/// Abre una ruta con la aplicación predeterminada del sistema. Si no hay
/// ninguna asociada, se devuelve además qué visor haría falta, para que la
/// interfaz pueda ofrecer instalarlo (nunca se instala nada sin aceptar).
fn open_with_system(app: &AppHandle, path: &str, extension: &str) -> ActionResult {
    let opened = crate::platform::open_path(app, path);
    match opened {
        Ok(()) => ActionResult::ok(),
        Err(error) => {
            let suggestion = file_viewers::suggest_viewer(extension, std::env::consts::OS);
            log_warn!(
                "No se pudo abrir un archivo",
                serde_json::json!({
                    "error": &error,
                    "suggestedApp": suggestion.as_ref().map(|s| s.app),
                })
            );
            ActionResult {
                ok: false,
                error: Some(error),
                suggestion,
                ..Default::default()
            }
        }
    }
}

/// `scripts:open`
#[tauri::command(async)]
pub fn scripts_open(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    item_path: String,
) -> ActionResult {
    let Some(item) = state.visible_item(&item_path) else {
        return ActionResult::failed_t(
            "error.notAuthorised",
            "El archivo no está autorizado para abrirse desde este panel.",
        );
    };
    if !item.openable {
        return ActionResult::failed_t(
            "error.notAuthorised",
            "El archivo no está autorizado para abrirse desde este panel.",
        );
    }
    let result = open_with_system(&app, &item.path, &item.ext);
    if result.ok {
        log_info!(
            "Archivo abierto desde el panel",
            serde_json::json!({ "name": item.name })
        );
    }
    result
}

/// Escribe un comando completo en nombre de un panel: se ve en la terminal
/// antes de ejecutarse, como si lo hubiera tecleado el usuario.
fn write_command(state: &AppState, tab_id: &str, command: &str) -> bool {
    state.tabs.write_command(tab_id, command)
}

/// `scripts:cd`
#[tauri::command(async)]
pub fn scripts_cd(state: State<'_, Arc<AppState>>, tab_id: String, item_path: String) {
    if !state.tabs.has_session(&tab_id) {
        return;
    }
    let Some(item) = state.visible_item(&item_path) else {
        return;
    };
    let Some(env) = state.tabs.environment_of(&tab_id) else {
        return;
    };
    if env.repl {
        log_info!(
            "cd ignorado: la pestaña activa es un REPL, no una shell",
            serde_json::json!({ "tabId": tab_id, "envId": env.id })
        );
        return;
    }
    let Some(command) =
        scripts::build_cd_command(&item.path, env.kind, false, &launch_context(&env))
    else {
        return;
    };
    log_info!(
        "Cambio de carpeta desde el panel",
        serde_json::json!({ "tabId": tab_id, "item": item.name })
    );
    write_command(&state, &tab_id, &command);
}

/// `scripts:cdDirectory`: lleva la terminal a la carpeta que el panel está
/// mostrando. La ruta se valida en backend antes de escribir el comando para
/// que el panel no pueda convertir una entrada arbitraria en una orden.
#[tauri::command(async)]
pub fn scripts_cd_directory(
    state: State<'_, Arc<AppState>>,
    tab_id: String,
    directory: String,
) -> ActionResult {
    if !state.tabs.has_session(&tab_id) {
        return ActionResult::failed_t("error.noTab", "La pestaña activa ya no está disponible.");
    }
    let target = directory.trim();
    let target_path = Path::new(target);
    if target.is_empty() || !target_path.is_dir() {
        return ActionResult::failed_t(
            "error.folderNotInView",
            "La ruta mostrada ya no existe o no es una carpeta.",
        );
    }
    let normalized_target = target_path.canonicalize().ok();
    let allowed = [
        crate::tabs::scripts_folder().to_string_lossy().to_string(),
        state.tabs.here_dir(&tab_id).unwrap_or_default(),
    ]
    .into_iter()
    .filter(|candidate| !candidate.is_empty())
    .filter_map(|candidate| Path::new(&candidate).canonicalize().ok())
    .any(|candidate| Some(candidate) == normalized_target);
    if !allowed {
        return ActionResult::failed_t(
            "error.notInView",
            "La ruta no pertenece a una vista válida del panel.",
        );
    }
    let Some(env) = state.tabs.environment_of(&tab_id) else {
        return ActionResult::failed_t("error.noTab", "La pestaña activa ya no está disponible.");
    };
    if env.repl {
        return ActionResult::failed_t(
            "error.replNotShell",
            "La pestaña activa es un intérprete, no una shell.",
        );
    }
    let Some(command) = scripts::build_cd_command(target, env.kind, true, &launch_context(&env))
    else {
        return ActionResult::failed_t(
            "error.folderNotInView",
            "Esta ruta no se puede alcanzar desde este entorno.",
        );
    };
    if !write_command(&state, &tab_id, &command) {
        return ActionResult::failed_t("error.writeFailed", "No se pudo escribir en la terminal.");
    }
    log_info!(
        "Cambio de carpeta desde la ruta del panel",
        serde_json::json!({ "tabId": tab_id, "directory": target })
    );
    ActionResult {
        ok: true,
        command: Some(command),
        ..Default::default()
    }
}

/// `scripts:pin`
///
/// Solo se puede anclar algo que el panel haya enseñado: la ruta no se acepta
/// directamente del frontend, igual que en el resto del módulo. Desanclar sí
/// admite cualquier ruta de la lista guardada, porque quitar no es una acción
/// peligrosa y un script ya borrado tiene que poder quitarse.
#[tauri::command(async)]
pub fn scripts_pin(
    state: State<'_, Arc<AppState>>,
    item_path: String,
    pinned: bool,
) -> Vec<ScriptEntry> {
    let guardados = scripts::pins::load(&crate::settings::load_settings());
    let permitido = !pinned || state.visible_item(&item_path).is_some();
    if permitido {
        let lista = scripts::pins::toggle(&guardados, &item_path, pinned);
        crate::settings::save_settings(&scripts::pins::patch(&lista));
        log_info!(
            "Script anclado o desanclado",
            serde_json::json!({ "anclado": pinned, "total": lista.len() })
        );
    }
    // Solo cambia la colección de anclados. Devolver un ScriptsPanel completo
    // reconstruía la Biblioteca y pisaba falsamente una vista de Ruta actual.
    pinned_scripts(&state, &FileTypes::here())
}

/// Busca una pestaña abierta con una shell de una de las familias pedidas, o
/// devuelve el entorno con el que habría que abrir una nueva.
fn tab_for_kinds(state: &AppState, kinds: &[ShellKind]) -> Option<(String, Environment)> {
    let list = state.tabs.list();
    for kind in kinds {
        for summary in &list.tabs {
            if let Some(env) = state.tabs.environment_of(&summary.id) {
                if env.kind == *kind && !env.repl && !env.no_auto_select {
                    return Some((summary.id.clone(), env));
                }
            }
        }
    }
    None
}

/// Una pestaña abierta con ese entorno exacto.
fn tab_of_environment(state: &AppState, env_id: &str) -> Option<String> {
    state
        .tabs
        .list()
        .tabs
        .into_iter()
        .map(|summary| summary.id)
        .find(|id| {
            state
                .tabs
                .environment_of(id)
                .is_some_and(|env| env.id == env_id)
        })
}

/// `noAutoSelect` deja fuera entornos que hablan la misma familia pero no
/// comparten el sistema de archivos del host: el cmd.exe de Wine es de familia
/// `cmd`, y elegirlo solo por eso mandaría una ruta que dentro de Wine no
/// existe. Sigue disponible en el selector para quien lo elija a mano.
fn environment_for_kinds(state: &AppState, kinds: &[ShellKind]) -> Option<Environment> {
    let envs = state.environments();
    kinds.iter().find_map(|kind| {
        envs.iter()
            .find(|env| env.kind == *kind && env.available && !env.no_auto_select && !env.repl)
            .cloned()
    })
}

/// Entorno preferido para ejecutar un script shell cuando hay que abrir una
/// pestaña nueva. Si el usuario eligió uno en Ajustes, se respeta. Si no, y el
/// script pide una familia unix (bash/sh/zsh), se prefieren las distribuciones
/// WSL sobre Git Bash (Msys): así Git Bash no es el por defecto en Windows y el
/// usuario trabaja en la distro que usa de verdad. Wine queda excluido: su
/// aislamiento de filesystem lo hace inadecuado como opción por defecto.
pub(crate) fn preferred_script_environment(
    state: &AppState,
    kinds: &[ShellKind],
) -> Option<Environment> {
    let envs = state.environments();

    let preference = preferences::current().default_script_environment_id;
    if let Some(env) = configured_script_environment(&envs, &preference) {
        return Some(env);
    }

    let is_unix_family = |kind: &ShellKind| {
        matches!(
            kind,
            ShellKind::Bash | ShellKind::Zsh | ShellKind::Sh | ShellKind::Fish
        )
    };

    if kinds.iter().all(is_unix_family) {
        for transport in [Transport::Wsl, Transport::Native, Transport::Msys] {
            for kind in kinds {
                if let Some(env) = envs.iter().find(|env| {
                    env.kind == *kind
                        && env.transport == transport
                        && env.available
                        && !env.no_auto_select
                        && !env.repl
                }) {
                    return Some(env.clone());
                }
            }
        }
        return None;
    }

    environment_for_kinds(state, kinds)
}

/// El entorno para lo que se ejecuta con un programa y no con una shell
/// concreta (`scripts/runners.rs`): el que el usuario eligió para los scripts;
/// si no, el suyo de siempre, y si ese es una distro o un REPL, PowerShell o
/// cmd: los programas que instala WTerminal están en Windows.
pub(crate) fn program_environment(state: &AppState, only_windows: bool) -> Option<Environment> {
    let envs = state.environments();
    let preference = preferences::current().default_script_environment_id;
    pick_program_environment(
        &envs,
        configured_script_environment(&envs, &preference),
        state.default_environment(),
        only_windows,
    )
}

fn pick_program_environment(
    envs: &[Environment],
    configured: Option<Environment>,
    usual: Option<Environment>,
    only_windows: bool,
) -> Option<Environment> {
    let on_host = |env: &Environment| {
        env.available
            && !env.repl
            && !env.no_auto_select
            && matches!(env.transport, Transport::Native | Transport::Msys)
            && !matches!(env.kind, ShellKind::Repl | ShellKind::Android)
    };
    configured
        .filter(|env| !only_windows || on_host(env))
        .or_else(|| usual.filter(on_host))
        .or_else(|| {
            [ShellKind::Powershell, ShellKind::Cmd]
                .iter()
                .find_map(|kind| {
                    envs.iter()
                        .find(|env| env.kind == *kind && on_host(env))
                        .cloned()
                })
        })
}

fn configured_script_environment(envs: &[Environment], preference: &str) -> Option<Environment> {
    if preference.is_empty() {
        return None;
    }
    envs.iter()
        .find(|env| env.id == preference && env.available && !env.repl && !env.no_auto_select)
        .cloned()
}

/// `scripts:run`
#[tauri::command(async)]
pub fn scripts_run(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    tab_id: String,
    path: String,
    as_admin: Option<bool>,
    args: Option<String>,
) -> ActionResult {
    if !state.tabs.has_session(&tab_id) {
        return ActionResult::failed_t("error.noTab", "La pestaña activa ya no está disponible.");
    }
    // Solo se puede actuar sobre un archivo devuelto por el último escaneo
    // visible. La ruta no se acepta directamente del frontend.
    let Some(script) = state.visible_item(&path) else {
        return ActionResult::failed_t(
            "error.notInView",
            "El script ya no pertenece a la vista actual.",
        );
    };
    if !script.runnable {
        return ActionResult::failed_t("scripts.openFailed", "Ese archivo no se ejecuta: se abre.");
    }
    let as_admin = as_admin.unwrap_or(false);
    let args: String = args
        .unwrap_or_default()
        .chars()
        .take(MAX_SCRIPT_ARGS_CHARS)
        .collect();

    let Some(current_env) = state.tabs.environment_of(&tab_id) else {
        return ActionResult::failed_t("error.noTab", "La pestaña activa ya no está disponible.");
    };

    let Some(rule) = RunRule::of(&script.path) else {
        return ActionResult::failed_t(
            "error.notInView",
            "El script ya no pertenece a la vista actual.",
        );
    };

    // Un REPL no puede lanzar el script: hace falta una shell de verdad.
    let preferred = rule.shells();
    let mut target_tab = tab_id.clone();
    let mut env = current_env;

    if env.repl {
        let shells = [
            ShellKind::Cmd,
            ShellKind::Powershell,
            ShellKind::Bash,
            ShellKind::Zsh,
            ShellKind::Sh,
            ShellKind::Fish,
        ];
        match tab_for_kinds(&state, &shells) {
            Some((found_tab, found_env)) => {
                target_tab = found_tab;
                env = found_env;
            }
            None => {
                let Some(shell_env) = environment_for_kinds(&state, &shells) else {
                    return ActionResult::failed_t(
                        "error.noShell",
                        "No hay una shell disponible para lanzar el script.",
                    );
                };
                let created = state.tabs.create_tab(&app, &shell_env, None);
                target_tab = created.id;
                env = shell_env;
            }
        }
    }

    // El script pide una familia concreta (PowerShell para .ps1, cmd para
    // .bat): si la pestaña actual no la habla, se busca o se abre una que sí.
    // Para shells unix, preferred_script_environment evita que Git Bash sea el
    // por defecto en Windows y prefiere WSL si hay una disponible.
    if !preferred.is_empty() && !preferred.contains(&env.kind) {
        match tab_for_kinds(&state, &preferred) {
            Some((found_tab, found_env)) => {
                target_tab = found_tab;
                env = found_env;
            }
            None => {
                let Some(shell_env) = preferred_script_environment(&state, &preferred) else {
                    return ActionResult::failed_t(
                        "error.noShell",
                        "Este script necesita una shell que no está disponible en este sistema.",
                    );
                };
                let created = state.tabs.create_tab(&app, &shell_env, None);
                target_tab = created.id;
                env = shell_env;
            }
        }
    }

    // Lo que solo existe en Windows no se puede lanzar desde una distro.
    if let RunRule::Table(row) = &rule {
        if rule.command(&script.path, &env, &args, as_admin).is_none() {
            if let Some(shell_env) = program_environment(&state, row.only_windows) {
                target_tab = match tab_of_environment(&state, &shell_env.id) {
                    Some(found) => found,
                    None => state.tabs.create_tab(&app, &shell_env, None).id,
                };
                env = shell_env;
            }
        }
    }

    let Some(command) = rule.command(&script.path, &env, &args, as_admin) else {
        return ActionResult::failed_t(
            "error.notAuthorised",
            "Este script no se puede lanzar desde el entorno de esta pestaña.",
        );
    };

    log_info!(
        "Script lanzado desde el panel",
        serde_json::json!({
            "tabId": target_tab, "name": script.name, "asAdmin": as_admin, "envId": env.id
        })
    );
    // Lanzar un script deja la terminal ocupada un rato y su salida se mezcla
    // con lo que hubiera antes: la cabecera dice cuál se está ejecutando y con
    // qué argumentos, y el cierre si terminó bien. Sin pausa: un script no es
    // una consulta de un panel, la terminal se queda como estaba al acabar.
    let t = crate::i18n::Translator::new(&crate::i18n::active_language());
    let notice =
        crate::console_ui::Notice::new(t.t("verb.run", "Ejecutar"), &script.name, &command).note(
            as_admin.then(|| {
                t.t(
                    "console.asAdmin",
                    "Se pedirá elevación: acepta el aviso de Windows para que arranque.",
                )
            }),
        );
    let decorated = crate::console_ui::decorate(&command, &notice, &env, false, &t);

    if !state
        .tabs
        .write_command_shown(&target_tab, &decorated, &command)
    {
        return ActionResult::failed_t("error.writeFailed", "No se pudo escribir en la terminal.");
    }
    if let Some(program) = rule.missing_program(&script.path, &env) {
        state.tabs.suggest_missing(&app, &target_tab, program);
    }
    ActionResult {
        ok: true,
        command: Some(command),
        tab_id: Some(target_tab),
        ..Default::default()
    }
}

// ---- Explorador lateral ----

/// Comprueba que una ruta es una entrada directa de la carpeta que el
/// explorador está enseñando para esta pestaña. Es la lista blanca del
/// explorador: sin esto, el frontend podría pedir borrar cualquier cosa.
fn entry_in_current_dir(
    state: &AppState,
    tab_id: &str,
    item_path: &str,
) -> Option<(String, String)> {
    let dir = state.tabs.explorer_dir(tab_id)?;
    let listing = file_explorer::list_directory(&dir);
    if !listing.ok {
        return None;
    }
    listing
        .entries
        .iter()
        .find(|entry| entry.path == item_path)
        .map(|entry| (dir.clone(), entry.name.clone()))
}

/// `explorer:list`
#[tauri::command(async)]
pub fn explorer_list(
    state: State<'_, Arc<AppState>>,
    tab_id: String,
    dir: Option<String>,
) -> file_explorer::Listing {
    let target = dir
        .filter(|value| !value.is_empty())
        .or_else(|| state.tabs.explorer_dir(&tab_id))
        .unwrap_or_default();
    if target.is_empty() {
        return file_explorer::list_directory("");
    }
    let listing = file_explorer::list_directory(&target);
    if listing.ok {
        state.tabs.set_explorer_dir(&tab_id, &target);
    }
    listing
}

/// `explorer:follow`: vuelve a seguir al directorio de la shell.
#[tauri::command(async)]
pub fn explorer_follow(state: State<'_, Arc<AppState>>, tab_id: String) -> file_explorer::Listing {
    let target = state
        .tabs
        .cwd_of(&tab_id)
        .map(|cwd| cwd.to_string_lossy().to_string())
        // Durante el reemplazo de una sesión hay un intervalo breve en el que
        // la pestaña sigue existiendo pero su PTY aún no ha publicado el cwd.
        // No devolver una ruta vacía: conservar el último directorio visible
        // permite que el siguiente evento de cwd lo actualice sin dejar el
        // explorador en un estado imposible de usar.
        .or_else(|| state.tabs.explorer_dir(&tab_id))
        .unwrap_or_else(|| crate::paths::home_cwd().to_string_lossy().to_string());
    if !target.is_empty() {
        state.tabs.set_explorer_dir(&tab_id, &target);
    }
    file_explorer::list_directory(&target)
}

/// `explorer:create`
#[tauri::command(async)]
pub fn explorer_create(
    state: State<'_, Arc<AppState>>,
    tab_id: String,
    name: String,
    kind: String,
) -> file_explorer::FsResult {
    let Some(dir) = state.tabs.explorer_dir(&tab_id) else {
        return file_explorer::FsResult {
            ok: false,
            error: Some(
                crate::i18n::Translator::new(&crate::i18n::active_language())
                    .t("error.noFolderOpen", "No hay una carpeta abierta."),
            ),
            path: None,
            name: None,
            renamed: false,
        };
    };
    let kind = if kind == "directory" {
        EntryKind::Directory
    } else {
        EntryKind::File
    };
    let etiqueta = format!("{kind:?}");
    let result = file_explorer::create_entry(&dir, &name, kind);
    // Igual que la papelera y el lanzador de scripts: lo que cambia el disco
    // deja rastro. Sin esto, "aqui habia una carpeta" no se puede reconstruir
    // desde el log aunque todo lo demas si este.
    if result.ok {
        log_info!(
            "Elemento creado desde el explorador",
            serde_json::json!({ "name": name, "kind": etiqueta })
        );
    }
    result
}

/// `explorer:open`: abre un archivo del explorador con la app del sistema, o
/// entra en la carpeta si es un directorio.
#[tauri::command(async)]
pub fn explorer_open(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    tab_id: String,
    item_path: String,
) -> ActionResult {
    if entry_in_current_dir(&state, &tab_id, &item_path).is_none() {
        return ActionResult::failed_t(
            "error.notInView",
            "Ese elemento no pertenece a la carpeta abierta.",
        );
    }
    let path = Path::new(&item_path);
    if path.is_dir() {
        state.tabs.set_explorer_dir(&tab_id, &item_path);
        return ActionResult::ok();
    }
    let extension = path
        .extension()
        .map(|ext| format!(".{}", ext.to_string_lossy().to_lowercase()))
        .unwrap_or_default();
    open_with_system(&app, &item_path, &extension)
}

/// `explorer:size`: lo que ocupa una carpeta de la vista, cuando se pide. Como
/// abrir o borrar, solo vale para una entrada de la carpeta que se enseña.
#[tauri::command(async)]
pub fn explorer_size(
    state: State<'_, Arc<AppState>>,
    tab_id: String,
    item_path: String,
) -> Option<file_explorer::FolderSize> {
    entry_in_current_dir(&state, &tab_id, &item_path)?;
    let path = Path::new(&item_path);
    if !path.is_dir() {
        return None;
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    Some(file_explorer::folder_size(path, deadline))
}

/// `explorer:rename`
#[tauri::command(async)]
pub fn explorer_rename(
    state: State<'_, Arc<AppState>>,
    tab_id: String,
    item_path: String,
    new_name: String,
) -> file_explorer::FsResult {
    let Some((dir, _)) = entry_in_current_dir(&state, &tab_id, &item_path) else {
        return file_explorer::FsResult {
            ok: false,
            error: Some(
                crate::i18n::Translator::new(&crate::i18n::active_language()).t(
                    "error.notInView",
                    "Ese elemento no pertenece a la carpeta abierta.",
                ),
            ),
            path: None,
            name: None,
            renamed: false,
        };
    };
    let result = file_explorer::rename_entry(&dir, &item_path, &new_name);
    if result.ok {
        log_info!(
            "Elemento renombrado desde el explorador",
            serde_json::json!({ "from": item_path, "to": new_name })
        );
    }
    result
}

/// `explorer:clip`: recuerda qué se ha copiado o cortado.
#[tauri::command]
pub fn explorer_clip(
    state: State<'_, Arc<AppState>>,
    tab_id: String,
    item_path: String,
    mode: String,
) -> ActionResult {
    if entry_in_current_dir(&state, &tab_id, &item_path).is_none() {
        return ActionResult::failed_t(
            "error.notInView",
            "Ese elemento no pertenece a la carpeta abierta.",
        );
    }
    state.set_clipboard(&item_path, mode == "cut");
    ActionResult::ok()
}

/// `explorer:paste`
#[tauri::command(async)]
pub fn explorer_paste(state: State<'_, Arc<AppState>>, tab_id: String) -> file_explorer::FsResult {
    let translator = crate::i18n::Translator::new(&crate::i18n::active_language());
    let failed = |message: &str| file_explorer::FsResult {
        ok: false,
        error: Some(message.to_string()),
        path: None,
        name: None,
        renamed: false,
    };
    let Some(item) = state.take_clipboard() else {
        return failed(&translator.t("error.nothingCopied", "No hay nada que pegar."));
    };
    let Some(dir) = state.tabs.explorer_dir(&tab_id) else {
        return failed(&translator.t("error.noFolderOpen", "No hay una carpeta abierta."));
    };
    let result = file_explorer::paste_entry(&item.path, &dir, item.cut);
    if result.ok {
        // `renamed` importa en el log: si el nombre cambió para no pisar nada,
        // buscar el original después no encontraría el archivo.
        log_info!(
            "Elemento pegado desde el explorador",
            serde_json::json!({
                "from": item.path, "into": dir, "cut": item.cut, "renamed": result.renamed
            })
        );
    }
    // Lo cortado solo se pega una vez: después ya no está en su sitio.
    if result.ok && item.cut {
        state.clear_clipboard();
    }
    result
}

/// `explorer:trash`: manda a la papelera, no borra. Es reversible desde el
/// propio sistema, que es lo que el usuario espera de un explorador.
#[tauri::command(async)]
pub fn explorer_trash(
    state: State<'_, Arc<AppState>>,
    tab_id: String,
    item_path: String,
) -> ActionResult {
    if entry_in_current_dir(&state, &tab_id, &item_path).is_none() {
        return ActionResult::failed_t(
            "error.notInView",
            "Ese elemento no pertenece a la carpeta abierta.",
        );
    }
    match crate::recycle::send_to_trash(&item_path) {
        Ok(()) => {
            log_info!(
                "Elemento enviado a la papelera",
                serde_json::json!({ "path": item_path })
            );
            ActionResult::ok()
        }
        Err(error) => ActionResult::failed(format!("No se pudo enviar a la papelera: {error}")),
    }
}

/// `explorer:cd`: lleva la terminal a la carpeta que el explorador enseña.
#[tauri::command(async)]
pub fn explorer_cd(state: State<'_, Arc<AppState>>, tab_id: String) -> ActionResult {
    let Some(dir) = state.tabs.explorer_dir(&tab_id) else {
        return ActionResult::failed_t("error.noFolderOpen", "No hay una carpeta abierta.");
    };
    let Some(env) = state.tabs.environment_of(&tab_id) else {
        return ActionResult::failed_t("error.noTab", "La pestaña activa ya no está disponible.");
    };
    if env.repl {
        return ActionResult::failed_t(
            "error.replNotShell",
            "La pestaña activa es un intérprete, no una shell.",
        );
    }
    let Some(command) = scripts::build_cd_command(&dir, env.kind, true, &launch_context(&env))
    else {
        return ActionResult::failed_t(
            "error.folderNotInView",
            "Esa carpeta no se puede alcanzar desde este entorno.",
        );
    };
    if !write_command(&state, &tab_id, &command) {
        return ActionResult::failed_t("error.writeFailed", "No se pudo escribir en la terminal.");
    }
    ActionResult {
        ok: true,
        command: Some(command),
        ..Default::default()
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenDirectoryResult {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Con qué gestores se puede abrir, cuando el sistema no supo hacerlo solo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choices: Option<file_viewers::ManagerChoices>,
}

/// `explorer:openDirectory`: abre una CARPETA en el gestor de archivos del
/// sistema. `current_dir=true` fuerza la carpeta cwd de la shell e ignora una
/// navegación manual del panel lateral. Si no hay ningún gestor, se devuelve
/// con qué se puede abrir o instalar, y la elección vuelve por
/// `explorer_open_directory_with` con el identificador de la tabla, nunca con
/// una ruta a un ejecutable.
#[tauri::command(async)]
pub fn explorer_open_directory(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    tab_id: String,
    item_path: Option<String>,
    current_dir: Option<bool>,
) -> OpenDirectoryResult {
    let target = if current_dir.unwrap_or(false) {
        state
            .tabs
            .cwd_of(&tab_id)
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_default()
    } else {
        item_path
            .filter(|value| !value.is_empty())
            .or_else(|| state.tabs.explorer_dir(&tab_id))
            .unwrap_or_default()
    };
    if target.is_empty() || !Path::new(&target).is_dir() {
        return OpenDirectoryResult {
            ok: false,
            error: Some(
                crate::i18n::Translator::new(&crate::i18n::active_language())
                    .t("error.noFolderOpen", "No hay una carpeta que abrir."),
            ),
            choices: None,
        };
    }

    // Si el usuario ya eligió un gestor concreto, se respeta.
    let preferred = crate::preferences::current().file_manager_id;
    if !preferred.is_empty() {
        if let Some(manager) = file_viewers::file_manager_by_id(std::env::consts::OS, &preferred) {
            return launch_file_manager(manager.cmd, &target);
        }
    }

    let opened = crate::platform::open_directory(&app, &target);
    match opened {
        Ok(()) => OpenDirectoryResult {
            ok: true,
            error: None,
            choices: None,
        },
        Err(error) => {
            // En Linux el gestor natural depende del escritorio; se prueba con
            // él antes de preguntar.
            let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
            if let Some(manager) = file_viewers::file_manager_for_desktop(&desktop, &|cmd| {
                crate::path_env::which(cmd).is_some()
            }) {
                return launch_file_manager(manager.cmd, &target);
            }
            OpenDirectoryResult {
                ok: false,
                error: Some(error),
                choices: Some(file_viewers::file_manager_choices(
                    std::env::consts::OS,
                    &|cmd| crate::path_env::which(cmd).is_some(),
                )),
            }
        }
    }
}

fn launch_file_manager(cmd: &str, directory: &str) -> OpenDirectoryResult {
    match crate::process::hidden_command(cmd).arg(directory).spawn() {
        Ok(_) => OpenDirectoryResult {
            ok: true,
            error: None,
            choices: None,
        },
        Err(error) => OpenDirectoryResult {
            ok: false,
            error: Some(error.to_string()),
            choices: None,
        },
    }
}

/// `explorer:openDirectoryWith`: abre la carpeta con el gestor que el usuario
/// eligió de la lista. Llega el identificador de la tabla, no una ruta.
#[tauri::command(async)]
pub fn explorer_open_directory_with(
    state: State<'_, Arc<AppState>>,
    tab_id: String,
    item_path: Option<String>,
    manager_id: String,
    remember: Option<bool>,
) -> OpenDirectoryResult {
    let Some(manager) = file_viewers::file_manager_by_id(std::env::consts::OS, &manager_id) else {
        return OpenDirectoryResult {
            ok: false,
            error: Some(
                crate::i18n::Translator::new(&crate::i18n::active_language()).t(
                    "explorer.unknownManager",
                    "Ese gestor de archivos no está en la lista.",
                ),
            ),
            choices: None,
        };
    };
    let target = item_path
        .filter(|value| !value.is_empty())
        .or_else(|| state.tabs.explorer_dir(&tab_id))
        .unwrap_or_default();
    if target.is_empty() {
        return OpenDirectoryResult {
            ok: false,
            error: Some(
                crate::i18n::Translator::new(&crate::i18n::active_language())
                    .t("error.noFolderOpen", "No hay una carpeta que abrir."),
            ),
            choices: None,
        };
    }
    if remember.unwrap_or(false) {
        crate::settings::save_key(
            "fileManagerId",
            serde_json::Value::String(manager.id.to_string()),
        );
    }
    launch_file_manager(manager.cmd, &target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_profundidad_pedida_manda_sobre_la_preferencia() {
        assert_eq!(selected_here_depth(Some(5)), 5);
        assert_eq!(selected_here_depth(Some(99)), scripts::MAX_HERE_DEPTH);
        assert_eq!(selected_here_depth(Some(-1)), scripts::MIN_HERE_DEPTH);
    }

    #[test]
    fn el_entorno_de_scripts_no_elige_wine_ni_entornos_no_automaticos() {
        let mut wine = Environment::new("wine-cmd", "Wine", ShellKind::Cmd, "wine", &[]);
        wine.no_auto_select = true;
        assert!(configured_script_environment(&[wine], "wine-cmd").is_none());
    }

    #[test]
    fn un_programa_se_abre_en_la_shell_elegida_la_de_siempre_o_una_del_equipo() {
        let env = |id: &str, kind: ShellKind, transport: Transport| {
            let mut env = Environment::new(id, id, kind, id, &[]);
            env.available = true;
            env.transport = transport;
            env
        };
        let cmd = env("cmd", ShellKind::Cmd, Transport::Native);
        let pwsh = env("pwsh", ShellKind::Powershell, Transport::Native);
        let wsl = env("wsl:Ubuntu", ShellKind::Bash, Transport::Wsl);
        let bash = env("git-bash", ShellKind::Bash, Transport::Msys);
        let envs = [cmd.clone(), wsl.clone(), pwsh.clone(), bash.clone()];
        let pick = |configured: Option<&Environment>, usual: Option<&Environment>, only_windows| {
            pick_program_environment(&envs, configured.cloned(), usual.cloned(), only_windows)
                .map(|env| env.id)
        };
        // La elegida en Ajustes, también si es de WSL…
        assert_eq!(
            pick(Some(&wsl), Some(&cmd), false).as_deref(),
            Some("wsl:Ubuntu")
        );
        // …salvo para lo que solo existe en Windows.
        assert_eq!(
            pick(Some(&wsl), Some(&bash), true).as_deref(),
            Some("git-bash")
        );
        // Sin elegir, la de siempre si es del equipo; si no, PowerShell y luego cmd.
        assert_eq!(pick(None, Some(&cmd), false).as_deref(), Some("cmd"));
        assert_eq!(pick(None, Some(&wsl), false).as_deref(), Some("pwsh"));
        assert_eq!(pick(None, None, false).as_deref(), Some("pwsh"));
        let mut missing = pwsh.clone();
        missing.available = false;
        assert_eq!(
            pick_program_environment(&[missing, cmd.clone()], None, None, false).map(|env| env.id),
            Some("cmd".to_string())
        );
        // Una consola de otro lenguaje o una que no se elige sola no valen.
        let mut repl = cmd.clone();
        repl.repl = true;
        assert_eq!(pick(None, Some(&repl), false).as_deref(), Some("pwsh"));
        assert!(pick_program_environment(&[wsl], None, None, false).is_none());
    }

    #[test]
    fn un_panel_vacio_lleva_los_topes_de_profundidad() {
        let types = FileTypes::new(true, "", &|_, text| text.to_string());
        let panel = ScriptsPanel::empty("here", "/x", &types, None);
        assert_eq!(panel.min_depth, scripts::MIN_HERE_DEPTH);
        assert_eq!(panel.max_depth, scripts::MAX_HERE_DEPTH);
        assert!(panel.scripts.is_empty());
        // Y los tipos que se pueden marcar, aunque no haya nada que enseñar.
        let value = serde_json::to_value(&panel).unwrap();
        assert_eq!(value["filters"][0]["id"], serde_json::json!("shells"));
        assert_eq!(
            value["filters"][0]["types"][0],
            serde_json::json!({
                "id": "bat", "label": "CMD", "extensions": [".bat", ".cmd"], "default": true
            })
        );
    }

    #[test]
    fn el_resultado_de_una_accion_viaja_con_los_nombres_esperados() {
        let value = serde_json::to_value(ActionResult::failed("x")).unwrap();
        assert_eq!(value["ok"], serde_json::json!(false));
        assert_eq!(value["error"], serde_json::json!("x"));
        // Lo que no aplica no viaja.
        assert!(value.get("suggestion").is_none());
        assert!(value.get("tabId").is_none());
    }

    #[test]
    fn la_biblioteca_no_inyecta_operaciones_de_la_release() {
        // La función de producción escanea únicamente la carpeta persistente;
        // las acciones integradas se descubren desde `ltools-actions-v1`.
        let panel_commands = include_str!("panel_commands.rs");
        let production = panel_commands.split("#[cfg(test)]").next().unwrap();
        assert!(production.contains("fn library_panel"));
        assert!(!production.contains("scripts/operations"));
        assert!(!production.contains("scripts/containers"));
    }
}
