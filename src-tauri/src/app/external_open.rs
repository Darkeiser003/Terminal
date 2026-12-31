//! Quién atiende el contrato público (`app/open_contract.rs`, 11-12).
//!
//! - **Del lado del cliente** ([`dispatch`]): `wterminal open|run|edit|ping|
//!   adopt|handoff-launch|integration`, antes de abrir ninguna ventana. Si hay
//!   una WTerminal escuchando, le manda la petición por la tubería de control
//!   y sale; si no, esta misma copia abre la ventana con la petición como
//!   primera pestaña. `--admin` sin ser administrador pide el UAC aquí: la
//!   copia elevada repite la petición.
//! - **Del lado de la ventana** ([`start_server`], [`handle`]): la tubería de
//!   control de esta copia. Abre la pestaña pedida, escribe en ella lo que
//!   haya que ejecutar (a la vista, como las acciones de los paneles), le
//!   pone su nombre y trae la ventana al frente. Avisa al frontend con el
//!   evento `external-open`.
//! - **La primera pestaña** de una ventana abierta con una petición
//!   ([`apply_startup_request`]).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use super::open_contract::{
    codes, command_line, fill_template, help_text, resolve_shell, AdoptRequest, Cli,
    ControlRequest, ControlResponse, IntegrationCli, OpenRequest, QuoteStyle, WindowTarget,
    CAPABILITIES, CONTRACT_VERSION, EXIT_FAILED, EXIT_OK, EXIT_USAGE,
};
use super::run_rule::RunRule;
use crate::environments::Environment;
use crate::state::AppState;

/// El evento con el que el frontend se entera de una pestaña abierta desde
/// fuera: la pide entera (`adoptTab`) y la enseña.
pub const EXTERNAL_OPEN_EVENT: &str = "external-open";
/// Lo que se espera al inventario completo cuando se pide un entorno que
/// aún no se ha detectado (WSL, lenguajes, IA).
const INVENTORY_WAIT: Duration = Duration::from_secs(45);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalOpenEvent {
    pub tab_id: String,
    pub focus: bool,
}

fn is_elevated() -> bool {
    #[cfg(windows)]
    {
        crate::platform::is_process_elevated()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// E2E y smoke: sin `WTERMINAL_PIPE` explícita no se abre la tubería, para
/// no quedarse la del WTerminal de verdad del usuario.
#[cfg_attr(not(windows), allow(dead_code))]
fn automated() -> bool {
    std::env::var("LTERMINAL_E2E_TESTING").as_deref() == Ok("1")
}

/// La respuesta con los datos de esta copia.
fn stamp(mut response: ControlResponse) -> ControlResponse {
    response.pid = std::process::id();
    response.elevated = is_elevated();
    response.version = env!("CARGO_PKG_VERSION").to_string();
    response.contract = CONTRACT_VERSION;
    response.capabilities = CAPABILITIES.iter().map(|item| item.to_string()).collect();
    response
}

// ------------------------------------------------------ lado ventana ----

/// Abre la tubería de control de esta copia (una vez, en segundo plano).
pub fn start_server(app: AppHandle) {
    #[cfg(windows)]
    {
        use crate::platform::control_pipe;
        if automated() && std::env::var_os(control_pipe::PIPE_ENV).is_none() {
            log_info!("Tubería de control sin abrir: prueba automática sin WTERMINAL_PIPE");
            return;
        }
        let elevated = is_elevated();
        let (Some(name), Some(sid)) = (
            control_pipe::pipe_name(elevated),
            control_pipe::current_user_sid(),
        ) else {
            log_warn!("No se pudo saber el nombre de la tubería de control");
            return;
        };
        let sddl = control_pipe::security_sddl(&sid, elevated);
        let handler_app = app.clone();
        control_pipe::spawn_server(
            name,
            sddl,
            move |line| handle_line(&handler_app, line),
            |name| {
                log_info!(
                    "Tubería de control abierta",
                    serde_json::json!({ "pipe": name })
                )
            },
        );
    }
    #[cfg(not(windows))]
    {
        let _ = app;
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
fn handle_line(app: &AppHandle, line: &str) -> String {
    let response = match ControlRequest::parse_json_line(line) {
        Ok(request) => handle(app, request),
        Err(error) => ControlResponse::failure(codes::BAD_REQUEST, error),
    };
    stamp(response).to_json_line()
}

/// Lo que hace esta ventana con una petición.
pub fn handle(app: &AppHandle, request: ControlRequest) -> ControlResponse {
    let action = request.action();
    log_info!(
        "Petición de la tubería de control",
        serde_json::json!({ "action": action })
    );
    if !matches!(request, ControlRequest::Ping) && !crate::preferences::current().external_control {
        return ControlResponse::failure(
            codes::DISABLED,
            "Esta WTerminal no acepta peticiones de otros programas (Ajustes › Integración).",
        );
    }
    let response = match request {
        ControlRequest::Ping => ControlResponse::success(),
        ControlRequest::Open(request) => open(app, request),
        ControlRequest::Adopt(request) => adopt(app, &request),
    };
    if !response.ok {
        log_warn!(
            "Petición de la tubería de control rechazada",
            serde_json::json!({ "action": action, "code": response.code, "error": response.error })
        );
    }
    response
}

fn open(app: &AppHandle, request: OpenRequest) -> ControlResponse {
    if let Err(error) = request.validate() {
        return ControlResponse::failure(codes::BAD_REQUEST, error);
    }
    // Administrador desde una ventana sin elevar: otra ventana, con UAC.
    if request.admin && !is_elevated() {
        return match launch_elevated(&request) {
            Ok(()) => ControlResponse {
                window: Some("elevated".into()),
                ..ControlResponse::success()
            },
            Err(error) => ControlResponse::failure(codes::CANCELLED, error),
        };
    }
    let preference = crate::preferences::current().external_open_target;
    if request.window.resolve(&preference) == WindowTarget::New {
        return match spawn_new_window(&request) {
            Ok(()) => ControlResponse {
                window: Some("new".into()),
                ..ControlResponse::success()
            },
            Err(error) => ControlResponse::failure(codes::FAILED, error),
        };
    }
    let state = app.state::<Arc<AppState>>();
    match apply_in_window(app, &state, &request, None) {
        Ok(tab_id) => {
            let _ = app.emit(
                EXTERNAL_OPEN_EVENT,
                ExternalOpenEvent {
                    tab_id: tab_id.clone(),
                    focus: request.focus,
                },
            );
            if request.focus {
                focus_window(app);
            }
            ControlResponse {
                tab_id: Some(tab_id),
                window: Some("existing".into()),
                ..ControlResponse::success()
            }
        }
        Err((code, error)) => ControlResponse::failure(code, error),
    }
}

fn adopt(app: &AppHandle, request: &AdoptRequest) -> ControlResponse {
    if let Err(error) = request.validate() {
        return ControlResponse::failure(codes::BAD_REQUEST, error);
    }
    let console = match crate::terminal::handoff::open_console(request) {
        Ok(console) => console,
        Err(error) => {
            return ControlResponse::failure(
                codes::FAILED,
                format!("No se pudieron abrir las tuberías de la consola: {error}"),
            )
        }
    };
    let title = request
        .title
        .clone()
        .filter(|title| !title.trim().is_empty())
        .unwrap_or_else(|| "Consola".to_string());
    let cwd = request.cwd.as_ref().map(PathBuf::from);
    let state = app.state::<Arc<AppState>>();
    match state.tabs.create_adopted_tab(app, console, &title, cwd) {
        Ok(summary) => {
            let _ = app.emit(
                EXTERNAL_OPEN_EVENT,
                ExternalOpenEvent {
                    tab_id: summary.id.clone(),
                    focus: true,
                },
            );
            focus_window(app);
            ControlResponse {
                tab_id: Some(summary.id),
                window: Some("existing".into()),
                ..ControlResponse::success()
            }
        }
        Err(error) => ControlResponse::failure(codes::FAILED, error.to_string()),
    }
}

/// Trae la ventana al frente. El cliente de `wterminal open` ya llamó a
/// `AllowSetForegroundWindow`, así que Windows deja.
fn focus_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn spawn_new_window(request: &OpenRequest) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let mut request = request.clone();
    request.window = WindowTarget::New;
    std::process::Command::new(exe)
        .args(request.to_cli_args())
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("No se pudo abrir otra ventana: {error}"))
}

fn launch_elevated(request: &OpenRequest) -> Result<(), String> {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        let directory = request
            .cwd
            .as_ref()
            .map(PathBuf::from)
            .filter(|path| path.is_dir())
            .unwrap_or_else(crate::paths::home_dir);
        let mut args = request.to_cli_args();
        args.push(crate::platform::windows_integration::ELEVATED_RELAUNCH_ARG.to_string());
        crate::platform::run_elevated(&exe, &args, &directory)
    }
    #[cfg(not(windows))]
    {
        let _ = request;
        Err("Solo disponible en Windows".into())
    }
}

/// La carpeta de la petición: la pedida (la del archivo si es un archivo) o
/// la del script o archivo que se abre. `None` si no hay o no existe.
pub fn request_directory(request: &OpenRequest) -> Option<PathBuf> {
    let candidate = request
        .cwd
        .as_deref()
        .or(request.run.as_deref())
        .or(request.edit.as_deref())
        .map(PathBuf::from)?;
    if candidate.is_dir() {
        return Some(candidate);
    }
    candidate
        .parent()
        .filter(|parent| parent.is_dir())
        .map(Path::to_path_buf)
}

fn environment_for(
    app: &AppHandle,
    state: &Arc<AppState>,
    request: &OpenRequest,
) -> Result<Environment, (&'static str, String)> {
    if let Some(wanted) = request.shell.as_deref() {
        if let Some(found) = resolve_shell(wanted, &state.environments()) {
            return Ok(found.clone());
        }
        // WSL, los lenguajes y las IA llegan con el inventario completo.
        state.start_full_detection(app);
        if state.wait_for_full_inventory(INVENTORY_WAIT).is_some() {
            if let Some(found) = resolve_shell(wanted, &state.environments()) {
                return Ok(found.clone());
            }
        }
        return Err((
            codes::NOT_FOUND,
            format!("No hay ningún entorno «{wanted}» disponible en esta WTerminal."),
        ));
    }
    request
        .run
        .as_deref()
        .and_then(|file| environment_for_file(state, file))
        .or_else(|| state.default_environment())
        .ok_or((
            codes::NOT_FOUND,
            "No se detectó ninguna shell en este sistema.".to_string(),
        ))
}

/// El entorno con el que se ejecuta un archivo según su tipo; `None` si vale
/// el de siempre (también cuando su orden la puso el usuario en Ajustes).
fn environment_for_file(state: &AppState, file: &str) -> Option<Environment> {
    let rule = RunRule::of(file)?;
    if let RunRule::Table(row) = &rule {
        return crate::app::panel_commands::program_environment(state, row.only_windows);
    }
    let kinds = rule.shells();
    if kinds.is_empty() {
        return None;
    }
    crate::app::panel_commands::preferred_script_environment(state, &kinds)
}

/// Lo que se enseña, la orden de verdad y el nombre del script.
type CommandLines = (String, String, String);

/// La línea que hay que escribir en la pestaña (y, si es de un script, lo
/// que se enseña), o `None` si solo se abre.
fn command_for(
    request: &OpenRequest,
    env: &Environment,
) -> Result<Option<CommandLines>, (&'static str, String)> {
    let style = QuoteStyle::for_kind(env.kind);
    if let Some(command) = &request.command {
        return Ok(Some((command.clone(), command.clone(), String::new())));
    }
    if !request.argv.is_empty() {
        let line = command_line(style, &request.argv);
        return Ok(Some((line.clone(), line, String::new())));
    }
    let preferences = crate::preferences::current();
    if let Some(script) = &request.run {
        if !Path::new(script).is_file() {
            return Err((codes::NOT_FOUND, format!("No existe el script «{script}».")));
        }
        let name = Path::new(script)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| script.clone());
        let args: Vec<String> = request.args.iter().map(|arg| style.quote(arg)).collect();
        let Some(rule) = RunRule::of(script) else {
            return Err((
                codes::UNSUPPORTED,
                format!("WTerminal no sabe ejecutar «{name}»: añade su extensión en Ajustes (scriptRunCommands)."),
            ));
        };
        let Some(line) = rule.command(script, env, &args.join(" "), false) else {
            return Err((
                codes::UNSUPPORTED,
                format!("«{name}» no se puede ejecutar desde {}.", env.label),
            ));
        };
        // La orden del usuario se enseña tal cual la escribió.
        if matches!(rule, RunRule::Own(_)) {
            return Ok(Some((line.clone(), line, name)));
        }
        let t = crate::i18n::Translator::new(&crate::i18n::active_language());
        let notice = crate::console_ui::Notice::new(t.t("verb.run", "Ejecutar"), &name, &line);
        let shown = crate::console_ui::decorate(&line, &notice, env, false, &t);
        return Ok(Some((shown, line, name)));
    }
    if let Some(file) = &request.edit {
        if !Path::new(file).exists() {
            return Err((codes::NOT_FOUND, format!("No existe «{file}».")));
        }
        let editor = preferences.association_editor.trim().to_string();
        if editor.is_empty() {
            return Ok(None);
        }
        let line = fill_template(&editor, file, style);
        return Ok(Some((line.clone(), line, String::new())));
    }
    Ok(None)
}

/// Abre la petición en esta ventana: una pestaña nueva o, en el arranque,
/// la primera (`existing_tab`). Devuelve el id de la pestaña.
pub fn apply_in_window(
    app: &AppHandle,
    state: &Arc<AppState>,
    request: &OpenRequest,
    existing_tab: Option<String>,
) -> Result<String, (&'static str, String)> {
    let env = environment_for(app, state, request)?;
    let command = command_for(request, &env)?;
    let directory = request_directory(request);
    let tab_id = match existing_tab {
        Some(tab_id) => {
            let current = state.tabs.environment_of(&tab_id).map(|env| env.id);
            if current.as_deref() != Some(env.id.as_str())
                && state
                    .tabs
                    .spawn_pty(app, &tab_id, &env, directory.as_deref())
            {
                let _ = app.emit(
                    "env-changed",
                    crate::tabs::EnvChangedEvent {
                        tab_id: tab_id.clone(),
                        id: env.id.clone(),
                        label: request.title.clone().unwrap_or_else(|| env.label.clone()),
                    },
                );
            }
            tab_id
        }
        None => state.tabs.create_tab(app, &env, directory.as_deref()).id,
    };
    if let Some(title) = &request.title {
        state.tabs.set_title(&tab_id, Some(title));
    }
    if let Some((shown, line, _name)) = command {
        if !state.tabs.write_command_shown(&tab_id, &shown, &line) {
            return Err((
                codes::FAILED,
                "No se pudo escribir la orden en la pestaña.".to_string(),
            ));
        }
    }
    let missing = request
        .run
        .as_deref()
        .and_then(|file| RunRule::of(file)?.missing_program(file, &env));
    if let Some(program) = missing {
        state.tabs.suggest_missing(app, &tab_id, program);
    }
    log_info!(
        "Pestaña abierta desde fuera",
        serde_json::json!({
            "tabId": tab_id,
            "envId": env.id,
            "runs": request.runs_something(),
            "edit": request.edit.is_some(),
        })
    );
    Ok(tab_id)
}

/// `adopt --start` con una WTerminal abierta: copia los `handle:<n>` de este
/// proceso dentro de la WTerminal `pid` (que los cierra al soltarlos). Las
/// tuberías con nombre no cambian.
fn handles_into_process(mut request: AdoptRequest, pid: u32) -> Result<AdoptRequest, String> {
    use super::open_contract::PipeEndpoint;
    let fields = [
        Some(&mut request.input),
        Some(&mut request.output),
        request.signal.as_mut(),
        request.reference.as_mut(),
    ];
    for value in fields.into_iter().flatten() {
        if let Ok(PipeEndpoint::Handle(raw)) = PipeEndpoint::parse(value) {
            *value = format!("handle:{}", duplicate_handle_into(raw, pid)?);
        }
    }
    Ok(request)
}

#[cfg(windows)]
fn duplicate_handle_into(raw: u64, pid: u32) -> Result<u64, String> {
    use windows::Win32::Foundation::{CloseHandle, DuplicateHandle, DUPLICATE_SAME_ACCESS, HANDLE};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcess, PROCESS_DUP_HANDLE};
    // SAFETY: el handle de origen es de este proceso (heredado) y el destino
    // se abre solo para duplicar; los dos se cierran aquí.
    unsafe {
        let target = OpenProcess(PROCESS_DUP_HANDLE, false, pid)
            .map_err(|error| format!("No se pudo abrir la WTerminal {pid}: {error}"))?;
        let mut copy = HANDLE::default();
        let result = DuplicateHandle(
            GetCurrentProcess(),
            HANDLE(raw as usize as *mut std::ffi::c_void),
            target,
            &mut copy,
            0,
            false,
            DUPLICATE_SAME_ACCESS,
        );
        let _ = CloseHandle(target);
        result.map_err(|error| format!("No se pudo pasar el handle {raw} a WTerminal: {error}"))?;
        Ok(copy.0 as usize as u64)
    }
}

#[cfg(not(windows))]
fn duplicate_handle_into(_raw: u64, _pid: u32) -> Result<u64, String> {
    Err("Los handles solo existen en Windows.".to_string())
}

/// La primera pestaña de una ventana abierta con `wterminal adopt --start`:
/// la consola traspasada, sin la shell de siempre al lado. `false` si no se
/// pudo adoptar (quien llama abre entonces la pestaña de siempre).
pub fn adopt_at_startup(app: &AppHandle, request: &AdoptRequest) -> bool {
    // Como `adopt`, pero sin traer la ventana al frente: aún está oculta y se
    // enseña sola cuando el frontend está listo.
    let result = request
        .validate()
        .map_err(anyhow::Error::msg)
        .and_then(|()| crate::terminal::handoff::open_console(request).map_err(Into::into))
        .and_then(|console| {
            let title = request
                .title
                .clone()
                .filter(|title| !title.trim().is_empty())
                .unwrap_or_else(|| "Consola".to_string());
            let cwd = request.cwd.as_ref().map(PathBuf::from);
            app.state::<Arc<AppState>>()
                .tabs
                .create_adopted_tab(app, console, &title, cwd)
        });
    match result {
        Ok(_) => true,
        Err(error) => {
            log_warn!(
                "No se pudo adoptar la consola del arranque",
                serde_json::json!({ "error": error.to_string() })
            );
            false
        }
    }
}

/// La primera pestaña de una ventana abierta con una petición: ya la creó
/// `lib.rs` con la carpeta pedida; aquí se cambia al entorno pedido (si no
/// estaba aún en el inventario rápido) y se escribe lo que haya que ejecutar.
pub fn apply_startup_request(app: AppHandle, request: OpenRequest) {
    let _ = std::thread::Builder::new()
        .name("startup-request".into())
        .spawn(move || {
            let state = app.state::<Arc<AppState>>();
            let Some(tab_id) = state.tabs.active_tab_id() else {
                return;
            };
            if let Err((code, error)) = apply_in_window(&app, &state, &request, Some(tab_id)) {
                log_warn!(
                    "No se pudo completar la petición de arranque",
                    serde_json::json!({ "code": code, "error": error })
                );
            }
        });
}

/// El entorno de la primera pestaña, si se puede saber ya (inventario
/// rápido): así no nace con otra shell que luego se cambia.
pub fn startup_environment(state: &AppState, request: &OpenRequest) -> Option<Environment> {
    if let Some(wanted) = request.shell.as_deref() {
        return resolve_shell(wanted, &state.environments()).cloned();
    }
    environment_for_file(state, request.run.as_deref()?)
}

// ------------------------------------------------------ lado cliente ----

/// Qué hace `run` después de leer la orden.
#[derive(Debug)]
pub enum Dispatch {
    /// Ya está: salir con este código.
    Exit(i32),
    /// No hay ninguna WTerminal que la atienda: esta copia abre la ventana
    /// con la petición.
    StartWindow(OpenRequest),
    /// `wterminal adopt --start` sin WTerminal abierta: esta copia abre la
    /// ventana y su primera pestaña es la consola traspasada.
    StartWindowAdopt(AdoptRequest),
}

/// Manda una petición a la WTerminal abierta (la elevada si `elevated`).
pub fn send_to_running(request: &ControlRequest, elevated: bool) -> ControlResponse {
    #[cfg(windows)]
    {
        use crate::platform::control_pipe;
        let Some(name) = control_pipe::pipe_name(elevated) else {
            return ControlResponse::failure(codes::FAILED, "Sin nombre de tubería.");
        };
        // La ventana que conteste puede ponerse delante: este proceso lo
        // lanzó el usuario y le cede el permiso (ASFW_ANY).
        // SAFETY: llamada sin punteros.
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(u32::MAX);
        }
        match control_pipe::request(&name, &request.to_json_line(), Duration::from_secs(10)) {
            Ok(line) => ControlResponse::parse_json_line(&line)
                .unwrap_or_else(|error| ControlResponse::failure(codes::FAILED, error)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                ControlResponse::failure(codes::NO_INSTANCE, "No hay ninguna WTerminal escuchando.")
            }
            Err(error) => ControlResponse::failure(codes::FAILED, error.to_string()),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (request, elevated);
        ControlResponse::failure(
            codes::NO_INSTANCE,
            "La tubería de control solo existe en Windows por ahora.",
        )
    }
}

/// Los mensajes van a la consola desde la que se lanzó, si la hay (la build
/// de release es una app de ventana).
fn attach_console() {
    #[cfg(windows)]
    // SAFETY: sin punteros; falla sin más si no hay consola padre.
    unsafe {
        use windows::Win32::System::Console::{
            AttachConsole, GetStdHandle, ATTACH_PARENT_PROCESS, STD_OUTPUT_HANDLE,
        };
        // Quien lanza con la salida redirigida (un programa, el sistema, el
        // E2E) ya la recibe por ahí: no se toca.
        if GetStdHandle(STD_OUTPUT_HANDLE)
            .is_ok_and(|handle| !handle.is_invalid() && !handle.0.is_null())
        {
            return;
        }
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn report(response: &ControlResponse, json: bool) -> i32 {
    use std::io::Write;
    if json {
        let mut out = std::io::stdout();
        let _ = out.write_all(response.to_json_line().as_bytes());
        let _ = out.flush();
    } else if !response.ok {
        eprintln!(
            "WTerminal ({}): {}",
            response.code,
            response.error.clone().unwrap_or_default()
        );
    } else if let Some(tab) = &response.tab_id {
        println!("{tab}");
    }
    response.exit_code()
}

/// La carpeta desde la que se lanzó la orden.
fn here() -> PathBuf {
    std::env::current_dir().unwrap_or_default()
}

fn open_from_cli(mut request: OpenRequest, json: bool) -> Dispatch {
    request.resolve_paths(&here());
    let elevated = is_elevated();
    if request.admin && !elevated {
        return Dispatch::Exit(match launch_elevated(&request) {
            Ok(()) => report(
                &stamp(ControlResponse {
                    window: Some("elevated".into()),
                    ..ControlResponse::success()
                }),
                json,
            ),
            Err(error) => report(
                &stamp(ControlResponse::failure(codes::CANCELLED, error)),
                json,
            ),
        });
    }
    if request.window != WindowTarget::New {
        let response = send_to_running(&ControlRequest::Open(request.clone()), elevated);
        if response.ok || !matches!(response.code.as_str(), codes::NO_INSTANCE | codes::DISABLED) {
            return Dispatch::Exit(report(&response, json));
        }
    }
    Dispatch::StartWindow(request)
}

fn integration_cli(command: IntegrationCli) -> i32 {
    match command {
        IntegrationCli::Status { json } => {
            let status = crate::platform::windows_integration::status();
            if json {
                println!(
                    "{}",
                    serde_json::to_string(&status).unwrap_or_else(|_| "{}".into())
                );
            } else {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&status).unwrap_or_else(|_| "{}".into())
                );
            }
            EXIT_OK
        }
        IntegrationCli::Set { item, enabled } => {
            match crate::platform::windows_integration::set_item(&item, enabled) {
                Ok(_) => EXIT_OK,
                Err(error) => {
                    eprintln!("{error}");
                    if error.contains("desconocido") {
                        EXIT_USAGE
                    } else {
                        EXIT_FAILED
                    }
                }
            }
        }
        IntegrationCli::PsProfile { print } => {
            if print {
                print!("{}", crate::config::programs::ps_integration_script());
                return EXIT_OK;
            }
            match crate::config::programs::write_ps_integration_script() {
                Ok(path) => {
                    println!("{}", path.display());
                    EXIT_OK
                }
                Err(error) => {
                    eprintln!("{error}");
                    EXIT_FAILED
                }
            }
        }
    }
}

/// Como [`dispatch`], pero si va a abrir la ventana espera su turno. Si otra
/// estaba abriéndose, se vuelve a mirar: ya puede atender la petición en una
/// pestaña suya.
pub fn dispatch_in_turn(cli: Result<Cli, String>) -> Dispatch {
    match dispatch(cli.clone()) {
        Dispatch::Exit(code) => Dispatch::Exit(code),
        _ if super::startup::take_turn() => dispatch(cli),
        start => start,
    }
}

/// Atiende una orden del contrato antes de abrir ninguna ventana.
fn dispatch(cli: Result<Cli, String>) -> Dispatch {
    attach_console();
    let cli = match cli {
        Ok(cli) => cli,
        Err(error) => {
            eprintln!("{error}");
            return Dispatch::Exit(EXIT_USAGE);
        }
    };
    match cli {
        Cli::Help => {
            print!("{}", help_text());
            Dispatch::Exit(EXIT_OK)
        }
        Cli::Ping { json } => Dispatch::Exit(report(
            &send_to_running(&ControlRequest::Ping, is_elevated()),
            json,
        )),
        Cli::Adopt {
            request,
            json,
            start,
        } => {
            if !start {
                return Dispatch::Exit(report(
                    &send_to_running(&ControlRequest::Adopt(request), is_elevated()),
                    json,
                ));
            }
            // `--start`: los `handle:<n>` son de este proceso (heredados). Con
            // una WTerminal abierta se copian dentro de ella antes de mandarle
            // la consola; sin ninguna, esta copia abre la ventana con la
            // consola como primera pestaña (sin la shell de siempre al lado).
            let ping = send_to_running(&ControlRequest::Ping, is_elevated());
            if !ping.ok {
                if ping.code == codes::NO_INSTANCE {
                    return Dispatch::StartWindowAdopt(request);
                }
                return Dispatch::Exit(report(&ping, json));
            }
            let request = match handles_into_process(request, ping.pid) {
                Ok(request) => request,
                Err(error) => {
                    return Dispatch::Exit(report(
                        &ControlResponse::failure(codes::FAILED, error),
                        json,
                    ))
                }
            };
            Dispatch::Exit(report(
                &send_to_running(&ControlRequest::Adopt(request), is_elevated()),
                json,
            ))
        }
        Cli::HandoffLaunch {
            command,
            title,
            cwd,
            json,
        } => {
            #[cfg(windows)]
            {
                let cwd = cwd.map(|cwd| super::open_contract::absolute_path(&here(), &cwd));
                Dispatch::Exit(crate::terminal::handoff::launch(&command, title, cwd, json))
            }
            #[cfg(not(windows))]
            {
                let _ = (command, title, cwd, json);
                eprintln!("handoff-launch solo existe en Windows.");
                Dispatch::Exit(EXIT_FAILED)
            }
        }
        Cli::Integration(command) => Dispatch::Exit(integration_cli(command)),
        Cli::HandoffServer => {
            #[cfg(windows)]
            {
                Dispatch::Exit(crate::platform::handoff_server::serve())
            }
            #[cfg(not(windows))]
            {
                Dispatch::Exit(EXIT_FAILED)
            }
        }
        Cli::Open { request, json } => open_from_cli(request, json),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_carpeta_es_la_pedida_o_la_del_archivo() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("x.py");
        std::fs::write(&file, "print(1)").unwrap();
        let as_text = |path: &Path| path.to_string_lossy().into_owned();
        let request = OpenRequest {
            cwd: Some(as_text(dir.path())),
            ..OpenRequest::default()
        };
        assert_eq!(request_directory(&request).as_deref(), Some(dir.path()));
        let request = OpenRequest {
            cwd: Some(as_text(&file)),
            ..OpenRequest::default()
        };
        assert_eq!(request_directory(&request).as_deref(), Some(dir.path()));
        let request = OpenRequest {
            run: Some(as_text(&file)),
            ..OpenRequest::default()
        };
        assert_eq!(request_directory(&request).as_deref(), Some(dir.path()));
        let request = OpenRequest {
            cwd: Some(as_text(&dir.path().join("no").join("existe"))),
            ..OpenRequest::default()
        };
        assert_eq!(request_directory(&request), None);
        assert_eq!(request_directory(&OpenRequest::default()), None);
    }

    #[test]
    fn cada_respuesta_lleva_los_datos_de_esta_copia() {
        let response = stamp(ControlResponse::success());
        assert_eq!(response.pid, std::process::id());
        assert_eq!(response.contract, CONTRACT_VERSION);
        assert_eq!(response.version, env!("CARGO_PKG_VERSION"));
        assert!(response.capabilities.iter().any(|item| item == "adopt"));
    }

    #[test]
    fn el_script_y_la_orden_se_escriben_para_la_shell_de_la_pestana() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("hola mundo.mysh");
        std::fs::write(&script, "x").unwrap();
        let env = Environment {
            id: "pwsh".into(),
            label: "PowerShell 7".into(),
            kind: crate::environments::ShellKind::Powershell,
            ..Environment::default()
        };
        let request = OpenRequest {
            argv: vec!["git".into(), "log".into(), "-n 1".into()],
            ..OpenRequest::default()
        };
        let (_, line, _) = command_for(&request, &env).unwrap().unwrap();
        assert_eq!(line, "& 'git' 'log' '-n 1'");
        let request = OpenRequest {
            run: Some(script.to_string_lossy().into_owned()),
            args: vec!["uno".into()],
            ..OpenRequest::default()
        };
        let (shown, line, name) = command_for(&request, &env).unwrap().unwrap();
        assert!(
            line.ends_with(&format!("mysh '{}' 'uno'", script.to_string_lossy())),
            "{line}"
        );
        assert_eq!(name, "hola mundo.mysh");
        // Lo que se ve en la pestaña es la orden, como en los paneles.
        assert!(shown.contains("mysh"), "{shown}");
        let missing = OpenRequest {
            run: Some(dir.path().join("no.bat").to_string_lossy().into_owned()),
            ..OpenRequest::default()
        };
        assert_eq!(command_for(&missing, &env).unwrap_err().0, codes::NOT_FOUND);
        // Una fila que compila deja lista la carpeta del resultado.
        let source = dir.path().join("x.rs");
        std::fs::write(&source, "fn main() {}").unwrap();
        let request = OpenRequest {
            run: Some(source.to_string_lossy().into_owned()),
            ..OpenRequest::default()
        };
        let (_, line, _) = command_for(&request, &env).unwrap().unwrap();
        assert!(line.contains("rustc --edition 2021"), "{line}");
        assert!(crate::scripts::runners::build_dir().is_dir());
        let unknown = dir.path().join("x.zzz");
        std::fs::write(&unknown, "x").unwrap();
        let request = OpenRequest {
            run: Some(unknown.to_string_lossy().into_owned()),
            ..OpenRequest::default()
        };
        assert_eq!(
            command_for(&request, &env).unwrap_err().0,
            codes::UNSUPPORTED
        );
        // Sin editor en Ajustes, «Abrir» solo abre la pestaña.
        let request = OpenRequest {
            edit: Some(script.to_string_lossy().into_owned()),
            ..OpenRequest::default()
        };
        assert_eq!(command_for(&request, &env).unwrap(), None);
    }
}
