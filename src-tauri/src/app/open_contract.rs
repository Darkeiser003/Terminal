//! El contrato público para pedir sesiones de WTerminal (11-12, Romen: «un
//! contrato o API pública para que el sistema, o cualquier programa, pida
//! sesiones de WTerminal»).
//!
//! Este módulo es puro y no toca el sistema: el modelo de una petición, la
//! línea de órdenes estable (`wterminal open|run|edit|ping|adopt|…`), las URL
//! `wterminal://` y las líneas JSON que viajan por la tubería de control.
//! Quién las atiende está en `app/external_open.rs`; el transporte de Windows,
//! en `platform/windows/control_pipe.rs`. La documentación lo explica entero
//! en documentacion/sistema/integracion-con-windows/.
//!
//! Reglas que no se negocian:
//! - una URL `wterminal://` nunca ejecuta nada ni eleva: solo abre una
//!   pestaña (carpeta, entorno, título);
//! - `admin` siempre pasa por el UAC de Windows: ninguna petición eleva sin
//!   que el usuario lo acepte;
//! - lo que se ejecuta se escribe en la pestaña, a la vista, como si lo
//!   tecleara el usuario.

use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::environments::{Environment, ShellKind, Transport};

/// Versión del contrato. Sube solo si algo deja de ser compatible; los campos
/// nuevos se añaden sin subirla y los desconocidos se ignoran.
pub const CONTRACT_VERSION: u32 = 1;
/// Lo más largo que se acepta en una línea de la tubería.
pub const MAX_REQUEST_BYTES: usize = 64 * 1024;
/// Lo más largo de una orden o una ruta.
const MAX_TEXT_CHARS: usize = 8_000;
const MAX_TITLE_CHARS: usize = 120;
const MAX_ARGS: usize = 256;

/// Lo que sabe hacer esta versión (lo devuelve `ping`).
pub const CAPABILITIES: &[&str] = &[
    "ping",
    "open",
    "run",
    "edit",
    "adopt",
    "window-new",
    "admin-uac",
];

/// Códigos de salida de `wterminal open|run|edit|ping|adopt|…`.
pub const EXIT_OK: i32 = 0;
pub const EXIT_FAILED: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_NO_INSTANCE: i32 = 3;
pub const EXIT_CANCELLED: i32 = 4;

/// Los `code` de una respuesta.
pub mod codes {
    pub const OK: &str = "ok";
    pub const BAD_REQUEST: &str = "bad-request";
    pub const DISABLED: &str = "disabled";
    pub const NOT_FOUND: &str = "not-found";
    pub const NO_INSTANCE: &str = "no-instance";
    pub const FAILED: &str = "failed";
    pub const CANCELLED: &str = "cancelled";
    pub const UNSUPPORTED: &str = "unsupported";
}

/// Dónde se abre lo pedido.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowTarget {
    /// Lo que diga Ajustes (`externalOpenTarget`).
    #[default]
    Auto,
    /// Pestaña nueva en la ventana abierta; si no hay ninguna, ventana nueva.
    Tab,
    /// Siempre una ventana nueva.
    New,
}

impl WindowTarget {
    pub fn parse(value: &str) -> Option<WindowTarget> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" | "" => Some(WindowTarget::Auto),
            "tab" | "existing" | "last" => Some(WindowTarget::Tab),
            "new" | "window" => Some(WindowTarget::New),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            WindowTarget::Auto => "auto",
            WindowTarget::Tab => "tab",
            WindowTarget::New => "new",
        }
    }

    /// `Auto` resuelto con la preferencia (`tab` o `window`).
    pub fn resolve(self, preference: &str) -> WindowTarget {
        match self {
            WindowTarget::Auto if preference == "window" => WindowTarget::New,
            WindowTarget::Auto => WindowTarget::Tab,
            other => other,
        }
    }
}

/// Una pestaña pedida desde fuera. Todos los campos son opcionales: sin
/// ninguno se abre una pestaña con el entorno de fábrica.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OpenRequest {
    /// Carpeta de la pestaña. Si es un archivo, la suya.
    pub cwd: Option<String>,
    /// El entorno: un id del selector (`cmd`, `pwsh`, `wsl:Ubuntu`…) o un
    /// alias (`wsl`, `bash`, `python`…). `--profile` es lo mismo.
    pub shell: Option<String>,
    /// Una línea que se escribe en la pestaña al abrirse.
    pub command: Option<String>,
    /// Una orden ya partida en argumentos (`wterminal open -- git status`):
    /// WTerminal la cita para la shell de la pestaña.
    pub argv: Vec<String>,
    /// Un script que se ejecuta con la regla de WTerminal (el verbo
    /// «Ejecutar en WTerminal»), en su carpeta.
    pub run: Option<String>,
    /// Argumentos del script de `run`.
    pub args: Vec<String>,
    /// Un archivo que se abre con el editor de Ajustes (`associationEditor`,
    /// el verbo «Abrir con WTerminal»); sin editor, solo la pestaña en su
    /// carpeta.
    pub edit: Option<String>,
    /// El nombre de la pestaña.
    pub title: Option<String>,
    /// Administrador: siempre con el UAC de Windows.
    pub admin: bool,
    pub window: WindowTarget,
    /// Traer la ventana al frente.
    pub focus: bool,
}

impl Default for OpenRequest {
    fn default() -> Self {
        OpenRequest {
            cwd: None,
            shell: None,
            command: None,
            argv: Vec::new(),
            run: None,
            args: Vec::new(),
            edit: None,
            title: None,
            admin: false,
            window: WindowTarget::Auto,
            focus: true,
        }
    }
}

fn check_text(name: &str, value: &str, max: usize) -> Result<(), String> {
    if value.contains('\0') {
        return Err(format!("«{name}» lleva un carácter nulo."));
    }
    if value.chars().count() > max {
        return Err(format!("«{name}» es demasiado largo (máximo {max})."));
    }
    Ok(())
}

impl OpenRequest {
    /// Lo que se va a ejecutar en la pestaña, si algo.
    pub fn runs_something(&self) -> bool {
        self.command.is_some() || !self.argv.is_empty() || self.run.is_some()
    }

    /// Las rutas escritas en una terminal son de su carpeta, y la ventana que
    /// atiende la petición está en otra.
    pub fn resolve_paths(&mut self, base: &Path) {
        for path in [&mut self.cwd, &mut self.run, &mut self.edit]
            .into_iter()
            .flatten()
        {
            *path = absolute_path(base, path);
        }
    }

    /// Las reglas de una petición bien formada.
    pub fn validate(&self) -> Result<(), String> {
        let actions = [
            self.command.is_some(),
            !self.argv.is_empty(),
            self.run.is_some(),
            self.edit.is_some(),
        ]
        .iter()
        .filter(|set| **set)
        .count();
        if actions > 1 {
            return Err(
                "Solo una cosa a la vez: --command, -- <orden>, --run o --edit.".to_string(),
            );
        }
        if let Some(command) = &self.command {
            check_text("command", command, MAX_TEXT_CHARS)?;
            if command.contains(['\r', '\n']) {
                return Err("La orden tiene que ser una sola línea.".to_string());
            }
            if command.trim().is_empty() {
                return Err("La orden está vacía.".to_string());
            }
        }
        if self.argv.len() > MAX_ARGS || self.args.len() > MAX_ARGS {
            return Err(format!("Demasiados argumentos (máximo {MAX_ARGS})."));
        }
        for value in self.argv.iter().chain(&self.args) {
            check_text("argumento", value, MAX_TEXT_CHARS)?;
            if value.contains(['\r', '\n']) {
                return Err("Un argumento no puede llevar saltos de línea.".to_string());
            }
        }
        if !self.args.is_empty() && self.run.is_none() {
            return Err("Los argumentos de script van con --run (o `wterminal run`).".to_string());
        }
        for (name, value) in [
            ("cwd", &self.cwd),
            ("shell", &self.shell),
            ("run", &self.run),
            ("edit", &self.edit),
        ] {
            if let Some(value) = value {
                check_text(name, value, MAX_TEXT_CHARS)?;
                if value.trim().is_empty() {
                    return Err(format!("«{name}» está vacío."));
                }
            }
        }
        if let Some(title) = &self.title {
            check_text("title", title, MAX_TITLE_CHARS)?;
            if title.chars().any(char::is_control) {
                return Err("El título no puede llevar caracteres de control.".to_string());
            }
        }
        Ok(())
    }

    /// La misma petición como argumentos de `wterminal`, para abrirla en otro
    /// proceso (ventana nueva o copia elevada).
    pub fn to_cli_args(&self) -> Vec<String> {
        let mut args = vec!["open".to_string()];
        let mut push = |flag: &str, value: &Option<String>| {
            if let Some(value) = value {
                args.push(flag.to_string());
                args.push(value.clone());
            }
        };
        push("--cwd", &self.cwd);
        push("--shell", &self.shell);
        push("--title", &self.title);
        push("--command", &self.command);
        push("--run", &self.run);
        push("--edit", &self.edit);
        if self.admin {
            args.push("--admin".to_string());
        }
        args.push("--window".to_string());
        args.push(self.window.as_str().to_string());
        if !self.focus {
            args.push("--no-focus".to_string());
        }
        for arg in &self.args {
            args.push("--arg".to_string());
            args.push(arg.clone());
        }
        if !self.argv.is_empty() {
            args.push("--".to_string());
            args.extend(self.argv.iter().cloned());
        }
        args
    }
}

/// Un extremo de la consola traspasada: una tubería con nombre que WTerminal
/// abre, o un handle que el sistema ya duplicó dentro del proceso de
/// WTerminal (`DuplicateHandle`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipeEndpoint {
    Pipe(String),
    Handle(u64),
}

impl PipeEndpoint {
    pub fn parse(value: &str) -> Result<PipeEndpoint, String> {
        let value = value.trim();
        if let Some(number) = value.strip_prefix("handle:") {
            return number
                .trim()
                .parse::<u64>()
                .ok()
                .filter(|handle| *handle != 0)
                .map(PipeEndpoint::Handle)
                .ok_or_else(|| format!("Handle no válido: «{value}»."));
        }
        let lower = value.to_ascii_lowercase();
        if lower.starts_with(r"\\.\pipe\") && value.len() > r"\\.\pipe\".len() {
            if value.contains(['\0', '\r', '\n']) || value.len() > 256 {
                return Err(format!("Tubería no válida: «{value}»."));
            }
            return Ok(PipeEndpoint::Pipe(value.to_string()));
        }
        Err(format!(
            "«{value}» no es una tubería (\\\\.\\pipe\\…) ni un handle (handle:<número>)."
        ))
    }
}

/// El traspaso de una consola (handoff): las tuberías VT de una consola que
/// ya existe, para que WTerminal la pinte en una pestaña. Es lo que recibe
/// `ITerminalHandoff::EstablishPtyHandoff` en Windows Terminal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AdoptRequest {
    /// Donde WTerminal escribe lo que se teclea (entrada VT de la consola).
    pub input: String,
    /// De donde WTerminal lee lo que pinta la consola (salida VT).
    pub output: String,
    /// La tubería de señales de ConPTY (cambio de tamaño); opcional.
    pub signal: Option<String>,
    /// Un handle que mantiene viva la sesión mientras exista la pestaña;
    /// se cierra al cerrarla. Opcional.
    pub reference: Option<String>,
    /// El proceso cliente: la pestaña termina cuando él termina.
    pub client_pid: Option<u32>,
    pub title: Option<String>,
    pub cwd: Option<String>,
}

impl AdoptRequest {
    pub fn validate(&self) -> Result<(), String> {
        PipeEndpoint::parse(&self.input)?;
        PipeEndpoint::parse(&self.output)?;
        for value in [&self.signal, &self.reference].into_iter().flatten() {
            PipeEndpoint::parse(value)?;
        }
        if let Some(title) = &self.title {
            check_text("title", title, MAX_TITLE_CHARS)?;
            if title.chars().any(char::is_control) {
                return Err("El título no puede llevar caracteres de control.".to_string());
            }
        }
        if let Some(cwd) = &self.cwd {
            check_text("cwd", cwd, MAX_TEXT_CHARS)?;
        }
        Ok(())
    }
}

/// Lo que viaja por la tubería de control, una línea JSON por petición:
/// `{"v":1,"action":"open",…}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlRequest {
    Ping,
    Open(OpenRequest),
    Adopt(AdoptRequest),
}

impl ControlRequest {
    pub fn action(&self) -> &'static str {
        match self {
            ControlRequest::Ping => "ping",
            ControlRequest::Open(_) => "open",
            ControlRequest::Adopt(_) => "adopt",
        }
    }

    pub fn to_json_line(&self) -> String {
        let mut object = match self {
            ControlRequest::Ping => Map::new(),
            ControlRequest::Open(request) => match serde_json::to_value(request) {
                Ok(Value::Object(map)) => map,
                _ => Map::new(),
            },
            ControlRequest::Adopt(request) => match serde_json::to_value(request) {
                Ok(Value::Object(map)) => map,
                _ => Map::new(),
            },
        };
        object.insert("v".into(), Value::from(CONTRACT_VERSION));
        object.insert("action".into(), Value::from(self.action()));
        let mut line = Value::Object(object).to_string();
        line.push('\n');
        line
    }

    pub fn parse_json_line(line: &str) -> Result<ControlRequest, String> {
        if line.len() > MAX_REQUEST_BYTES {
            return Err("La petición es demasiado larga.".to_string());
        }
        let value: Value = serde_json::from_str(line.trim())
            .map_err(|error| format!("JSON no válido: {error}"))?;
        let Value::Object(object) = value else {
            return Err("La petición tiene que ser un objeto JSON.".to_string());
        };
        let version = object.get("v").and_then(Value::as_u64).unwrap_or(1);
        if version == 0 || version > u64::from(CONTRACT_VERSION) {
            return Err(format!(
                "Versión del contrato no admitida: {version} (esta WTerminal habla la {CONTRACT_VERSION})."
            ));
        }
        let action = object
            .get("action")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        let payload = Value::Object(object);
        match action.as_str() {
            "ping" => Ok(ControlRequest::Ping),
            "open" => {
                let request: OpenRequest = serde_json::from_value(payload)
                    .map_err(|error| format!("Petición «open» no válida: {error}"))?;
                request.validate()?;
                Ok(ControlRequest::Open(request))
            }
            "adopt" => {
                let request: AdoptRequest = serde_json::from_value(payload)
                    .map_err(|error| format!("Petición «adopt» no válida: {error}"))?;
                request.validate()?;
                Ok(ControlRequest::Adopt(request))
            }
            "" => Err("Falta «action» (ping, open o adopt).".to_string()),
            other => Err(format!("Acción desconocida: «{other}».")),
        }
    }
}

/// La respuesta, también una línea JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ControlResponse {
    pub ok: bool,
    pub code: String,
    pub error: Option<String>,
    pub tab_id: Option<String>,
    /// `existing` (pestaña en esta ventana), `new` (otra ventana) o
    /// `elevated` (otra ventana tras el UAC).
    pub window: Option<String>,
    pub pid: u32,
    pub elevated: bool,
    pub version: String,
    pub contract: u32,
    pub capabilities: Vec<String>,
}

impl ControlResponse {
    pub fn success() -> ControlResponse {
        ControlResponse {
            ok: true,
            code: codes::OK.to_string(),
            ..ControlResponse::default()
        }
    }

    pub fn failure(code: &str, error: impl Into<String>) -> ControlResponse {
        ControlResponse {
            ok: false,
            code: code.to_string(),
            error: Some(error.into()),
            ..ControlResponse::default()
        }
    }

    pub fn to_json_line(&self) -> String {
        let mut line = serde_json::to_string(self).unwrap_or_else(|_| "{}".to_string());
        line.push('\n');
        line
    }

    pub fn parse_json_line(line: &str) -> Result<ControlResponse, String> {
        serde_json::from_str(line.trim()).map_err(|error| format!("Respuesta no válida: {error}"))
    }

    /// El código de salida de la orden que la recibió.
    pub fn exit_code(&self) -> i32 {
        if self.ok {
            return EXIT_OK;
        }
        match self.code.as_str() {
            codes::BAD_REQUEST => EXIT_USAGE,
            codes::NO_INSTANCE => EXIT_NO_INSTANCE,
            codes::CANCELLED => EXIT_CANCELLED,
            _ => EXIT_FAILED,
        }
    }
}

/// Lo que se puede pedir sobre la integración desde la línea de órdenes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntegrationCli {
    Status { json: bool },
    Set { item: String, enabled: bool },
    PsProfile { print: bool },
}

/// Una orden de `wterminal` que no abre la ventana por sí misma (o que la
/// abre con una petición).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cli {
    Open {
        request: OpenRequest,
        json: bool,
    },
    Ping {
        json: bool,
    },
    Adopt {
        request: AdoptRequest,
        json: bool,
        /// `--start`: si no hay ninguna WTerminal escuchando, esta copia abre
        /// la ventana con la consola como primera (y única) pestaña. Los
        /// `handle:<n>` tienen que ser válidos en este proceso (heredados).
        start: bool,
    },
    HandoffLaunch {
        command: Vec<String>,
        title: Option<String>,
        cwd: Option<String>,
        json: bool,
    },
    Integration(IntegrationCli),
    /// `handoff-server` (COM añade `-Embedding`): el servidor de traspaso de
    /// consolas de la terminal predeterminada (`handoff_server.rs`).
    HandoffServer,
    Help,
}

/// Los argumentos internos que `lib.rs` convierte en variables de entorno
/// (`--wterminal-…`) y la marca del relanzamiento elevado: no son la orden.
fn strip_internal_arguments(args: &[String]) -> Vec<String> {
    const WITH_VALUE: &[&str] = &[
        "--wterminal-smoke-token",
        "--wterminal-log-file",
        "--wterminal-e2e-app-data-dir",
        "--wterminal-e2e-pipe",
    ];
    let mut kept = Vec::new();
    let mut iter = args.iter();
    while let Some(argument) = iter.next() {
        if argument == crate::platform::windows_integration::ELEVATED_RELAUNCH_ARG {
            continue;
        }
        if WITH_VALUE.contains(&argument.as_str()) {
            iter.next();
            continue;
        }
        if argument.starts_with("--wterminal-") {
            continue;
        }
        kept.push(argument.clone());
    }
    kept
}

/// Lee un valor `--opción valor` o `--opción=valor`.
fn take_value(
    flag: &str,
    inline: Option<&str>,
    rest: &mut std::slice::Iter<'_, String>,
) -> Result<String, String> {
    match inline {
        Some(value) => Ok(value.to_string()),
        None => rest
            .next()
            .cloned()
            .ok_or_else(|| format!("Falta el valor de {flag}.")),
    }
}

/// Una carpeta de la línea de órdenes. Entre comillas y acabada en barra
/// (`"C:\"`, como la pasa el Explorador en la raíz de un disco), Windows lee
/// `\"` como una comilla: aquí vuelve a ser la barra.
fn folder_value(value: String) -> String {
    match value.strip_suffix('"') {
        Some(path) if cfg!(windows) => format!(r"{path}\"),
        _ => value,
    }
}

/// Una ruta como se ve desde `base`, sin `.` ni `..`.
pub fn absolute_path(base: &Path, path: &str) -> String {
    let mut absolute = PathBuf::new();
    for component in base.join(path).components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                absolute.pop();
            }
            part => absolute.push(part),
        }
    }
    absolute.to_string_lossy().into_owned()
}

/// Las opciones comunes de `open`, `run` y `edit`. Devuelve `Ok(false)` si
/// `argument` no es una opción conocida.
fn parse_open_option(
    argument: &str,
    request: &mut OpenRequest,
    json: &mut bool,
    rest: &mut std::slice::Iter<'_, String>,
) -> Result<bool, String> {
    let (flag, inline) = match argument.split_once('=') {
        Some((flag, value)) if flag.starts_with("--") => (flag, Some(value)),
        _ => (argument, None),
    };
    match flag {
        "--cwd" | "-d" | "--dir" | "--directory" => {
            request.cwd = Some(folder_value(take_value(flag, inline, rest)?))
        }
        "--shell" | "--profile" | "-p" | "--env" => {
            request.shell = Some(take_value(flag, inline, rest)?)
        }
        "--command" | "-c" => request.command = Some(take_value(flag, inline, rest)?),
        "--run" => request.run = Some(take_value(flag, inline, rest)?),
        "--arg" => request.args.push(take_value(flag, inline, rest)?),
        "--edit" => request.edit = Some(take_value(flag, inline, rest)?),
        "--title" | "-t" => request.title = Some(take_value(flag, inline, rest)?),
        "--admin" | "--elevated" => request.admin = true,
        "--window" | "-w" => {
            let value = take_value(flag, inline, rest)?;
            request.window = WindowTarget::parse(&value)
                .ok_or_else(|| format!("--window admite auto, tab o new; no «{value}»."))?;
        }
        "--new-window" => request.window = WindowTarget::New,
        "--tab" | "--existing" => request.window = WindowTarget::Tab,
        "--no-focus" => request.focus = false,
        "--focus" => request.focus = true,
        "--json" => *json = true,
        _ => return Ok(false),
    }
    Ok(true)
}

fn parse_open(args: &[String], positional: Option<&str>) -> Result<Cli, String> {
    let mut request = OpenRequest::default();
    let mut json = false;
    let mut rest = args.iter();
    while let Some(argument) = rest.next() {
        if argument == "--" {
            request.argv = rest.by_ref().cloned().collect();
            break;
        }
        if parse_open_option(argument, &mut request, &mut json, &mut rest)? {
            continue;
        }
        match positional {
            // `run <archivo> [args…]`: lo que va detrás del archivo es del
            // script, también si empieza por guiones.
            Some("run") if request.run.is_none() && !argument.starts_with('-') => {
                request.run = Some(argument.clone());
                request.args.extend(rest.by_ref().cloned());
                break;
            }
            Some("edit") if request.edit.is_none() && !argument.starts_with('-') => {
                request.edit = Some(argument.clone());
            }
            _ => {
                return Err(format!(
                    "Opción desconocida: «{argument}». Ayuda: wterminal help"
                ))
            }
        }
    }
    match positional {
        Some("run") if request.run.is_none() => {
            return Err("Falta el script: wterminal run <archivo> [argumentos…]".to_string())
        }
        Some("edit") if request.edit.is_none() => {
            return Err("Falta el archivo: wterminal edit <archivo>".to_string())
        }
        _ => {}
    }
    request.validate()?;
    Ok(Cli::Open { request, json })
}

fn parse_adopt(args: &[String]) -> Result<Cli, String> {
    let mut request = AdoptRequest::default();
    let mut json = false;
    let mut start = false;
    let mut rest = args.iter();
    while let Some(argument) = rest.next() {
        let (flag, inline) = match argument.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => (flag, Some(value)),
            _ => (argument.as_str(), None),
        };
        match flag {
            "--input" | "--in" => request.input = take_value(flag, inline, &mut rest)?,
            "--output" | "--out" => request.output = take_value(flag, inline, &mut rest)?,
            "--signal" => request.signal = Some(take_value(flag, inline, &mut rest)?),
            "--reference" | "--ref" => {
                request.reference = Some(take_value(flag, inline, &mut rest)?)
            }
            "--client-pid" | "--pid" => {
                let value = take_value(flag, inline, &mut rest)?;
                request.client_pid = Some(
                    value
                        .parse()
                        .map_err(|_| format!("--client-pid espera un número, no «{value}»."))?,
                );
            }
            "--title" | "-t" => request.title = Some(take_value(flag, inline, &mut rest)?),
            "--cwd" | "-d" => {
                request.cwd = Some(folder_value(take_value(flag, inline, &mut rest)?))
            }
            "--json" => json = true,
            "--start" => start = true,
            _ => return Err(format!("Opción desconocida para adopt: «{argument}».")),
        }
    }
    if request.input.is_empty() || request.output.is_empty() {
        return Err("adopt necesita --input y --output.".to_string());
    }
    request.validate()?;
    Ok(Cli::Adopt {
        request,
        json,
        start,
    })
}

fn parse_handoff_launch(args: &[String]) -> Result<Cli, String> {
    let mut title = None;
    let mut cwd = None;
    let mut json = false;
    let mut command = Vec::new();
    let mut rest = args.iter();
    while let Some(argument) = rest.next() {
        let (flag, inline) = match argument.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => (flag, Some(value)),
            _ => (argument.as_str(), None),
        };
        match flag {
            "--" => {
                command = rest.by_ref().cloned().collect();
                break;
            }
            "--title" | "-t" => title = Some(take_value(flag, inline, &mut rest)?),
            "--cwd" | "-d" => cwd = Some(folder_value(take_value(flag, inline, &mut rest)?)),
            "--json" => json = true,
            _ => {
                command.push(argument.clone());
                command.extend(rest.by_ref().cloned());
                break;
            }
        }
    }
    if command.is_empty() {
        return Err(
            "Falta la orden: wterminal handoff-launch -- <programa> [argumentos…]".to_string(),
        );
    }
    Ok(Cli::HandoffLaunch {
        command,
        title,
        cwd,
        json,
    })
}

fn parse_switch(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "on" | "1" | "true" | "si" | "sí" | "yes" | "enable" => Some(true),
        "off" | "0" | "false" | "no" | "disable" => Some(false),
        _ => None,
    }
}

fn parse_integration(args: &[String]) -> Result<Cli, String> {
    let json = args.iter().any(|argument| argument == "--json");
    let words: Vec<&String> = args
        .iter()
        .filter(|argument| *argument != "--json")
        .collect();
    match words.first().map(|word| word.as_str()) {
        None | Some("status") => Ok(Cli::Integration(IntegrationCli::Status { json })),
        Some("set") => {
            let (Some(item), Some(value)) = (words.get(1), words.get(2)) else {
                return Err("Uso: wterminal integration set <elemento> on|off".to_string());
            };
            let enabled =
                parse_switch(value).ok_or_else(|| format!("«{value}» no es on ni off."))?;
            Ok(Cli::Integration(IntegrationCli::Set {
                item: item.to_string(),
                enabled,
            }))
        }
        Some("ps-profile") => Ok(Cli::Integration(IntegrationCli::PsProfile {
            print: words.iter().any(|word| *word == "--print"),
        })),
        Some(other) => Err(format!(
            "Subórden desconocida: «{other}». Usa status, set o ps-profile."
        )),
    }
}

/// La orden de `wterminal`, si la línea lleva una (`None` es el arranque de
/// siempre, con o sin los argumentos de prueba).
pub fn parse_cli(raw: &[String]) -> Option<Result<Cli, String>> {
    let args = strip_internal_arguments(raw);
    // Lo que ya usaban los menús del Explorador antes del contrato.
    if let Some(position) = args.iter().position(|argument| argument == "--open-path") {
        let Some(path) = args.get(position + 1) else {
            return Some(Err("Falta la ruta de --open-path.".to_string()));
        };
        let request = OpenRequest {
            cwd: Some(folder_value(path.clone())),
            ..OpenRequest::default()
        };
        return Some(Ok(Cli::Open {
            request,
            json: false,
        }));
    }
    let first = args.first()?;
    if first.to_ascii_lowercase().starts_with("wterminal:") {
        return Some(parse_url(first).map(|request| Cli::Open {
            request,
            json: false,
        }));
    }
    let rest = &args[1..];
    Some(match first.as_str() {
        "open" => parse_open(rest, None),
        "run" => parse_open(rest, Some("run")),
        "edit" => parse_open(rest, Some("edit")),
        "ping" => Ok(Cli::Ping {
            json: rest.iter().any(|argument| argument == "--json"),
        }),
        "adopt" => parse_adopt(rest),
        "handoff-launch" => parse_handoff_launch(rest),
        "integration" => parse_integration(rest),
        "handoff-server" => Ok(Cli::HandoffServer),
        "help" | "--help" | "-h" | "/?" => Ok(Cli::Help),
        _ => return None,
    })
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => out.push(b' '),
            b'%' if index + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        out.push(byte);
                        index += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            byte => out.push(byte),
        }
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `wterminal://open?cwd=…&shell=…&title=…&window=…`. Una URL puede venir de
/// una página web: nunca ejecuta nada ni eleva, así que `command`, `run`,
/// `edit` y `admin` se ignoran (y lo dice el log de quien la atiende).
pub fn parse_url(url: &str) -> Result<OpenRequest, String> {
    let lower = url.to_ascii_lowercase();
    let start = if lower.starts_with("wterminal://") {
        "wterminal://".len()
    } else if lower.starts_with("wterminal:") {
        "wterminal:".len()
    } else {
        return Err("No es una URL wterminal://".to_string());
    };
    let rest = &url[start..];
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let action = path.trim_matches('/').to_ascii_lowercase();
    if !matches!(action.as_str(), "" | "open" | "new-tab" | "tab") {
        return Err(format!("La URL solo admite «open», no «{action}»."));
    }
    let mut request = OpenRequest::default();
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let value = percent_decode(value);
        match key.to_ascii_lowercase().as_str() {
            "cwd" | "dir" | "path" => request.cwd = Some(value),
            "shell" | "profile" | "env" => request.shell = Some(value),
            "title" => request.title = Some(value),
            "window" => {
                request.window = WindowTarget::parse(&value).unwrap_or(WindowTarget::Auto);
            }
            // Lo que ejecutaría o elevaría: nunca desde una URL.
            _ => {}
        }
    }
    request.validate()?;
    Ok(request)
}

/// Los parámetros de una URL que se ignoran a propósito (para el log).
pub fn ignored_url_keys(url: &str) -> Vec<String> {
    let query = url.split_once('?').map(|(_, query)| query).unwrap_or("");
    query
        .split('&')
        .filter_map(|pair| pair.split('=').next())
        .map(str::to_ascii_lowercase)
        .filter(|key| {
            !key.is_empty()
                && !matches!(
                    key.as_str(),
                    "cwd" | "dir" | "path" | "shell" | "profile" | "env" | "title" | "window"
                )
        })
        .collect()
}

// ------------------------------------------------------------ comillas ----

/// Cómo se citan los argumentos para la shell de la pestaña.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuoteStyle {
    Cmd,
    PowerShell,
    Posix,
}

impl QuoteStyle {
    pub fn for_kind(kind: ShellKind) -> QuoteStyle {
        match kind {
            ShellKind::Cmd => QuoteStyle::Cmd,
            ShellKind::Powershell => QuoteStyle::PowerShell,
            _ => QuoteStyle::Posix,
        }
    }

    pub fn quote(self, value: &str) -> String {
        match self {
            QuoteStyle::Cmd => {
                let plain = !value.is_empty()
                    && !value
                        .chars()
                        .any(|c| c.is_whitespace() || "\"&|<>^()%!,;=".contains(c));
                if plain {
                    value.to_string()
                } else {
                    // cmd no tiene escape para la comilla dentro de comillas:
                    // se dobla, como hacen los .bat.
                    format!("\"{}\"", value.replace('"', "\"\""))
                }
            }
            QuoteStyle::PowerShell => format!("'{}'", value.replace('\'', "''")),
            QuoteStyle::Posix => {
                let plain = !value.is_empty()
                    && value
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "-_./:=@%+,".contains(c));
                if plain {
                    value.to_string()
                } else {
                    format!("'{}'", value.replace('\'', r"'\''"))
                }
            }
        }
    }
}

/// Una orden ya partida, escrita para la shell de la pestaña.
pub fn command_line(style: QuoteStyle, argv: &[String]) -> String {
    let quoted: Vec<String> = argv.iter().map(|arg| style.quote(arg)).collect();
    match style {
        // `&` para que PowerShell ejecute también un programa entre comillas.
        QuoteStyle::PowerShell if !quoted.is_empty() => format!("& {}", quoted.join(" ")),
        _ => quoted.join(" "),
    }
}

/// Una plantilla de Ajustes con `{file}` (la ruta, ya citada). Sin
/// `{file}`, la ruta va al final.
pub fn fill_template(template: &str, file: &str, style: QuoteStyle) -> String {
    let quoted = style.quote(file);
    let template = template.trim();
    if template.contains("{file}") {
        template.replace("{file}", &quoted)
    } else {
        format!("{template} {quoted}")
    }
}

/// `scriptRunCommands`: una línea por extensión, `ext=plantilla`
/// (`mysh=mysh {file}`). Lo que no se entiende se ignora.
pub fn parse_run_overrides(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let (ext, template) = line.split_once('=')?;
            let ext = ext.trim().trim_start_matches('.').to_ascii_lowercase();
            let template = template.trim();
            (!ext.is_empty()
                && ext.len() <= 16
                && ext.chars().all(|c| c.is_ascii_alphanumeric())
                && !template.is_empty())
            .then(|| (ext, template.to_string()))
        })
        .collect()
}

/// La plantilla de `scriptRunCommands` para `file`, si la hay.
pub fn run_override_for(text: &str, file: &str) -> Option<String> {
    let ext = std::path::Path::new(file)
        .extension()?
        .to_string_lossy()
        .to_ascii_lowercase();
    parse_run_overrides(text)
        .into_iter()
        .find(|(candidate, _)| *candidate == ext)
        .map(|(_, template)| template)
}

// ------------------------------------------------------------ entornos ----

/// El entorno que pide `wanted`: un id exacto del selector o un alias
/// (`cmd`, `powershell`, `pwsh`, `bash`, `gitbash`, `wsl`, `wsl:<distro>`,
/// `python`, `claude`…). Solo los disponibles.
pub fn resolve_shell<'a>(wanted: &str, envs: &'a [Environment]) -> Option<&'a Environment> {
    let wanted = wanted.trim();
    let lower = wanted.to_ascii_lowercase();
    let available = || envs.iter().filter(|env| env.available);
    if let Some(found) = available().find(|env| env.id.eq_ignore_ascii_case(wanted)) {
        return Some(found);
    }
    match lower.as_str() {
        "powershell5" | "windowspowershell" | "ps" | "ps5" => {
            return available().find(|env| env.id == "powershell")
        }
        "powershell7" | "ps7" => return available().find(|env| env.id == "pwsh"),
        "powershell" => {
            return available()
                .find(|env| env.id == "powershell")
                .or_else(|| available().find(|env| env.id == "pwsh"))
        }
        "git-bash" | "gitbash" => return available().find(|env| env.id == "gitbash"),
        "bash" => {
            return available()
                .find(|env| env.id == "gitbash")
                .or_else(|| {
                    available().find(|env| {
                        env.kind == ShellKind::Bash && env.transport == Transport::Native
                    })
                })
                .or_else(|| available().find(|env| env.kind == ShellKind::Bash))
        }
        "wsl" => {
            return available()
                .find(|env| env.transport == Transport::Wsl && env.id.matches(':').count() == 1)
        }
        "nushell" => return available().find(|env| env.id == "nu"),
        _ => {}
    }
    for prefix in ["lang:", "ai:", "wsl:"] {
        let id = format!("{prefix}{lower}");
        if let Some(found) = available().find(|env| env.id.eq_ignore_ascii_case(&id)) {
            return Some(found);
        }
    }
    available().find(|env| env.label.eq_ignore_ascii_case(wanted))
}

/// El texto de `wterminal help`.
pub fn help_text() -> String {
    "WTerminal: contrato de línea de órdenes (versión 1)

  wterminal open [opciones] [-- <orden> [argumentos…]]
      --cwd <carpeta>          carpeta de la pestaña (si es un archivo, la suya)
      --shell <id> | --profile <id> | -p <id>
                               entorno: id del selector o alias (cmd, powershell,
                               pwsh, bash, gitbash, wsl, wsl:<distro>, python…)
      --command <línea>        orden que se escribe en la pestaña, a la vista
      --run <script> [--arg <a>…]  ejecuta el script con la regla de WTerminal
      --edit <archivo>         lo abre con el editor de Ajustes
      --title <texto>          nombre de la pestaña
      --admin                  administrador: siempre con el UAC de Windows
      --window auto|tab|new    auto = lo que diga Ajustes (de fábrica, tab)
      --no-focus               no traer la ventana al frente
      --json                   respuesta en JSON por la salida estándar
  wterminal run <script> [argumentos…]     «Ejecutar en WTerminal»
  wterminal edit <archivo>                 «Abrir con WTerminal»
  wterminal ping [--json]                  ¿hay un WTerminal escuchando?
  wterminal adopt --input <tubería> --output <tubería> [--signal <tubería>]
                  [--reference <tubería|handle:N>] [--client-pid N] [--title T]
                  [--start]                traspaso de una consola (handoff); con
                                           --start, los handle:N son de quien
                                           llama y, sin WTerminal abierta, abre
                                           una con la consola como única pestaña
  wterminal handoff-launch [--title T] [--cwd D] -- <programa> [args…]
                                           ejemplo del lado del sistema: crea una
                                           pseudoconsola y se la traspasa
  wterminal handoff-server                 el servidor COM del traspaso (lo
                                           arranca Windows, no a mano)
  wterminal integration status [--json]
  wterminal integration set <elemento> on|off
                                           elementos: menus, any-file, admin-menu, search,
                                           default-terminal, default-terminal-admin,
                                           assoc.<ext>.<run|open|default>,
                                           assoc-group.<grupo>.<run|open|default>
  wterminal integration ps-profile [--print]
  wterminal://open?cwd=…&shell=…&title=…   (una URL nunca ejecuta ni eleva)

Códigos de salida: 0 hecho, 1 fallo, 2 uso incorrecto, 3 no hay ningún
WTerminal escuchando, 4 UAC cancelado.
"
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    fn open(values: &[&str]) -> OpenRequest {
        match parse_cli(&strings(values)) {
            Some(Ok(Cli::Open { request, .. })) => request,
            other => panic!("{values:?} → {other:?}"),
        }
    }

    #[test]
    fn el_arranque_de_siempre_no_es_una_orden() {
        assert_eq!(parse_cli(&[]), None);
        assert_eq!(parse_cli(&strings(&["--wterminal-e2e-testing"])), None);
        assert_eq!(
            parse_cli(&strings(&[
                "--wterminal-log-file",
                "x.log",
                "--import-profile",
                "p"
            ])),
            None
        );
        assert_eq!(parse_cli(&strings(&["--elevated-relaunch"])), None);
    }

    #[test]
    fn open_lee_todas_las_opciones_en_las_dos_formas() {
        let request = open(&[
            "open",
            "--cwd",
            r"C:\Proyectos\x y",
            "--shell=pwsh",
            "-t",
            "Build",
            "--command",
            "npm run build",
            "--window",
            "new",
            "--no-focus",
        ]);
        assert_eq!(request.cwd.as_deref(), Some(r"C:\Proyectos\x y"));
        assert_eq!(request.shell.as_deref(), Some("pwsh"));
        assert_eq!(request.title.as_deref(), Some("Build"));
        assert_eq!(request.command.as_deref(), Some("npm run build"));
        assert_eq!(request.window, WindowTarget::New);
        assert!(!request.focus);
        assert!(!request.admin);
        assert_eq!(
            open(&["open", "--profile", "cmd"]).shell.as_deref(),
            Some("cmd")
        );
        assert_eq!(open(&["open", "-p", "wsl"]).shell.as_deref(), Some("wsl"));
        assert!(open(&["open", "--admin"]).admin);
        assert_eq!(open(&["open", "--tab"]).window, WindowTarget::Tab);
        assert_eq!(open(&["open"]), OpenRequest::default());
    }

    #[test]
    fn lo_que_va_tras_los_dos_guiones_es_la_orden_partida() {
        let request = open(&["open", "--shell", "cmd", "--", "git", "log", "--oneline"]);
        assert_eq!(request.argv, strings(&["git", "log", "--oneline"]));
        assert!(request.runs_something());
    }

    #[test]
    fn run_y_edit_toman_el_archivo_y_los_argumentos_del_script() {
        let request = open(&["run", "--admin", r"C:\s\deploy.ps1", "-Force", "--x"]);
        assert_eq!(request.run.as_deref(), Some(r"C:\s\deploy.ps1"));
        assert_eq!(request.args, strings(&["-Force", "--x"]));
        assert!(request.admin);
        let request = open(&["edit", r"C:\s\a.py"]);
        assert_eq!(request.edit.as_deref(), Some(r"C:\s\a.py"));
        assert!(!request.runs_something());
        assert!(matches!(parse_cli(&strings(&["run"])), Some(Err(_))));
        assert!(matches!(
            parse_cli(&strings(&["edit", "--json"])),
            Some(Err(_))
        ));
    }

    #[test]
    fn una_peticion_mal_formada_se_rechaza_con_su_motivo() {
        for bad in [
            &["open", "--command", "a", "--run", "b"][..],
            &["open", "--command", "a", "--", "b"],
            &["open", "--window", "lado"],
            &["open", "--cwd"],
            &["open", "--loquesea"],
            &["open", "--title", "a\u{7}b"],
            &["open", "--command", "   "],
            &["open", "--arg", "x"],
        ] {
            assert!(
                matches!(parse_cli(&strings(bad)), Some(Err(_))),
                "{bad:?} debía fallar"
            );
        }
        let mut request = OpenRequest {
            command: Some("uno\ndos".into()),
            ..OpenRequest::default()
        };
        assert!(request.validate().is_err(), "una orden de varias líneas no");
        request.command = Some("x".repeat(MAX_TEXT_CHARS + 1));
        assert!(request.validate().is_err());
    }

    #[test]
    fn open_path_de_los_menus_antiguos_sigue_valiendo() {
        let request = open(&["--open-path", r"C:\Users\ana\Desktop"]);
        assert_eq!(request.cwd.as_deref(), Some(r"C:\Users\ana\Desktop"));
        assert_eq!(request.window, WindowTarget::Auto);
        let request = open(&["--open-path", r"C:\x", "--elevated-relaunch"]);
        assert_eq!(request.cwd.as_deref(), Some(r"C:\x"));
    }

    #[cfg(windows)]
    #[test]
    fn la_raiz_de_un_disco_llega_entera() {
        // `"C:\"` llega como `C:"`.
        for args in [
            vec!["--open-path", r#"C:""#],
            vec!["open", "--cwd", r#"C:""#],
            vec!["open", "--admin", "--cwd", r#"C:""#],
            vec!["open", r#"--cwd=C:""#],
        ] {
            assert_eq!(open(&args).cwd.as_deref(), Some(r"C:\"), "{args:?}");
        }
        // Una carpeta de red con la barra al final también.
        assert_eq!(
            open(&["open", "--cwd", r#"\\nas\datos""#]).cwd.as_deref(),
            Some(r"\\nas\datos\")
        );
    }

    #[cfg(windows)]
    #[test]
    fn las_rutas_relativas_son_de_la_carpeta_desde_la_que_se_escriben() {
        let base = Path::new(r"C:\Proyectos\web");
        for (written, expected) in [
            (".", r"C:\Proyectos\web"),
            ("..", r"C:\Proyectos"),
            (r"..\..\..", r"C:\"),
            ("deploy.ps1", r"C:\Proyectos\web\deploy.ps1"),
            ("./src/a b.py", r"C:\Proyectos\web\src\a b.py"),
            (r"\otra", r"C:\otra"),
            (r"D:\x\.\y", r"D:\x\y"),
            (r"D:\", r"D:\"),
            (r"\\nas\datos\x", r"\\nas\datos\x"),
        ] {
            assert_eq!(absolute_path(base, written), expected, "{written}");
        }
        let mut request = OpenRequest {
            cwd: Some(".".into()),
            run: Some("a.py".into()),
            ..OpenRequest::default()
        };
        request.resolve_paths(base);
        assert_eq!(request.cwd.as_deref(), Some(r"C:\Proyectos\web"));
        assert_eq!(request.run.as_deref(), Some(r"C:\Proyectos\web\a.py"));
        assert_eq!(request.edit, None);
    }

    #[test]
    fn una_url_abre_pestanas_pero_nunca_ejecuta_ni_eleva() {
        let request = open(&[
            "wterminal://open?cwd=C%3A%5CUsers%5Cana%20b&shell=pwsh&title=Hola+mundo&command=del%20*&admin=1&run=x.bat",
        ]);
        assert_eq!(request.cwd.as_deref(), Some(r"C:\Users\ana b"));
        assert_eq!(request.shell.as_deref(), Some("pwsh"));
        assert_eq!(request.title.as_deref(), Some("Hola mundo"));
        assert_eq!(request.command, None);
        assert_eq!(request.run, None);
        assert!(!request.admin);
        assert_eq!(
            ignored_url_keys("wterminal://open?cwd=x&command=y&admin=1"),
            strings(&["command", "admin"])
        );
        assert_eq!(open(&["wterminal://"]), OpenRequest::default());
        assert_eq!(open(&["WTERMINAL:open"]), OpenRequest::default());
        assert!(matches!(
            parse_cli(&strings(&["wterminal://borrar?x=1"])),
            Some(Err(_))
        ));
    }

    #[test]
    fn la_peticion_vuelve_entera_por_la_linea_de_ordenes() {
        let request = OpenRequest {
            cwd: Some(r"C:\a b".into()),
            shell: Some("wsl:Ubuntu".into()),
            run: Some(r"C:\a b\x.sh".into()),
            args: strings(&["-v", "dos palabras"]),
            title: Some("T".into()),
            admin: true,
            window: WindowTarget::New,
            focus: false,
            ..OpenRequest::default()
        };
        let args = request.to_cli_args();
        assert_eq!(
            open(&args.iter().map(String::as_str).collect::<Vec<_>>()),
            request
        );
        let request = OpenRequest {
            argv: strings(&["git", "status"]),
            ..OpenRequest::default()
        };
        let args = request.to_cli_args();
        assert_eq!(
            open(&args.iter().map(String::as_str).collect::<Vec<_>>()),
            request
        );
    }

    #[test]
    fn las_lineas_json_de_la_tuberia_van_y_vuelven() {
        let request = ControlRequest::Open(OpenRequest {
            cwd: Some(r"C:\x".into()),
            command: Some("dir".into()),
            ..OpenRequest::default()
        });
        let line = request.to_json_line();
        assert!(
            line.ends_with('\n')
                && line.contains("\"v\":1")
                && line.contains("\"action\":\"open\"")
        );
        assert_eq!(ControlRequest::parse_json_line(&line), Ok(request));
        assert_eq!(
            ControlRequest::parse_json_line("{\"action\":\"ping\"}"),
            Ok(ControlRequest::Ping)
        );
        // Lo que no conoce se ignora; lo que falta toma su valor de fábrica.
        let parsed = ControlRequest::parse_json_line(
            "{\"v\":1,\"action\":\"open\",\"futuro\":true,\"cwd\":\"C:\\\\y\"}",
        )
        .unwrap();
        assert_eq!(
            parsed,
            ControlRequest::Open(OpenRequest {
                cwd: Some(r"C:\y".into()),
                ..OpenRequest::default()
            })
        );
        for bad in [
            "",
            "[]",
            "{\"action\":\"borrar\"}",
            "{\"v\":2,\"action\":\"ping\"}",
            "{\"action\":\"open\",\"command\":\"a\",\"run\":\"b\"}",
            "{\"action\":\"adopt\",\"input\":\"C:\\\\x\",\"output\":\"handle:1\"}",
        ] {
            assert!(ControlRequest::parse_json_line(bad).is_err(), "{bad}");
        }
        let adopt = ControlRequest::Adopt(AdoptRequest {
            input: r"\\.\pipe\a-in".into(),
            output: "handle:1234".into(),
            signal: Some(r"\\.\pipe\a-signal".into()),
            client_pid: Some(42),
            ..AdoptRequest::default()
        });
        assert_eq!(
            ControlRequest::parse_json_line(&adopt.to_json_line()),
            Ok(adopt)
        );
    }

    #[test]
    fn la_respuesta_lleva_el_codigo_de_salida_del_contrato() {
        let mut response = ControlResponse::success();
        response.tab_id = Some("tab-3".into());
        let parsed = ControlResponse::parse_json_line(&response.to_json_line()).unwrap();
        assert_eq!(parsed, response);
        assert_eq!(parsed.exit_code(), EXIT_OK);
        assert_eq!(
            ControlResponse::failure(codes::BAD_REQUEST, "x").exit_code(),
            EXIT_USAGE
        );
        assert_eq!(
            ControlResponse::failure(codes::NO_INSTANCE, "x").exit_code(),
            EXIT_NO_INSTANCE
        );
        assert_eq!(
            ControlResponse::failure(codes::CANCELLED, "x").exit_code(),
            EXIT_CANCELLED
        );
        assert_eq!(
            ControlResponse::failure(codes::FAILED, "x").exit_code(),
            EXIT_FAILED
        );
        assert_eq!(
            ControlResponse::failure(codes::DISABLED, "x").exit_code(),
            EXIT_FAILED
        );
    }

    #[test]
    fn los_extremos_del_traspaso_son_tuberias_o_handles() {
        assert_eq!(
            PipeEndpoint::parse(r"\\.\pipe\winslim-pty-1-in"),
            Ok(PipeEndpoint::Pipe(r"\\.\pipe\winslim-pty-1-in".into()))
        );
        assert_eq!(
            PipeEndpoint::parse("handle:844"),
            Ok(PipeEndpoint::Handle(844))
        );
        for bad in [
            r"C:\Windows\x",
            "handle:0",
            "handle:x",
            r"\\.\pipe\",
            "",
            r"\\otro\pipe\x",
        ] {
            assert!(PipeEndpoint::parse(bad).is_err(), "{bad}");
        }
        assert!(matches!(
            parse_cli(&strings(&["adopt", "--input", r"\\.\pipe\i", "--output", r"\\.\pipe\o", "--client-pid", "77"])),
            Some(Ok(Cli::Adopt { request, start: false, .. })) if request.client_pid == Some(77)
        ));
        // `--start`: abre la ventana con la consola si no hay WTerminal.
        assert!(matches!(
            parse_cli(&strings(&[
                "adopt",
                "--start",
                "--input",
                r"\\.\pipe\i",
                "--output",
                r"\\.\pipe\o"
            ])),
            Some(Ok(Cli::Adopt { start: true, .. }))
        ));
        assert!(matches!(
            parse_cli(&strings(&["adopt", "--input", r"\\.\pipe\i"])),
            Some(Err(_))
        ));
    }

    #[test]
    fn las_demas_ordenes_del_contrato() {
        assert_eq!(
            parse_cli(&strings(&["ping", "--json"])),
            Some(Ok(Cli::Ping { json: true }))
        );
        assert_eq!(parse_cli(&strings(&["help"])), Some(Ok(Cli::Help)));
        assert_eq!(
            parse_cli(&strings(&[
                "handoff-launch",
                "--title",
                "x",
                "--",
                "cmd",
                "/c",
                "echo",
                "hola"
            ])),
            Some(Ok(Cli::HandoffLaunch {
                command: strings(&["cmd", "/c", "echo", "hola"]),
                title: Some("x".into()),
                cwd: None,
                json: false,
            }))
        );
        assert!(matches!(
            parse_cli(&strings(&["handoff-launch"])),
            Some(Err(_))
        ));
        assert_eq!(
            parse_cli(&strings(&["integration"])),
            Some(Ok(Cli::Integration(IntegrationCli::Status { json: false })))
        );
        assert_eq!(
            parse_cli(&strings(&["integration", "set", "assoc.py.run", "off"])),
            Some(Ok(Cli::Integration(IntegrationCli::Set {
                item: "assoc.py.run".into(),
                enabled: false
            })))
        );
        assert_eq!(
            parse_cli(&strings(&["integration", "ps-profile", "--print"])),
            Some(Ok(Cli::Integration(IntegrationCli::PsProfile {
                print: true
            })))
        );
        assert!(matches!(
            parse_cli(&strings(&["integration", "set", "x", "quizá"])),
            Some(Err(_))
        ));
        assert!(help_text().contains("wterminal open") && help_text().contains("--admin"));
    }

    #[test]
    fn la_ventana_auto_sigue_a_ajustes() {
        assert_eq!(WindowTarget::Auto.resolve("tab"), WindowTarget::Tab);
        assert_eq!(WindowTarget::Auto.resolve("window"), WindowTarget::New);
        assert_eq!(WindowTarget::New.resolve("tab"), WindowTarget::New);
        assert_eq!(WindowTarget::Tab.resolve("window"), WindowTarget::Tab);
    }

    #[test]
    fn cada_shell_recibe_la_orden_citada_a_su_manera() {
        let argv = strings(&["C:\\Program Files\\x.exe", "it's", "a&b"]);
        assert_eq!(
            command_line(QuoteStyle::Cmd, &argv),
            "\"C:\\Program Files\\x.exe\" it's \"a&b\""
        );
        assert_eq!(
            command_line(QuoteStyle::PowerShell, &argv),
            "& 'C:\\Program Files\\x.exe' 'it''s' 'a&b'"
        );
        assert_eq!(
            command_line(QuoteStyle::Posix, &argv),
            "'C:\\Program Files\\x.exe' 'it'\\''s' 'a&b'"
        );
        assert_eq!(
            command_line(QuoteStyle::Posix, &strings(&["ls", "-la"])),
            "ls -la"
        );
        assert_eq!(QuoteStyle::for_kind(ShellKind::Cmd), QuoteStyle::Cmd);
        assert_eq!(
            QuoteStyle::for_kind(ShellKind::Powershell),
            QuoteStyle::PowerShell
        );
        assert_eq!(QuoteStyle::for_kind(ShellKind::Bash), QuoteStyle::Posix);
        assert_eq!(QuoteStyle::Cmd.quote("say \"hi\""), "\"say \"\"hi\"\"\"");
    }

    #[test]
    fn las_plantillas_de_ajustes_ponen_la_ruta_citada() {
        assert_eq!(
            fill_template("nvim {file}", r"C:\a b\x.py", QuoteStyle::PowerShell),
            r"nvim 'C:\a b\x.py'"
        );
        assert_eq!(
            fill_template("edit", r"C:\x.py", QuoteStyle::Cmd),
            r"edit C:\x.py"
        );
        let overrides = "mysh=mysh {file}\n# comentario\n.PY = uv run {file}\nmal\n=x\nä=1\n";
        assert_eq!(
            parse_run_overrides(overrides),
            vec![
                ("mysh".to_string(), "mysh {file}".to_string()),
                ("py".to_string(), "uv run {file}".to_string()),
            ]
        );
        assert_eq!(
            run_override_for(overrides, r"C:\s\algo.MYSH").as_deref(),
            Some("mysh {file}")
        );
        assert_eq!(run_override_for(overrides, r"C:\s\algo.bat"), None);
        assert_eq!(
            run_override_for("sql=psql -f {file}", r"C:\s\consulta.SQL").as_deref(),
            Some("psql -f {file}")
        );
        assert_eq!(run_override_for(overrides, r"C:\s\sin-extension"), None);
    }

    fn env(id: &str, kind: ShellKind, transport: Transport, label: &str) -> Environment {
        Environment {
            id: id.into(),
            label: label.into(),
            kind,
            transport,
            ..Environment::default()
        }
    }

    #[test]
    fn los_alias_de_entorno_llevan_al_del_selector() {
        let mut envs = vec![
            env(
                "cmd",
                ShellKind::Cmd,
                Transport::Native,
                "Símbolo del sistema",
            ),
            env(
                "powershell",
                ShellKind::Powershell,
                Transport::Native,
                "Windows PowerShell",
            ),
            env(
                "pwsh",
                ShellKind::Powershell,
                Transport::Native,
                "PowerShell 7",
            ),
            env("gitbash", ShellKind::Bash, Transport::Msys, "Git Bash"),
            env("wsl:Ubuntu", ShellKind::Bash, Transport::Wsl, "WSL: Ubuntu"),
            env(
                "wsl:Ubuntu:fish",
                ShellKind::Fish,
                Transport::Wsl,
                "WSL: Ubuntu · fish",
            ),
            env("lang:python", ShellKind::Repl, Transport::Native, "Python"),
            env(
                "ai:claude",
                ShellKind::Repl,
                Transport::Native,
                "Claude Code",
            ),
        ];
        let id = |wanted: &str| resolve_shell(wanted, &envs).map(|env| env.id.clone());
        assert_eq!(id("cmd").as_deref(), Some("cmd"));
        assert_eq!(id("PWSH").as_deref(), Some("pwsh"));
        assert_eq!(id("powershell").as_deref(), Some("powershell"));
        assert_eq!(id("ps7").as_deref(), Some("pwsh"));
        assert_eq!(id("bash").as_deref(), Some("gitbash"));
        assert_eq!(id("wsl").as_deref(), Some("wsl:Ubuntu"));
        assert_eq!(id("ubuntu").as_deref(), Some("wsl:Ubuntu"));
        assert_eq!(id("wsl:Ubuntu:fish").as_deref(), Some("wsl:Ubuntu:fish"));
        assert_eq!(id("python").as_deref(), Some("lang:python"));
        assert_eq!(id("claude").as_deref(), Some("ai:claude"));
        assert_eq!(id("git bash").as_deref(), Some("gitbash"));
        assert_eq!(id("zsh"), None);
        // Uno no disponible no se elige.
        envs[0].available = false;
        assert_eq!(resolve_shell("cmd", &envs).map(|env| env.id.as_str()), None);
    }
}
