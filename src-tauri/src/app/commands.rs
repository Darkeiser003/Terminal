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
) -> Option<TabSummary> {
    let env = match env_id.as_deref().filter(|id| !id.is_empty()) {
        Some(id) => state.environment_by_id(id)?,
        None => state.default_environment()?,
    };
    // La pestaña nueva hereda el directorio de la que estaba en uso: abrir WSL
    // desde un cmd situado en C:\proyecto empieza en /mnt/c/proyecto.
    let inherited = state.tabs.active_cwd();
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
        // La creación del PTY es asíncrona: que todavía no haya una sesión no
        // es un error, pero una pestaña inexistente sí indica una carrera o un
        // frontend desincronizado.
        log_error!(
            "Frontend preparado para una pestaña inexistente",
            serde_json::json!({ "tabId": tab_id, "smokeToken": smoke_token })
        );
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
    Ok(())
}

// ---- pty (`pty-*`) ----

/// `pty-input`
#[tauri::command]
pub fn pty_input(state: State<'_, Arc<AppState>>, tab_id: String, data: String) {
    if data.len() > MAX_PTY_INPUT_CHARS {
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
    let envs = state.environments();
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
    schedule_auto_profile();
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileTransferResult {
    pub ok: bool,
    pub error: Option<String>,
    pub preferences: Option<PreferencesPayload>,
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
        return Err(
            "El perfil debe terminar en .wterminal-profile, .winslim-profile, .lterminal-profile, .sh o .ps1".into(),
        );
    }
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    if bytes.len() > 1_048_576 {
        return Err("El perfil supera 1 MiB".into());
    }
    let bytes = embedded_profile(path, bytes)?;
    let document: Value =
        serde_json::from_slice(&bytes).map_err(|error| format!("Perfil JSON inválido: {error}"))?;
    if document.get("schemaVersion").and_then(Value::as_u64) != Some(1)
        || !matches!(
            document.get("application").and_then(Value::as_str),
            Some("wterminal") | Some("winslim-terminal")
        )
    {
        return Err("Formato o versión de perfil incompatible".into());
    }
    Ok(document)
}

/// Importa un perfil antes de crear la ventana. Lo usa tanto el comando de la
/// interfaz como el script portable, de modo que ambos caminos tienen
/// exactamente la misma validación y no hay una segunda lógica de instalación.
pub fn import_profile_file(path: &Path) -> Result<Preferences, String> {
    let document = read_profile_document(path)?;
    let sanitized =
        preferences::sanitize_preferences(document.get("preferences").unwrap_or(&Value::Null));
    let Value::Object(patch) = serde_json::to_value(&sanitized)
        .map_err(|error| format!("No se pudo serializar el perfil: {error}"))?
    else {
        return Err("El perfil saneado no es un objeto".into());
    };
    if let Some(raw_plugins) = document.get("plugins") {
        let bundle: Vec<crate::config::plugins::PluginTransfer> =
            serde_json::from_value(raw_plugins.clone())
                .map_err(|error| format!("Plugins del perfil inválidos: {error}"))?;
        crate::config::plugins::import_bundle(&bundle)?;
    }
    if settings::save_settings(&patch).is_none() {
        return Err("No se pudo guardar el perfil importado".into());
    }
    Ok(sanitized)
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

/// Exporta preferencias saneadas como perfil JSON o como script reproducible.
/// Los scripts informan explícitamente de lo que incluyen y excluyen: no se
/// convierten en instaladores silenciosos ni transportan credenciales.
#[tauri::command(async)]
pub fn profile_export(path: String) -> ProfileTransferResult {
    let target = Path::new(&path);
    if !valid_profile_path(target) {
        return ProfileTransferResult {
            ok: false,
            error: Some(
                "El perfil debe terminar en .wterminal-profile, .winslim-profile, .lterminal-profile, .sh o .ps1"
                    .into(),
            ),
            preferences: None,
        };
    }
    let document = serde_json::json!({
        "schemaVersion": 1,
        "application": "wterminal",
        "preferences": preferences::current(),
        "plugins": crate::config::plugins::export_bundle(),
    });
    let result = serde_json::to_string_pretty(&document)
        .map_err(|error| error.to_string())
        .and_then(|json| {
            let content = profile_script(target, &json).unwrap_or(json);
            std::fs::write(target, content).map_err(|error| error.to_string())
        });
    match result {
        Ok(()) => ProfileTransferResult {
            ok: true,
            error: None,
            preferences: None,
        },
        Err(error) => ProfileTransferResult {
            ok: false,
            error: Some(error),
            preferences: None,
        },
    }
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
const SELF_WRITTEN_PREFERENCES: [&str; 3] = ["viewportCols", "viewportRows", "fileManagerId"];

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
pub fn profile_save_now() -> ProfileTransferResult {
    let dir = profiles_dir();
    if let Err(error) = std::fs::create_dir_all(&dir) {
        return ProfileTransferResult {
            ok: false,
            error: Some(format!("{}: {error}", dir.display())),
            preferences: None,
        };
    }
    let extension = if cfg!(windows) { "ps1" } else { "sh" };
    let date = chrono::Local::now().format("%Y-%m-%d").to_string();
    let target = profile_file_name(&dir, crate::identity::current().name, extension, &date);
    let result = profile_export(target.to_string_lossy().into_owned());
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
/// propio que guardar, reescribe el perfil automático (en segundo plano).
pub fn schedule_auto_profile() {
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
            let result = profile_export(target.to_string_lossy().into_owned());
            if result.ok {
                log_debug!(
                    "Perfil automático al día",
                    serde_json::json!({ "path": target.to_string_lossy() })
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
pub fn profile_update(path: String) -> ProfileTransferResult {
    let dir = profiles_dir();
    let target = Path::new(&path);
    if !profile_inside(&dir, target) {
        return ProfileTransferResult {
            ok: false,
            error: Some(format!("{path}: no es un perfil de {}", dir.display())),
            preferences: None,
        };
    }
    let result = profile_export(path.clone());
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

#[tauri::command(async)]
pub fn profile_import(path: String) -> ProfileTransferResult {
    let target = Path::new(&path);
    match import_profile_file(target) {
        Ok(sanitized) => ProfileTransferResult {
            ok: true,
            error: None,
            preferences: Some(payload_for(sanitized)),
        },
        Err(error) => ProfileTransferResult {
            ok: false,
            error: Some(error),
            preferences: None,
        },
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
        memory_gb: crate::environments::ai::total_memory_gb(),
        nsudo_needs_gsudo: crate::environments::offer_gsudo(
            crate::platform::nsudo_path().is_some(),
            &crate::environments::current_nsudo_launcher(),
            std::env::var("LTERMINAL_E2E_TESTING").as_deref() == Ok("1"),
        ),
        e2e_testing: std::env::var("LTERMINAL_E2E_TESTING").as_deref() == Ok("1"),
        e2e_first_steps: std::env::var("LTERMINAL_E2E_TESTING").as_deref() == Ok("1")
            && std::env::var("LTERMINAL_E2E_FIRST_STEPS").as_deref() == Ok("1"),
        e2e_settings_save_delay_ms: e2e_settings_save_delay_ms(
            std::env::var("LTERMINAL_E2E_TESTING").as_deref() == Ok("1"),
            std::env::var("LTERMINAL_E2E_SETTINGS_SAVE_DELAY_MS")
                .ok()
                .as_deref(),
        ),
        ai_keys_supported: crate::environments::ai_keys::supported(),
    }
}

/// El retraso de los guardados de preferencias que solo existe en E2E.
fn e2e_settings_save_delay_ms(testing: bool, value: Option<&str>) -> u64 {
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
        assert_eq!(e2e_settings_save_delay_ms(false, Some("1200")), 0);
        assert_eq!(e2e_settings_save_delay_ms(true, Some("1200")), 1200);
        assert_eq!(e2e_settings_save_delay_ms(true, Some(" 90000 ")), 5000);
        assert_eq!(e2e_settings_save_delay_ms(true, Some("rápido")), 0);
        assert_eq!(e2e_settings_save_delay_ms(true, None), 0);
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
