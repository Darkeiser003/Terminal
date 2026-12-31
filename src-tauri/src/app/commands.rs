//! Los comandos que el frontend puede invocar.
//!
//! Sustituyen a los canales `ipcMain.handle` / `ipcMain.on` de la versión
//! Electron. La correspondencia es uno a uno y está anotada en cada comando,
//! para poder cotejarlos con `electron/preload.js` mientras dure la migración.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

use crate::app::profile_parts;
use crate::environments::Environment;
use crate::preferences::{
    self, FontFamily, Preferences, ThemePreset, FONT_FAMILIES, THEME_PRESETS,
};
use crate::state::AppState;
use crate::tabs::{TabList, TabSummary, MAX_PTY_INPUT_CHARS};
use crate::{i18n, identity, settings};

static SMOKE_EXIT_SCHEDULED: AtomicBool = AtomicBool::new(false);
/// El frontend revela la ventana cada vez que monta una pestaña o sustituye
/// su entorno. El tamaño maximizado/restaurado es estado del toplevel nativo y
/// solo debe aplicarse durante el primer reveal; reaplicar `unmaximize()` al
/// crear una pestaña hacía que una ventana maximizada volviera al tamaño base.
static INITIAL_WINDOW_STATE_APPLIED: AtomicBool = AtomicBool::new(false);

/// Aplica el tamaño inicial después de mostrar la ventana nativa.
///
/// WebView2 puede aceptar `maximize()` sobre una ventana todavía oculta y
/// perder ese estado cuando el compositor la revela. Mantener esta operación
/// junto a `show()` hace que la preferencia se cumpla también después de un
/// cierre y una nueva apertura de la aplicación.
fn apply_initial_window_state(window: &WebviewWindow) {
    if INITIAL_WINDOW_STATE_APPLIED
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    let start_maximized = preferences::current().start_maximized;
    let result = if start_maximized {
        window.maximize()
    } else {
        window.unmaximize()
    };
    if let Err(error) = result {
        // Permitir que la siguiente ruta de reveal reintente si el compositor
        // todavía no acepta la operación durante el primer frame.
        INITIAL_WINDOW_STATE_APPLIED.store(false, Ordering::Release);
        log_warn!(
            "No se pudo aplicar el tamaño inicial de la ventana",
            serde_json::json!({
                "startMaximized": start_maximized,
                "error": error.to_string(),
            })
        );
    }
}

// ---- Pestañas (`tabs:*`) ----

/// `tabs:list`
#[tauri::command]
pub fn tabs_list(state: State<'_, Arc<AppState>>) -> TabList {
    state.tabs.list()
}

/// `tabs:create`. `env_id` vacío = el entorno por defecto.
#[tauri::command(async)]
pub fn tabs_create(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    env_id: Option<String>,
    pane_count: Option<i64>,
    cwd: Option<String>,
) -> Option<TabSummary> {
    let env = match env_id.as_deref().filter(|id| !id.is_empty()) {
        Some(id) => state.environment_by_id(id)?,
        None => state.default_environment()?,
    };
    // La pestaña nueva hereda el directorio de la que estaba en uso: abrir WSL
    // desde un cmd situado en C:\proyecto empieza en /mnt/c/proyecto.
    // Una que se recupera (`saved_tabs`) trae la suya.
    let inherited = cwd
        .map(std::path::PathBuf::from)
        .or_else(|| state.tabs.active_cwd());
    let pane_count = pane_count
        .and_then(|value| usize::try_from(value).ok())
        .filter(|value| (2..=4).contains(value))
        .unwrap_or(1);
    Some(
        state
            .tabs
            .create_tab_with_panes(&app, &env, inherited.as_deref(), pane_count),
    )
}

/// La interfaz dice qué pestañas hay, para recuperarlas al volver a abrir.
#[tauri::command(async)]
pub fn tabs_remember(
    state: State<'_, Arc<AppState>>,
    tabs: Vec<crate::terminal::saved_tabs::ShownTab>,
) {
    crate::terminal::saved_tabs::remember(tabs, |id| state.tabs.saved_tab(id));
}

/// Las de la última vez que faltan por abrir. Solo la primera llamada las trae.
#[tauri::command]
pub fn tabs_restoring() -> Option<crate::terminal::saved_tabs::Restoring> {
    crate::terminal::saved_tabs::take()
}

/// Empieza o termina una orden en la pestaña.
#[tauri::command]
pub fn tabs_running(state: State<'_, Arc<AppState>>, tab_id: String, running: bool) {
    state.tabs.set_running(&tab_id, running);
}

/// Si Windows dice que hay un lector de pantalla en marcha.
#[tauri::command]
pub fn screen_reader_active() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{
            SystemParametersInfoW, SPI_GETSCREENREADER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
        };
        let mut active = windows::core::BOOL(0);
        // SAFETY: SPI_GETSCREENREADER escribe un BOOL en el puntero que se le da.
        unsafe {
            SystemParametersInfoW(
                SPI_GETSCREENREADER,
                0,
                Some((&raw mut active).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .is_ok()
            && active.as_bool()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// `tabs:close`
#[tauri::command(async)]
pub fn tabs_close(app: AppHandle, state: State<'_, Arc<AppState>>, tab_id: String) {
    state.tabs.close_tab(&app, &tab_id, "petición del usuario");
}

/// `tabs:activate`
#[tauri::command]
pub fn tabs_activate(state: State<'_, Arc<AppState>>, tab_id: String) {
    state.tabs.activate(&tab_id);
}

/// `tabs:ready`
#[tauri::command]
pub fn tabs_ready(app: AppHandle, state: State<'_, Arc<AppState>>, tab_id: String) {
    state.tabs.mark_ready(&app, &tab_id);
    // La detección completa habla con WSL, Docker y adb. Se inicia únicamente
    // cuando xterm ya puede recibir y pintar la salida de la primera pestaña,
    // para que esas sondas no compitan con el camino crítico del arranque.
    // `AppState` garantiza que las pestañas siguientes no la repitan.
    state.start_full_detection(&app);
}

/// Confirma que el JavaScript cargó, creó un xterm y completó su primer IPC.
/// La creación del PTY puede seguir en segundo plano en el uso normal; los
/// smokes de release reintentan mientras llega la sesión y solo aceptan true
/// cuando hay PTY y la ventana principal se pudo mostrar.
#[tauri::command]
pub fn frontend_ready(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    tab_id: String,
) -> Result<bool, String> {
    let smoke_token = std::env::var("LTERMINAL_SMOKE_TOKEN").ok();
    if !state.tabs.exists(&tab_id) {
        let details = serde_json::json!({ "tabId": tab_id, "smokeToken": smoke_token });
        // Cerrar una pestaña recién abierta se cruza con su aviso: es normal.
        // Que nunca existiera indica un frontend desincronizado.
        if state.tabs.was_opened(&tab_id) {
            log_debug!("Frontend preparado para una pestaña ya cerrada", details);
        } else {
            log_error!("Frontend preparado para una pestaña inexistente", details);
        }
        return Err("La pestaña ya no existe".into());
    }
    let session_ready = state.tabs.has_session(&tab_id);
    if !session_ready {
        // La creación del PTY es asíncrona y puede terminar después de que el
        // xterm ya esté montado. El frontend muestra la ventana aparte y
        // reintenta aquí; no libera entrada ni registra un éxito prematuro.
        return Ok(false);
    }
    // La ventana se creó con `visible: false`. Mostrarla aquí evita el frame
    // blanco inicial: el WebView ya cargó CSS, el grid y el primer xterm.
    if std::env::var("LTERMINAL_WINE_SMOKE").as_deref() != Ok("1") {
        let window = app
            .get_webview_window("main")
            .ok_or_else(|| "No se encontró la ventana principal inicial".to_string())?;
        window
            .show()
            .map_err(|error| format!("No se pudo mostrar la ventana inicial: {error}"))?;
        apply_initial_window_state(&window);
        crate::app::startup::window_shown();
    } else {
        // Wine puede devolver BadWindow al hacer show/unmap de una ventana Tao
        // creada inicialmente oculta. El WebView ya se ha inicializado; la
        // visibilidad nativa se valida en Windows real.
        log_info!("Ventana Wine omitida durante el smoke gráfico");
    }
    // Los scripts de release consumen este marcador; escribirlo tras `show`
    // evita dar por bueno un smoke si falló la presentación de la ventana.
    log_info!(
        "Frontend y terminal preparados",
        serde_json::json!({
            "tabId": tab_id,
            "smokeToken": smoke_token,
            "sessionReady": session_ready,
        })
    );
    // El build de Windows arranca una instancia temporal. Cerrar el proceso
    // desde PowerShell con TerminateProcess mientras el hijo aún está
    // conectando al ConPTY provoca precisamente el diálogo 0xc0000142 que
    // aparenta ser una DLL rota. Pedimos una salida normal, que pasa por
    // `tabs.shutdown()` y suelta primero la shell y el pseudoterminal.
    if std::env::var("LTERMINAL_SMOKE_AUTO_EXIT").as_deref() == Ok("1")
        && !SMOKE_EXIT_SCHEDULED.swap(true, Ordering::AcqRel)
    {
        let app = app.clone();
        let _ = std::thread::Builder::new()
            .name("smoke-graceful-exit".into())
            .spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(2));
                app.exit(0);
            });
    }
    Ok(true)
}

/// Muestra la ventana cuando el xterm ya está montado, antes de que la PTY
/// termine de arrancar. También sirve para revelar un error de carga inicial.
#[tauri::command]
pub fn frontend_reveal(app: AppHandle) -> Result<(), String> {
    if std::env::var("LTERMINAL_WINE_SMOKE").as_deref() == Ok("1") {
        log_info!("Ventana Wine omitida durante el smoke gráfico");
        return Ok(());
    }
    let Some(window) = app.get_webview_window("main") else {
        return Err("No se encontró la ventana principal".into());
    };
    window
        .show()
        .map_err(|error| format!("No se pudo mostrar la ventana de recuperación: {error}"))?;
    apply_initial_window_state(&window);
    crate::app::startup::window_shown();
    Ok(())
}

// ---- pty (`pty-*`) ----

/// `pty-input`
#[tauri::command]
pub fn pty_input(state: State<'_, Arc<AppState>>, tab_id: String, data: String) {
    if data.len() > MAX_PTY_INPUT_CHARS {
        return;
    }
    if !state.tabs.accepts_input(&tab_id, &data) {
        return;
    }
    state.tabs.note_user_input(&tab_id, &data);
    state.tabs.write(&tab_id, &data);
}

#[tauri::command]
pub fn internal_command_parse(
    line: String,
) -> Option<crate::terminal::internal_commands::InternalCommand> {
    crate::terminal::internal_commands::parse(&line)
}

/// `pty-resize`
#[tauri::command]
pub fn pty_resize(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    tab_id: String,
    cols: i64,
    rows: i64,
    exact: Option<bool>,
) {
    let Some(viewport) = crate::tabs::valid_viewport(cols, rows) else {
        return;
    };
    state.tabs.resize_from_frontend(
        &app,
        &tab_id,
        viewport.cols,
        viewport.rows,
        exact.unwrap_or(false),
    );
}

#[tauri::command]
pub fn pty_print_banner(app: AppHandle, state: State<'_, Arc<AppState>>, tab_id: String) -> bool {
    let started = Instant::now();
    let applied = state.tabs.print_banner(&app, &tab_id);
    log_info!(
        "Impresión explícita de banner solicitada",
        serde_json::json!({
            "tabId": tab_id,
            "applied": applied,
            "durationMs": started.elapsed().as_millis(),
        })
    );
    applied
}

// ---- Entornos (`env:*`) ----

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentList {
    pub envs: Vec<Environment>,
    pub active_env_id: Option<String>,
}

/// `env:list`. Devuelve inmediatamente lo detectado hasta ahora. La detección
/// completa empieza desde `tabs:ready`, cuando la primera terminal ya puede
/// pintar, y su resultado llega después por `envs-updated`.
#[tauri::command(async)]
pub fn env_list(state: State<'_, Arc<AppState>>, tab_id: Option<String>) -> EnvironmentList {
    let envs = state.inventory().envs;
    EnvironmentList {
        active_env_id: active_env_id(&state, tab_id.as_deref()),
        envs,
    }
}

/// `env:refresh`
#[tauri::command(async)]
pub fn env_refresh(state: State<'_, Arc<AppState>>, tab_id: Option<String>) -> EnvironmentList {
    let envs = state.refresh_environments().envs;
    EnvironmentList {
        active_env_id: active_env_id(&state, tab_id.as_deref()),
        envs,
    }
}

fn active_env_id(state: &AppState, tab_id: Option<&str>) -> Option<String> {
    let target = tab_id
        .map(str::to_string)
        .or_else(|| state.tabs.active_tab_id())?;
    state
        .tabs
        .list()
        .tabs
        .into_iter()
        .find(|tab| tab.id == target)
        .and_then(|tab| tab.env_id)
}

/// `env:switch`: reemplaza la shell de una pestaña sin cerrarla.
#[tauri::command(async)]
pub fn env_switch(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    tab_id: String,
    env_id: String,
) -> bool {
    let Some(env) = state.environment_by_id(&env_id) else {
        return false;
    };
    // Un entorno marcado como no disponible (un móvil sin autorizar, por
    // ejemplo) no se abre: `adb shell` fallaría al instante y la pestaña se
    // quedaría con una sesión muerta.
    if !env.available || !state.tabs.exists(&tab_id) {
        return false;
    }
    // La sesión nueva empieza donde estaba ESTA pestaña. `active_cwd()` puede
    // pertenecer a otra si el usuario cambió el selector mientras había varias
    // pestañas visibles, y entonces la shell nueva caía en el home.
    // Al salir de una shell NSudo se vuelve a la carpeta de antes de entrar
    // (`cwd_for_switch`), no a la de la sesión elevada.
    let inherited = state.tabs.cwd_for_switch(&tab_id, &env);
    let ok = state
        .tabs
        .spawn_pty(&app, &tab_id, &env, inherited.as_deref());
    if ok {
        log_info!(
            "Entorno cambiado",
            serde_json::json!({ "tabId": tab_id, "envId": env_id })
        );
        // El frontend afina el nombre de la pestaña con la etiqueta real que
        // devuelve el backend.
        let _ = app.emit(
            "env-changed",
            crate::tabs::EnvChangedEvent {
                tab_id,
                id: env.id.clone(),
                label: env.label.clone(),
            },
        );
    }
    ok
}

// ---- Preferencias (`settings:*`) ----

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreferencesPayload {
    pub preferences: Preferences,
    pub defaults: Preferences,
    pub themes: &'static Vec<ThemePreset>,
    pub skins: Vec<crate::config::skins::SkinEntry>,
    pub fonts: &'static Vec<FontFamily>,
    pub languages: &'static Vec<i18n::Language>,
    pub catalog: i18n::CatalogPayload,
}

fn payload_for(prefs: Preferences) -> PreferencesPayload {
    let language = i18n::resolve_language(&prefs.language, &i18n::system_locale());
    PreferencesPayload {
        catalog: i18n::catalog_for(&language),
        preferences: prefs,
        defaults: Preferences::default(),
        themes: &THEME_PRESETS,
        skins: crate::config::skins::list(),
        fonts: &FONT_FAMILIES,
        languages: &i18n::LANGUAGES,
    }
}

/// `settings:get`
#[tauri::command]
pub fn settings_get() -> PreferencesPayload {
    payload_for(preferences::current())
}

/// `settings:save`. Lo que llegue se valida antes de guardarlo: el frontend no
/// puede escribir valores fuera de rango ni claves desconocidas.
#[tauri::command(async)]
pub fn settings_save(
    state: State<'_, Arc<AppState>>,
    incoming: Value,
) -> Result<PreferencesPayload, String> {
    log_debug!("Guardando preferencias");
    let sanitized = preferences::sanitize_preferences(&incoming);
    let Value::Object(patch) = serde_json::to_value(&sanitized)
        .map_err(|error| format!("Las preferencias no se pudieron serializar: {error}"))?
    else {
        return Err("Las preferencias no se pudieron serializar como objeto".to_string());
    };
    let saved = settings::save_settings(&patch)
        .ok_or_else(|| "No se pudieron guardar las preferencias en settings.json".to_string())?;
    log_debug!("Preferencias escritas; regenerando banners y ayuda");
    state.tabs.refresh_all_banner_files();
    state.tabs.refresh_all_help_files();
    schedule_auto_profile(Some(state.inner().clone()));
    log_debug!("Preferencias guardadas");
    Ok(payload_for(preferences::sanitize_preferences(
        &Value::Object(saved),
    )))
}

/// Lo que se escribe al restablecer: los valores de fábrica de `keys`, o de
/// todo si no se dice nada. Una clave que no es una preferencia se ignora.
fn reset_patch(
    defaults: serde_json::Map<String, Value>,
    keys: Option<&[String]>,
) -> serde_json::Map<String, Value> {
    match keys {
        None => defaults,
        Some(keys) => defaults
            .into_iter()
            .filter(|(key, _)| keys.iter().any(|wanted| wanted == key))
            .collect(),
    }
}

/// `settings:reset`. Con `keys`, solo esas preferencias (el diálogo de
/// «Restablecer» deja elegir apartados: 13-11, restablecer todo sin avisar
/// devolvió la carpeta propia a la de fábrica y rompió aider, llm e IPython).
#[tauri::command(async)]
pub fn settings_reset(
    state: State<'_, Arc<AppState>>,
    keys: Option<Vec<String>>,
) -> Result<PreferencesPayload, String> {
    let defaults = Preferences::default();
    let Value::Object(defaults) = serde_json::to_value(&defaults)
        .map_err(|error| format!("Las preferencias no se pudieron serializar: {error}"))?
    else {
        return Err("Las preferencias no se pudieron serializar como objeto".to_string());
    };
    let patch = reset_patch(defaults, keys.as_deref());
    if patch.is_empty() {
        return Err("No se eligió nada que restablecer".to_string());
    }
    let saved = settings::save_settings(&patch).ok_or_else(|| {
        "No se pudieron restablecer las preferencias en settings.json".to_string()
    })?;
    state.forget_install_actions();
    state.tabs.refresh_all_banner_files();
    state.tabs.refresh_all_help_files();
    log_info!(
        "Preferencias restablecidas",
        serde_json::json!({ "todas": keys.is_none(), "claves": patch.keys().collect::<Vec<_>>() })
    );
    Ok(payload_for(preferences::sanitize_preferences(
        &Value::Object(saved),
    )))
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileTransferResult {
    pub ok: bool,
    pub error: Option<String>,
    pub preferences: Option<PreferencesPayload>,
    /// Lo que no se pudo guardar o restaurar entero (20-12), sin que falle
    /// todo: por ejemplo, los programas sin la comprobación de Dependencias.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    /// Al importar: qué partes se restauraron.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub programs: Option<ProgramsOutcome>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub projects: Option<profile_parts::ProjectsRestore>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub library: Option<profile_parts::LibraryRestore>,
}

impl ProfileTransferResult {
    fn failed(error: impl Into<String>) -> Self {
        Self {
            ok: false,
            error: Some(error.into()),
            ..Self::default()
        }
    }
}

/// Los programas de un perfil al importarlo: los que trae y, si ya se sabe
/// (la comprobación de Dependencias), cuáles faltan aquí para instalarlos.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramsOutcome {
    pub ids: Vec<String>,
    /// `None`: sin la comprobación de Dependencias aún no se sabe.
    pub missing: Option<Vec<crate::store_adopt::MissingAction>>,
    pub unknown: Vec<String>,
}

fn valid_profile_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            [
                "wterminal-profile",
                "winslim-profile",
                "lterminal-profile",
                "sh",
                "ps1",
            ]
            .iter()
            .any(|candidate| extension.eq_ignore_ascii_case(candidate))
        })
}

const PROFILE_BEGIN: &str = "WINSLIM_PROFILE_JSON_BEGIN";
const PROFILE_END: &str = "WINSLIM_PROFILE_JSON_END";
/// Con la Biblioteca dentro (hasta 8 MiB de scripts) un perfil pasa de 1 MiB.
const PROFILE_MAX_BYTES: u64 = 16 * 1024 * 1024;
const PROFILE_EXTENSIONS_ERROR: &str =
    "El perfil debe terminar en .wterminal-profile, .winslim-profile, .lterminal-profile, .sh o .ps1";

fn profile_script(path: &Path, document: &str) -> Option<String> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    let template = match extension.as_str() {
        "sh" => include_str!("../../resources/profile-bootstrap.sh.in"),
        "ps1" => include_str!("../../resources/profile-bootstrap.ps1.in"),
        _ => return None,
    };
    Some(template.replace("{{PROFILE_JSON}}", document))
}

fn embedded_profile(path: &Path, bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    if extension.eq_ignore_ascii_case("wterminal-profile")
        || extension.eq_ignore_ascii_case("winslim-profile")
        || extension.eq_ignore_ascii_case("lterminal-profile")
    {
        return Ok(bytes);
    }
    let text =
        String::from_utf8(bytes).map_err(|_| "El script exportado no es UTF-8".to_string())?;
    let start = text
        .find(PROFILE_BEGIN)
        .ok_or_else(|| "El script no contiene un perfil portable".to_string())?;
    let payload = &text[start + PROFILE_BEGIN.len()..];
    let payload = payload
        .split(PROFILE_END)
        .next()
        .ok_or_else(|| "El script no contiene el final del perfil".to_string())?;
    Ok(payload.trim().as_bytes().to_vec())
}

fn read_profile_document(path: &Path) -> Result<Value, String> {
    if !valid_profile_path(path) {
        return Err(PROFILE_EXTENSIONS_ERROR.into());
    }
    let size = std::fs::metadata(path)
        .map_err(|error| error.to_string())?
        .len();
    if size > PROFILE_MAX_BYTES {
        return Err("El perfil supera 16 MiB".into());
    }
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let bytes = embedded_profile(path, bytes)?;
    let document: Value =
        serde_json::from_slice(&bytes).map_err(|error| format!("Perfil JSON inválido: {error}"))?;
    let version = document.get("schemaVersion").and_then(Value::as_u64);
    if !matches!(version, Some(1) | Some(profile_parts::SCHEMA_VERSION))
        || !matches!(
            document.get("application").and_then(Value::as_str),
            Some("wterminal") | Some("winslim-terminal")
        )
    {
        return Err("Formato o versión de perfil incompatible".into());
    }
    Ok(document)
}

/// Lo que se restauró de un perfil.
pub struct ProfileApplied {
    pub preferences: Preferences,
    pub parts: Vec<String>,
    pub warnings: Vec<String>,
    pub programs: Option<ProgramsOutcome>,
    pub projects: Option<profile_parts::ProjectsRestore>,
    pub library: Option<profile_parts::LibraryRestore>,
}

/// Los repositorios que hay aquí (descargados e importados), por nombre.
fn local_repository_names() -> Vec<String> {
    let mut names: Vec<String> =
        crate::github::list_local_repositories(&crate::github::projects_folder())
            .into_iter()
            .map(|repository| repository.full_name)
            .collect();
    for imported in crate::github::list_imported_repositories() {
        if !names
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&imported.full_name))
        {
            names.push(imported.full_name);
        }
    }
    names
}

fn settings_strings(settings: &serde_json::Map<String, Value>, key: &str) -> Vec<String> {
    settings
        .get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// Lo instalado del catálogo, si se sabe: la lista completa de Dependencias,
/// esperando como mucho `wait` a la comprobación de fondo.
fn installed_programs(state: &AppState, wait: std::time::Duration) -> Option<Vec<String>> {
    state.wait_for_install_prefetch(wait)?;
    let actions = crate::commands_install::current_install_actions(state)?;
    let probed = crate::commands_install::probed_install_ids(state.inventory().pkg_manager);
    Some(profile_parts::clean_action_ids(
        crate::store_adopt::installed_catalog_ids(&actions, &probed),
    ))
}

/// Qué falta aquí de `ids`, si ya se sabe.
fn programs_outcome(state: Option<&AppState>, ids: Vec<String>) -> ProgramsOutcome {
    let Some(state) = state else {
        return ProgramsOutcome {
            ids,
            missing: None,
            unknown: Vec::new(),
        };
    };
    let Some(actions) = state
        .wait_for_install_prefetch(std::time::Duration::from_secs(30))
        .and_then(|_| crate::commands_install::current_install_actions(state))
    else {
        return ProgramsOutcome {
            ids,
            missing: None,
            unknown: Vec::new(),
        };
    };
    let probed = crate::commands_install::probed_install_ids(state.inventory().pkg_manager);
    let (missing, unknown) = crate::store_adopt::missing_actions(&ids, &actions, &probed);
    ProgramsOutcome {
        ids,
        missing: Some(missing),
        unknown,
    }
}

/// Restaura de `document` las partes de `wanted` que trae (todas si no se
/// dice). Los programas no se instalan aquí: se dice cuáles faltan y la
/// interfaz ofrece instalarlos, a la vista.
pub fn apply_profile(
    document: &Value,
    wanted: Option<&[String]>,
    state: Option<&AppState>,
) -> Result<ProfileApplied, String> {
    let available = profile_parts::parts_in(document);
    let parts: Vec<String> = available
        .into_iter()
        .filter(|part| match wanted {
            Some(wanted) => wanted.iter().any(|item| item == part),
            None => true,
        })
        .collect();
    if parts.is_empty() {
        return Err("El perfil no trae ninguna de las partes elegidas.".into());
    }
    let has = |part: &str| parts.iter().any(|item| item == part);
    let mut warnings = Vec::new();
    // Los plugins primero: si fallan, no se ha cambiado nada más.
    if has("plugins") {
        if let Some(raw_plugins) = document.get("plugins") {
            let bundle: Vec<crate::config::plugins::PluginTransfer> =
                serde_json::from_value(raw_plugins.clone())
                    .map_err(|error| format!("Plugins del perfil inválidos: {error}"))?;
            crate::config::plugins::import_bundle(&bundle)?;
        }
    }
    // El ajuste solo nombra el tema instalable: sin su archivo, en el otro
    // equipo no se vería.
    if has("settings") {
        if let Some(skins) = document.get("skins").and_then(Value::as_array) {
            crate::config::skins::import_bundle(skins)?;
        }
    }
    let mut patch = serde_json::Map::new();
    if has("settings") {
        let current = settings::load_settings();
        patch = profile_parts::settings_patch(
            &current,
            document.get("preferences").unwrap_or(&Value::Null),
            &[],
            |value| {
                serde_json::to_value(preferences::sanitize_preferences(value))
                    .unwrap_or(Value::Null)
            },
        );
    }
    let mut projects = None;
    if has("projects") {
        let part: profile_parts::ProjectsPart = document
            .get("projects")
            .and_then(|value| serde_json::from_value(value.clone()).ok())
            .unwrap_or_default();
        let current = settings::load_settings();
        let (owners, repos, restore) = profile_parts::merge_projects(
            &settings_strings(&current, "githubPinnedOwners"),
            &settings_strings(&current, "githubPinnedRepos"),
            &part,
            &local_repository_names(),
            crate::github::is_github_owner,
            |repo| crate::github::parse_full_name(repo).map(|parsed| parsed.full_name),
        );
        patch.insert("githubPinnedOwners".into(), serde_json::json!(owners));
        patch.insert("githubPinnedRepos".into(), serde_json::json!(repos));
        projects = Some(restore);
    }
    if !patch.is_empty() && settings::save_settings(&patch).is_none() {
        return Err("No se pudo guardar el perfil importado".into());
    }
    let mut library = None;
    if has("library") {
        let part: profile_parts::LibraryPart = document
            .get("library")
            .and_then(|value| serde_json::from_value(value.clone()).ok())
            .unwrap_or_default();
        let restore = profile_parts::restore_library(&crate::paths::default_scripts_dir(), &part);
        if !restore.rejected.is_empty() {
            warnings.push(format!(
                "Scripts del perfil que no se pudieron guardar: {}",
                restore.rejected.join(", ")
            ));
        }
        library = Some(restore);
    }
    let programs = has("programs").then(|| {
        let part: profile_parts::ProgramsPart = document
            .get("programs")
            .and_then(|value| serde_json::from_value(value.clone()).ok())
            .unwrap_or_default();
        programs_outcome(state, profile_parts::clean_action_ids(part.installed))
    });
    log_info!(
        "Perfil portable restaurado",
        serde_json::json!({ "partes": parts, "avisos": warnings })
    );
    Ok(ProfileApplied {
        preferences: preferences::current(),
        parts,
        warnings,
        programs,
        projects,
        library,
    })
}

/// Importa un perfil antes de crear la ventana. Lo usa tanto el comando de la
/// interfaz como el script portable, de modo que ambos caminos tienen
/// exactamente la misma validación y no hay una segunda lógica de instalación.
/// Restaura todas las partes que trae; los programas que falten se ofrecen
/// al abrir Ajustes › Perfiles portables e importar de nuevo.
pub fn import_profile_file(path: &Path) -> Result<Preferences, String> {
    let document = read_profile_document(path)?;
    let applied = apply_profile(&document, None, None)?;
    // Sin ventana aún no se puede ofrecer instalar los programas que falten:
    // quedan apuntados y la app abre Ajustes › Perfiles portables al arrancar
    // con la lista (`profile_pending`).
    if let Some(programs) = applied.programs.filter(|programs| !programs.ids.is_empty()) {
        save_pending_programs(&path.to_string_lossy(), programs.ids);
    }
    Ok(applied.preferences)
}

/// Apunta los programas que la ventana tiene que ofrecer (los de un perfil) o
/// instalar (los marcados en el instalador, sin perfil). Nada si no hay.
pub fn save_pending_programs(profile: &str, ids: Vec<String>) {
    if ids.is_empty() {
        return;
    }
    let pending = PendingPrograms {
        profile: profile.to_string(),
        ids,
    };
    let target = pending_programs_path();
    if let (Some(parent), Ok(json)) = (target.parent(), serde_json::to_string_pretty(&pending)) {
        let _ = std::fs::create_dir_all(parent);
        let _ = std::fs::write(&target, json);
    }
}

/// Los programas de un perfil importado con `--import-profile` (el script
/// portable), para ofrecerlos al abrir la ventana, o los marcados en el
/// instalador (`profile` vacío), que se instalan solos.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingPrograms {
    pub profile: String,
    pub ids: Vec<String>,
}

fn pending_programs_path() -> PathBuf {
    crate::paths::USER_DATA_DIR.join("perfil-programas-pendientes.json")
}

/// Los programas pendientes de un perfil importado por el script, con lo que
/// falta aquí si ya se sabe. Leerlos no los borra: eso lo hace
/// `profile_pending_clear` cuando el usuario cierra la lista.
#[tauri::command(async)]
pub fn profile_pending(state: State<'_, Arc<AppState>>) -> Option<(String, ProgramsOutcome)> {
    let text = std::fs::read_to_string(pending_programs_path()).ok()?;
    let pending: PendingPrograms = serde_json::from_str(&text).ok()?;
    let ids = profile_parts::clean_action_ids(pending.ids);
    if ids.is_empty() {
        return None;
    }
    // Los del instalador se instalan solos: los lleva una sola ventana, y sin
    // esperar a la detección (la cola mira cada uno justo antes de lanzarlo).
    if pending.profile.is_empty() {
        if !crate::app::startup::claim_installs() {
            log_info!("Otra ventana está instalando lo elegido en el instalador");
            return None;
        }
        let missing = Some(crate::packages::install_queue::queue_plan(&ids));
        let outcome = ProgramsOutcome {
            ids,
            missing,
            unknown: Vec::new(),
        };
        return Some((pending.profile, outcome));
    }
    Some((pending.profile, programs_outcome(Some(state.inner()), ids)))
}

#[tauri::command]
pub fn profile_pending_clear() {
    let _ = std::fs::remove_file(pending_programs_path());
}

/// Lo que le queda a la cola del instalador. Se apunta a cada paso: si
/// WTerminal se cierra a medias, la próxima vez sigue por ahí.
#[tauri::command]
pub fn profile_pending_keep(ids: Vec<String>) {
    let ids = profile_parts::clean_action_ids(ids);
    if ids.is_empty() {
        profile_pending_clear();
    } else {
        save_pending_programs("", ids);
    }
}

/// Busca la opción usada por los scripts portables. Se mantiene aquí, junto a
/// la validación del perfil, para que una versión futura pueda ampliar el
/// protocolo sin que cada instalador tenga que conocer rutas internas.
pub fn profile_import_argument() -> Option<PathBuf> {
    let mut args = std::env::args_os().skip(1);
    while let Some(argument) = args.next() {
        if argument == "--import-profile" {
            return args.next().map(PathBuf::from);
        }
    }
    None
}

/// El documento de un perfil con las partes de `parts` (20-12). Los
/// programas, si no se saben ahora, los del perfil que se reescribe.
fn profile_document(
    target: &Path,
    parts: &[String],
    state: Option<&AppState>,
    wait: std::time::Duration,
) -> (Value, Vec<String>) {
    let current = preferences::current();
    let mut warnings = Vec::new();
    let mut written: Vec<String> = Vec::new();
    let mut document = serde_json::json!({
        "schemaVersion": profile_parts::SCHEMA_VERSION,
        "application": "wterminal",
    });
    let has = |part: &str| parts.iter().any(|item| item == part);
    if has("settings") {
        let keys: Vec<String> = current
            .profile_settings_keys
            .split(',')
            .filter(|key| !key.is_empty())
            .map(str::to_string)
            .collect();
        let all = serde_json::to_value(&current).unwrap_or(Value::Null);
        document["preferences"] = profile_parts::settings_subset(all, &keys);
        document["skins"] = serde_json::json!(crate::config::skins::export_bundle());
        written.push("settings".into());
    }
    if has("plugins") {
        document["plugins"] = serde_json::json!(crate::config::plugins::export_bundle());
        written.push("plugins".into());
    }
    if has("programs") {
        let installed = state
            .and_then(|state| installed_programs(state, wait))
            .or_else(|| {
                read_profile_document(target)
                    .ok()
                    .and_then(|previous| previous.pointer("/programs/installed").cloned())
                    .and_then(|value| serde_json::from_value::<Vec<String>>(value).ok())
            });
        match installed {
            Some(installed) => {
                document["programs"] =
                    serde_json::json!(profile_parts::ProgramsPart { installed });
                written.push("programs".into());
            }
            None => warnings.push(
                "Programas: abre «Entorno y dependencias» y espera a que termine la comprobación; sin ella no se sabe qué tienes instalado. El resto del perfil se guardó."
                    .into(),
            ),
        }
    }
    if has("projects") {
        let stored = settings::load_settings();
        let part = profile_parts::ProjectsPart {
            pinned_owners: settings_strings(&stored, "githubPinnedOwners"),
            pinned_repos: settings_strings(&stored, "githubPinnedRepos"),
            repositories: local_repository_names(),
        };
        document["projects"] = serde_json::json!(part);
        written.push("projects".into());
    }
    if has("library") {
        let part = profile_parts::collect_library(&crate::paths::default_scripts_dir());
        if !part.skipped.is_empty() {
            warnings.push(format!(
                "Biblioteca: {} archivos no caben en el perfil (binarios, de más de 512 KiB o por encima de 8 MiB en total).",
                part.skipped.len()
            ));
        }
        document["library"] = serde_json::json!(part);
        written.push("library".into());
    }
    document["parts"] = serde_json::json!(written);
    (document, warnings)
}

/// Escribe el perfil en `target` con las partes elegidas (o las de
/// `profileParts`). Lo usan «Exportar», «Guardar ahora», «Guardar en el
/// perfil actual» y el perfil automático.
pub fn export_profile_to(
    target: &Path,
    parts: Option<Vec<String>>,
    state: Option<&AppState>,
    wait: std::time::Duration,
) -> ProfileTransferResult {
    if !valid_profile_path(target) {
        return ProfileTransferResult::failed(PROFILE_EXTENSIONS_ERROR);
    }
    let parts = profile_parts::parts_list(&parts.map_or_else(
        || preferences::current().profile_parts,
        |parts| parts.join(","),
    ));
    let (document, warnings) = profile_document(target, &parts, state, wait);
    let result = serde_json::to_string_pretty(&document)
        .map_err(|error| error.to_string())
        .and_then(|json| {
            let content = profile_script(target, &json).unwrap_or(json);
            std::fs::write(target, content).map_err(|error| error.to_string())
        });
    match result {
        Ok(()) => ProfileTransferResult {
            ok: true,
            parts: profile_parts::parts_in(&document),
            warnings,
            ..ProfileTransferResult::default()
        },
        Err(error) => ProfileTransferResult::failed(error),
    }
}

/// Exporta un perfil JSON o un script reproducible con las partes elegidas.
/// Los scripts informan explícitamente de lo que incluyen y excluyen: no se
/// convierten en instaladores silenciosos ni transportan credenciales.
#[tauri::command(async)]
pub fn profile_export(
    state: State<'_, Arc<AppState>>,
    path: String,
    parts: Option<Vec<String>>,
) -> ProfileTransferResult {
    export_profile_to(
        Path::new(&path),
        parts,
        Some(state.inner()),
        std::time::Duration::from_secs(30),
    )
}

/// Qué trae un perfil, sin restaurar nada: para elegir qué partes importar.
#[tauri::command(async)]
pub fn profile_inspect(path: String) -> Result<profile_parts::ProfileSummary, String> {
    read_profile_document(Path::new(&path)).map(|document| profile_parts::summarize(&document))
}

/// Qué falta aquí de una lista de programas de un perfil (otra vez, tras
/// abrir Dependencias si al importar aún no se sabía).
#[tauri::command(async)]
pub fn profile_missing_programs(
    state: State<'_, Arc<AppState>>,
    ids: Vec<String>,
) -> ProgramsOutcome {
    programs_outcome(Some(state.inner()), profile_parts::clean_action_ids(ids))
}

/// La carpeta de los perfiles portables (17-11, Romen: «adecuar y centralizar
/// dicha ruta»): `perfiles` dentro de la subcarpeta de configuración de la
/// carpeta propia (`<carpeta propia>\configuracion\perfiles`). Es la misma
/// para la sugerencia, «Exportar perfil» e «Importar perfil», el diálogo de
/// restablecer y el desinstalador, que la conserva siempre: la configuración
/// es de lo que «Borrar la carpeta propia» nunca borra
/// (`first_run::always_kept`) y «Borrar los datos» no toca la carpeta propia.
pub fn profiles_dir() -> PathBuf {
    profiles_dir_for(&preferences::current())
}

fn profiles_dir_for(preferences: &Preferences) -> PathBuf {
    let root = crate::toolchain_store::effective_root(true, &preferences.toolchain_store_dir)
        .unwrap_or_else(crate::toolchain_store::default_root);
    crate::toolchain_store::category_base(&root, crate::toolchain_store::Category::Config)
        .join("perfiles")
}

/// Los perfiles que hay en `dir`, del más nuevo al más viejo.
pub(crate) fn profiles_in(dir: &Path) -> Vec<ProfileEntry> {
    let mut entries: Vec<ProfileEntry> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_file() && valid_profile_path(&entry.path()))
        .map(|entry| {
            let modified_ms = entry
                .metadata()
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |elapsed| elapsed.as_millis() as u64);
            let name = entry.file_name().to_string_lossy().into_owned();
            ProfileEntry {
                auto: name.eq_ignore_ascii_case(&auto_profile_name()),
                name,
                path: entry.path().to_string_lossy().into_owned(),
                modified_ms,
            }
        })
        .collect();
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.modified_ms));
    entries
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileEntry {
    pub name: String,
    pub path: String,
    pub modified_ms: u64,
    /// El perfil automático ([`auto_profile_name`]), no uno del usuario.
    pub auto: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileStatus {
    /// La carpeta de los perfiles ([`profiles_dir`]), exista o no.
    pub dir: String,
    pub profiles: Vec<ProfileEntry>,
    /// Hay algo propio que guardar: algún ajuste distinto del de fábrica o
    /// algún plugin. Sin nada propio, sugerir un perfil no tiene sentido.
    pub customized: bool,
}

/// Lo que la app escribe sola (documentacion/uso/configuracion/
/// ajustes-que-no-se-editan-desde-la-interfaz.md): no cuenta como un ajuste
/// propio que merezca un perfil.
const SELF_WRITTEN_PREFERENCES: [&str; 2] = ["viewportCols", "viewportRows"];

/// Si hay algún ajuste distinto del de fábrica, sin contar los que escribe
/// la app sola.
fn customized_preferences(current: &Preferences) -> bool {
    let without_self_written = |value: Value| match value {
        Value::Object(mut map) => {
            for key in SELF_WRITTEN_PREFERENCES {
                map.remove(key);
            }
            Some(Value::Object(map))
        }
        _ => None,
    };
    let current = serde_json::to_value(current)
        .ok()
        .and_then(without_self_written);
    let defaults = serde_json::to_value(Preferences::default())
        .ok()
        .and_then(without_self_written);
    current != defaults
}

#[tauri::command(async)]
pub fn profile_status() -> ProfileStatus {
    let current = preferences::current();
    let dir = profiles_dir_for(&current);
    let customized =
        customized_preferences(&current) || !crate::config::plugins::export_bundle().is_empty();
    ProfileStatus {
        dir: dir.to_string_lossy().into_owned(),
        profiles: profiles_in(&dir),
        customized,
    }
}

/// El nombre de un perfil guardado sin diálogo: script de la plataforma
/// (`.ps1` en Windows, `.sh` en Linux) con la fecha, sin pisar otro del
/// mismo día.
fn profile_file_name(dir: &Path, app_name: &str, extension: &str, date: &str) -> PathBuf {
    let base = format!("{app_name}-Perfil-{date}");
    let first = dir.join(format!("{base}.{extension}"));
    if !first.exists() {
        return first;
    }
    (2..1000)
        .map(|index| dir.join(format!("{base}-{index}.{extension}")))
        .find(|path| !path.exists())
        .unwrap_or(first)
}

/// «Guardar un perfil ahora» (la sugerencia, el diálogo de restablecer y
/// Ajustes): lo mismo que «Exportar perfil», en la carpeta de los perfiles y
/// sin preguntar dónde.
#[tauri::command(async)]
pub fn profile_save_now(state: State<'_, Arc<AppState>>) -> ProfileTransferResult {
    let dir = profiles_dir();
    if let Err(error) = std::fs::create_dir_all(&dir) {
        return ProfileTransferResult::failed(format!("{}: {error}", dir.display()));
    }
    let extension = if cfg!(windows) { "ps1" } else { "sh" };
    let date = jiff::Zoned::now().strftime("%Y-%m-%d").to_string();
    let target = profile_file_name(&dir, crate::identity::current().name, extension, &date);
    let result = export_profile_to(
        &target,
        None,
        Some(state.inner()),
        std::time::Duration::from_secs(30),
    );
    if result.ok {
        log_info!(
            "Perfil portable guardado en su carpeta",
            serde_json::json!({ "path": target.to_string_lossy() })
        );
    }
    result
}

/// El perfil que WTerminal mantiene solo con los ajustes de cada momento
/// (16-12, Romen: «que cada vez que cambies tus ajustes los mantenga en un
/// perfil de forma automática… y la app siempre tiene una copia con su config
/// más reciente»): uno solo, con nombre fijo, en la carpeta de los perfiles.
/// Los que guarda el usuario quedan aparte y el aviso de «guardar en el
/// perfil» no lo cuenta (`ProfileEntry::auto`).
pub fn auto_profile_name() -> String {
    let extension = if cfg!(windows) { "ps1" } else { "sh" };
    format!(
        "{}-Perfil-automatico.{extension}",
        crate::identity::current().name
    )
}

/// Generación del último cambio: el perfil se escribe 3 s después del último,
/// no una vez por cada uno.
static AUTO_PROFILE_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Tras guardar ajustes: si `profileAutoSave` está encendido y hay algo
/// propio que guardar, reescribe el perfil automático (en segundo plano), con
/// las partes de `profileParts`. Los programas, si la comprobación de
/// Dependencias ya terminó; si no, los que ya tenía (no se espera a ella).
pub fn schedule_auto_profile(state: Option<Arc<AppState>>) {
    use std::sync::atomic::Ordering;
    if cfg!(test) || !preferences::current().profile_auto_save {
        return;
    }
    let generation = AUTO_PROFILE_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = std::thread::Builder::new()
        .name("auto-profile".into())
        .spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(3));
            if AUTO_PROFILE_GENERATION.load(Ordering::SeqCst) != generation {
                return;
            }
            let current = preferences::current();
            if !current.profile_auto_save
                || !(customized_preferences(&current)
                    || !crate::config::plugins::export_bundle().is_empty())
            {
                return;
            }
            let dir = profiles_dir_for(&current);
            if std::fs::create_dir_all(&dir).is_err() {
                return;
            }
            let target = dir.join(auto_profile_name());
            let result =
                export_profile_to(&target, None, state.as_deref(), std::time::Duration::ZERO);
            if result.ok {
                log_debug!(
                    "Perfil automático al día",
                    serde_json::json!({ "path": target.to_string_lossy(), "partes": result.parts })
                );
            } else {
                log_warn!(
                    "No se pudo escribir el perfil automático",
                    serde_json::json!({ "error": result.error })
                );
            }
        });
}

/// «Guardar en el perfil actual» del aviso de ajustes cambiados (21-11):
/// reescribe un perfil que ya existe en la carpeta de los perfiles. Solo
/// acepta uno de esa carpeta: el frontend no puede hacer escribir en
/// cualquier ruta.
#[tauri::command(async)]
pub fn profile_update(state: State<'_, Arc<AppState>>, path: String) -> ProfileTransferResult {
    let dir = profiles_dir();
    let target = Path::new(&path);
    if !profile_inside(&dir, target) {
        return ProfileTransferResult::failed(format!(
            "{path}: no es un perfil de {}",
            dir.display()
        ));
    }
    let result = export_profile_to(
        target,
        None,
        Some(state.inner()),
        std::time::Duration::from_secs(30),
    );
    if result.ok {
        log_info!(
            "Perfil portable actualizado",
            serde_json::json!({ "path": path })
        );
    }
    result
}

/// `target` es un archivo que ya existe directamente dentro de `dir`.
fn profile_inside(dir: &Path, target: &Path) -> bool {
    let (Ok(dir), Ok(target)) = (dir.canonicalize(), target.canonicalize()) else {
        return false;
    };
    target.is_file() && target.parent() == Some(dir.as_path())
}

/// Importa las partes elegidas de un perfil (todas las que trae si no se
/// dice). Dice qué programas faltan para que la interfaz ofrezca instalarlos.
#[tauri::command(async)]
pub fn profile_import(
    state: State<'_, Arc<AppState>>,
    path: String,
    parts: Option<Vec<String>>,
) -> ProfileTransferResult {
    let applied = read_profile_document(Path::new(&path))
        .and_then(|document| apply_profile(&document, parts.as_deref(), Some(state.inner())));
    match applied {
        Ok(applied) => ProfileTransferResult {
            ok: true,
            preferences: Some(payload_for(applied.preferences)),
            warnings: applied.warnings,
            parts: applied.parts,
            programs: applied.programs,
            projects: applied.projects,
            library: applied.library,
            ..ProfileTransferResult::default()
        },
        Err(error) => ProfileTransferResult::failed(error),
    }
}

// ---- Registro (`log:*`) ----

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: &'static str,
    pub slug: &'static str,
    pub version: String,
    pub platform: &'static str,
    /// Créditos definidos en el catálogo de distribución, no en el código: una
    /// build para otro proyecto cambia el JSON y no la aplicación.
    pub developers: Vec<String>,
    /// Perfiles oficiales del catálogo: dueños del proyecto, además de
    /// desarrolladores.
    pub owners: Vec<String>,
    /// Creadores y responsables de la dirección del proyecto.
    pub project_leads: Vec<String>,
    /// Créditos adicionales propios de la distribución. WinSlim puede
    /// reconocer a sus colaboradores sin atribuirlos a LTerminal/Linux.
    pub collaborators: Vec<CollaboratorCredit>,
    /// Dónde vive `settings.json`, para poder abrirlo o respaldarlo a mano.
    pub settings_path: String,
    /// Token efectivo del proceso que pinta esta ventana. En Windows permite
    /// distinguir la elevación de la sesión actual de la preferencia para el
    /// siguiente arranque.
    pub process_elevated: bool,
    /// Hilos de CPU y memoria total: deciden si se sugiere el modo de bajo consumo.
    pub cpu_threads: usize,
    /// Gestores de archivos de este equipo que WTerminal conoce, para elegir
    /// con cuál abrir carpetas (`fileManagerId`). En Windows y macOS, uno.
    pub file_managers: Vec<crate::file_viewers::InstalledManager>,
    pub memory_gb: Option<f32>,
    /// NSudo está instalado y esta copia no puede abrirlo: se ofrece instalar
    /// gsudo (`environments::offer_gsudo`, `offerGsudo`).
    pub nsudo_needs_gsudo: bool,
    /// Corren las pruebas E2E: los avisos que ofrecen instalar algo no salen
    /// (moverían la terminal que miden).
    pub e2e_testing: bool,
    /// La E2E del primer arranque (`LTERMINAL_E2E_FIRST_STEPS=1`, 04-12): la
    /// guía de primeros pasos sale sola como en un primer arranque real, que
    /// en las demás E2E no sale.
    pub e2e_first_steps: bool,
    /// Una copia sin instalar que aún no ha preguntado qué hacer con Windows:
    /// la guía del primer arranque lo ofrece (`first_run::choices`).
    pub windows_choices: Option<crate::platform::first_run::WindowsChoices>,
    /// Solo en E2E (`LTERMINAL_E2E_SETTINGS_SAVE_DELAY_MS`, hasta 5 s): cada
    /// guardado de preferencias espera eso antes de mandarse, para probar lo
    /// que pasa con uno en vuelo al cerrar y volver a abrir Ajustes (build
    /// 120). Fuera de las E2E, siempre 0.
    pub e2e_settings_save_delay_ms: u64,
    /// Se pueden guardar claves de API de las IA: DPAPI en Windows, el
    /// llavero del escritorio en Linux si hay `secret-tool` (17-11).
    pub ai_keys_supported: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollaboratorCredit {
    pub login: &'static str,
    pub role: &'static str,
}

/// El E2E `low-power` simula un equipo de pocos hilos; fuera de las pruebas
/// se ignora.
fn e2e_cpu_threads() -> Option<usize> {
    if std::env::var("LTERMINAL_E2E_TESTING").as_deref() != Ok("1") {
        return None;
    }
    std::env::var("LTERMINAL_E2E_CPU_THREADS")
        .ok()?
        .parse()
        .ok()
}

/// Datos de identidad que el frontend pinta en el título y el panel de ajustes.
#[tauri::command(async)]
pub fn app_info(app: AppHandle) -> AppInfo {
    let identity = identity::current();
    let catalog = crate::github::default_catalog();
    #[cfg(windows)]
    let process_elevated = crate::platform::is_process_elevated();
    #[cfg(not(windows))]
    let process_elevated = false;
    AppInfo {
        name: identity.name,
        slug: identity.slug,
        version: app.package_info().version.to_string(),
        platform: std::env::consts::OS,
        developers: catalog.developers,
        owners: catalog.owners,
        project_leads: catalog.project_leads,
        collaborators: (identity.slug == "wterminal")
            .then_some(vec![CollaboratorCredit {
                login: "Christianlg97",
                role: "Colaborador y desarrollador de WinSlim",
            }])
            .unwrap_or_default(),
        settings_path: settings::settings_path().to_string_lossy().to_string(),
        process_elevated,
        cpu_threads: e2e_cpu_threads().unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(usize::from)
                .unwrap_or(1)
        }),
        file_managers: crate::file_viewers::file_manager_choices(std::env::consts::OS, &|cmd| {
            crate::path_env::which(cmd).is_some()
        })
        .installed,
        memory_gb: crate::environments::ai::total_memory_gb(),
        nsudo_needs_gsudo: crate::environments::offer_gsudo(
            crate::platform::nsudo_path().is_some(),
            &crate::environments::current_nsudo_launcher(),
            std::env::var("LTERMINAL_E2E_TESTING").as_deref() == Ok("1"),
        ),
        e2e_testing: std::env::var("LTERMINAL_E2E_TESTING").as_deref() == Ok("1"),
        e2e_first_steps: std::env::var("LTERMINAL_E2E_TESTING").as_deref() == Ok("1")
            && std::env::var("LTERMINAL_E2E_FIRST_STEPS").as_deref() == Ok("1"),
        windows_choices: crate::platform::first_run::choices(),
        e2e_settings_save_delay_ms: e2e_delay_ms(
            std::env::var("LTERMINAL_E2E_TESTING").as_deref() == Ok("1"),
            std::env::var("LTERMINAL_E2E_SETTINGS_SAVE_DELAY_MS")
                .ok()
                .as_deref(),
        ),
        ai_keys_supported: crate::environments::ai_keys::supported(),
    }
}

/// Un retraso que solo existe en E2E: el de los guardados de preferencias y el
/// del estado de la integración con Windows.
pub(crate) fn e2e_delay_ms(testing: bool, value: Option<&str>) -> u64 {
    if !testing {
        return 0;
    }
    value
        .and_then(|value| value.trim().parse::<u64>().ok())
        .map_or(0, |ms| ms.min(5_000))
}

/// `log:renderer-error`: los errores del frontend acaban en el mismo archivo
/// que los del backend, que es donde se mira cuando algo falla.
#[tauri::command]
pub fn log_frontend_error(payload: Value) {
    log_error!("Error en el frontend", payload);
}

/// Una métrica que nace en el WebView, con el reloj monotónico del navegador.
/// `sinceStartMs` permite reconstruir el camino visible desde el arranque y
/// `durationMs` mide una operación concreta sin depender de la hora del sistema.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrontendPerformancePayload {
    pub metric: String,
    pub kind: String,
    pub since_start_ms: Option<f64>,
    pub duration_ms: Option<f64>,
    pub status: Option<String>,
    pub tab_id: Option<String>,
    pub details: Option<Value>,
}

/// `log:frontend-performance`: une las métricas del navegador al mismo
/// `main.log` que usa el backend. Se descartan nombres imposibles o tiempos no
/// finitos para que un WebView corrupto no genere líneas inanalizables.
#[tauri::command]
pub fn log_frontend_performance(payload: FrontendPerformancePayload) {
    if payload.metric.trim().is_empty()
        || payload.metric.len() > 120
        || payload.kind.len() > 40
        || payload
            .since_start_ms
            .is_some_and(|value| !value.is_finite() || value < 0.0)
        || payload
            .duration_ms
            .is_some_and(|value| !value.is_finite() || value < 0.0)
    {
        return;
    }
    let mut meta = serde_json::json!({
        "metric": payload.metric,
        "kind": payload.kind,
    });
    if let Some(value) = payload.since_start_ms {
        meta["sinceStartMs"] = serde_json::json!(value);
    }
    if let Some(value) = payload.duration_ms {
        meta["durationMs"] = serde_json::json!(value);
    }
    if let Some(value) = payload.status {
        meta["status"] = serde_json::json!(value);
    }
    if let Some(value) = payload.tab_id {
        meta["tabId"] = serde_json::json!(value);
    }
    if let Some(value) = payload.details {
        meta["details"] = value;
    }
    log_info!("Métrica de rendimiento frontend", meta);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_perfil_automatico_se_distingue_de_los_del_usuario() {
        let dir = tempfile::tempdir().unwrap();
        let auto = auto_profile_name();
        assert!(auto.contains("-Perfil-automatico."));
        std::fs::write(dir.path().join(&auto), "# auto").unwrap();
        std::fs::write(dir.path().join("WTerminal-Perfil-2026-12-16.ps1"), "# mío").unwrap();
        let listed = profiles_in(dir.path());
        assert!(
            valid_profile_path(&dir.path().join(&auto)),
            "es un perfil válido más"
        );
        assert_eq!(
            listed.iter().filter(|profile| profile.auto).count(),
            1,
            "{listed:?}"
        );
        assert!(listed
            .iter()
            .any(|profile| !profile.auto && profile.name.ends_with("2026-12-16.ps1")));
    }

    #[test]
    fn solo_se_reescribe_un_perfil_de_su_carpeta() {
        let dir = tempfile::tempdir().unwrap();
        let perfil = dir.path().join("WTerminal-Perfil-2026-11-21.ps1");
        std::fs::write(&perfil, "# perfil").unwrap();
        assert!(profile_inside(dir.path(), &perfil));
        // Uno que no existe, uno de otra carpeta o la propia carpeta: no.
        assert!(!profile_inside(dir.path(), &dir.path().join("otro.ps1")));
        let fuera = tempfile::tempdir().unwrap();
        let ajeno = fuera.path().join("x.ps1");
        std::fs::write(&ajeno, "x").unwrap();
        assert!(!profile_inside(dir.path(), &ajeno));
        assert!(!profile_inside(dir.path(), dir.path()));
        let sub = dir.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        std::fs::write(sub.join("y.ps1"), "y").unwrap();
        assert!(!profile_inside(dir.path(), &sub.join("y.ps1")));
    }

    #[test]
    fn restablecer_solo_toca_lo_elegido_y_sin_eleccion_todo() {
        let Value::Object(defaults) = serde_json::to_value(Preferences::default()).unwrap() else {
            panic!("las preferencias son un objeto");
        };
        let total = defaults.len();
        assert_eq!(reset_patch(defaults.clone(), None).len(), total);
        let elegidas = vec![
            "themeId".to_string(),
            "uiScale".to_string(),
            "noExiste".to_string(),
        ];
        let patch = reset_patch(defaults.clone(), Some(&elegidas));
        assert_eq!(
            patch.keys().map(String::as_str).collect::<Vec<_>>(),
            ["themeId", "uiScale"]
        );
        // Sin elegir nada no se restablece nada (y el comando lo rechaza).
        assert!(reset_patch(defaults, Some(&[])).is_empty());
    }

    #[test]
    fn el_perfil_se_puede_extraer_de_los_dos_scripts() {
        let document = r#"{"schemaVersion":1,"application":"wterminal","preferences":{}}"#;
        for extension in ["sh", "ps1"] {
            let path = Path::new(if extension == "sh" {
                "perfil.sh"
            } else {
                "perfil.ps1"
            });
            let script = profile_script(path, document).expect("script generado");
            let extracted = embedded_profile(path, script.into_bytes()).expect("perfil extraído");
            assert_eq!(String::from_utf8(extracted).unwrap(), document);
        }
    }

    /// Build 120: el retraso de los guardados de preferencias solo existe en
    /// E2E, y con tope.
    #[test]
    fn el_retraso_de_guardar_ajustes_solo_existe_en_e2e() {
        assert_eq!(e2e_delay_ms(false, Some("1200")), 0);
        assert_eq!(e2e_delay_ms(true, Some("1200")), 1200);
        assert_eq!(e2e_delay_ms(true, Some(" 90000 ")), 5000);
        assert_eq!(e2e_delay_ms(true, Some("rápido")), 0);
        assert_eq!(e2e_delay_ms(true, None), 0);
    }

    #[test]
    fn los_perfiles_json_siguen_siendo_validos() {
        assert!(valid_profile_path(Path::new("perfil.wterminal-profile")));
        assert!(valid_profile_path(Path::new("perfil.winslim-profile")));
        assert!(valid_profile_path(Path::new("perfil.lterminal-profile")));
        assert!(valid_profile_path(Path::new("perfil.sh")));
        assert!(valid_profile_path(Path::new("perfil.ps1")));
        assert!(!valid_profile_path(Path::new("perfil.exe")));
    }

    #[test]
    fn lo_que_la_app_escribe_sola_no_cuenta_como_ajuste_propio() {
        let mut current = Preferences::default();
        assert!(!customized_preferences(&current));
        current.viewport_cols = 211;
        current.viewport_rows = 57;
        assert!(
            !customized_preferences(&current),
            "el tamaño medido de la terminal no pide perfil"
        );
        current.terminal_font_size += 1;
        assert!(customized_preferences(&current), "un cambio del usuario sí");
    }

    #[test]
    fn un_perfil_guardado_sin_dialogo_no_pisa_otro_del_mismo_dia() {
        let dir = std::env::temp_dir().join(format!("wterminal-perfiles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let first = profile_file_name(&dir, "WTerminal", "ps1", "2026-11-17");
        assert_eq!(first, dir.join("WTerminal-Perfil-2026-11-17.ps1"));
        std::fs::write(&first, "x").unwrap();
        let second = profile_file_name(&dir, "WTerminal", "ps1", "2026-11-17");
        assert_eq!(second, dir.join("WTerminal-Perfil-2026-11-17-2.ps1"));
        std::fs::write(dir.join("notas.txt"), "x").unwrap();
        // Solo cuentan los perfiles, no cualquier archivo de la carpeta.
        let listed = profiles_in(&dir);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "WTerminal-Perfil-2026-11-17.ps1");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
