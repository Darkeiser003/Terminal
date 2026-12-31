//! Ejecutar procesos auxiliares sin que asomen ventanas de consola.
//!
//! En la versión Electron esto era `execFileSync(..., { windowsHide: true })`.
//! En Windows, `std::process::Command` abre una ventana de consola para cada
//! proceso hijo si el padre es una app GUI, así que todas las llamadas pasan
//! por aquí para aplicar `CREATE_NO_WINDOW`.

use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::Duration;

#[cfg(unix)]
use std::os::unix::process::CommandExt;

#[cfg(unix)]
use libc::{kill, setpgid, SIGKILL};

use crate::platform::traits::ProcessPlatform;

/// Resultado de una sonda de detección. `None` no basta para el panel: un
/// ejecutable ausente, un comando que devuelve error y un proceso que agota el
/// plazo no significan lo mismo para decidir si se ofrece «Instalar».
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeOutput {
    Success(String),
    Failed,
    NotFound,
    TimedOut,
}

const APPIMAGE_PRIVATE_ENV: &[&str] = &[
    "APPDIR",
    "APPIMAGE",
    "APPIMAGE_EXTRACT_AND_RUN",
    "ARGV0",
    "LD_AUDIT",
    "LD_LIBRARY_PATH",
    "LD_PRELOAD",
    // linuxdeploy's AppRun exports these for the application process itself.
    // If a host Python tool (notably xonsh) inherits them, it tries to load
    // the AppImage's private stdlib and fails before its prompt is created.
    "PYTHONHOME",
    "PYTHONPATH",
];

fn running_from_appimage() -> bool {
    std::env::var_os("APPIMAGE").is_some()
        || std::env::var_os("APPDIR").is_some()
        || std::env::var("APPIMAGE_EXTRACT_AND_RUN").as_deref() == Ok("1")
        || std::env::var("LD_LIBRARY_PATH")
            .ok()
            .is_some_and(|value| contains_appimage_runtime_path(&value))
        || std::env::var("PYTHONHOME")
            .ok()
            .is_some_and(|value| contains_appimage_runtime_path(&value))
}

fn contains_appimage_runtime_path(value: &str) -> bool {
    value.contains("/.mount_") || value.contains("/appimage_extracted_")
}

/// AppImage's extract-and-run wrapper does not reliably export APPDIR. Its
/// PythonHOME still points to `<extraction>/usr`, which lets us identify the
/// private executable directories to remove from children as well.
fn appimage_directory() -> Option<std::ffi::OsString> {
    appimage_directory_from(std::env::var_os("APPDIR"), std::env::var_os("PYTHONHOME"))
}

fn appimage_directory_from(
    appdir: Option<std::ffi::OsString>,
    python_home: Option<std::ffi::OsString>,
) -> Option<std::ffi::OsString> {
    appdir.or_else(|| {
        let path = Path::new(python_home.as_deref()?);
        (path.file_name() == Some(std::ffi::OsStr::new("usr")))
            .then(|| path.parent().map(|parent| parent.as_os_str().to_owned()))
            .flatten()
    })
}

/// Entorno que pueden heredar comandos y shells. Un AppImage monta sus
/// bibliotecas, rutas de ejecutables y Python privados; heredarlos puede hacer
/// que herramientas del host carguen librerías incompatibles o que xonsh use
/// una biblioteca estándar que no existe dentro del AppDir.
/// Variables que la app añade a todo lo que lanza (terminales y sondas): hoy,
/// las rutas de las cachés centralizadas de `config::toolchain_store`. Las
/// calcula la capa de configuración al arrancar y al guardar Ajustes; aquí
/// solo se aplican, sin leer preferencias del disco en cada proceso.
static EXTRA_ENVIRONMENT: once_cell::sync::Lazy<parking_lot::RwLock<Vec<(String, String)>>> =
    once_cell::sync::Lazy::new(|| parking_lot::RwLock::new(Vec::new()));

pub fn set_extra_environment(variables: Vec<(String, String)>) {
    *EXTRA_ENVIRONMENT.write() = variables;
}

pub fn extra_environment() -> Vec<(String, String)> {
    EXTRA_ENVIRONMENT.read().clone()
}

/// Variables fijas de la app para todo lo que lanza, aparte de las de la
/// carpeta propia (que se reemplazan enteras al guardar Ajustes): por ahora,
/// los valores por defecto de las IA (`environments::ai_cli_defaults`).
static BASE_ENVIRONMENT: once_cell::sync::Lazy<parking_lot::RwLock<Vec<(String, String)>>> =
    once_cell::sync::Lazy::new(|| parking_lot::RwLock::new(Vec::new()));

pub fn set_base_environment(variables: Vec<(String, String)>) {
    *BASE_ENVIRONMENT.write() = variables;
}

/// Carpetas que van DELANTE del PATH en todo lo que lanza WTerminal: los
/// `bin` de las herramientas instaladas en la carpeta propia
/// (`config::toolchain_store`). No se escriben en el PATH del sistema.
static EXTRA_PATH: once_cell::sync::Lazy<parking_lot::RwLock<Vec<String>>> =
    once_cell::sync::Lazy::new(|| parking_lot::RwLock::new(Vec::new()));

pub fn set_extra_path(dirs: Vec<String>) {
    *EXTRA_PATH.write() = dirs;
}

pub fn extra_path() -> Vec<String> {
    EXTRA_PATH.read().clone()
}

/// Carpetas que van DETRÁS del PATH en todo lo que lanza WTerminal: las de
/// los programas que su instalador deja fuera del PATH (MariaDB, PostgreSQL,
/// R, QEMU…; `packages::program_paths`). Detrás para no tapar nunca lo que
/// ya encuentra el PATH. Tampoco se escriben en el PATH del sistema.
static EXTRA_PATH_TAIL: once_cell::sync::Lazy<parking_lot::RwLock<Vec<String>>> =
    once_cell::sync::Lazy::new(|| parking_lot::RwLock::new(Vec::new()));

pub fn set_extra_path_tail(dirs: Vec<String>) {
    *EXTRA_PATH_TAIL.write() = dirs;
}

pub fn extra_path_tail() -> Vec<String> {
    EXTRA_PATH_TAIL.read().clone()
}

/// `path` con las carpetas extra delante y las de los programas fuera del
/// PATH detrás, sin repetir las que ya estén.
pub fn path_with_extra(path: &str) -> String {
    surround_path(&EXTRA_PATH.read(), path, &EXTRA_PATH_TAIL.read())
}

fn surround_path(extra: &[String], path: &str, tail: &[String]) -> String {
    if extra.is_empty() && tail.is_empty() {
        return path.to_string();
    }
    let separator = if cfg!(windows) { ';' } else { ':' };
    let key = |entry: &str| {
        let trimmed = entry.trim_end_matches(['\\', '/']);
        if cfg!(windows) {
            trimmed.to_ascii_lowercase()
        } else {
            trimmed.to_string()
        }
    };
    let existing: Vec<&str> = path
        .split(separator)
        .filter(|entry| !entry.is_empty())
        .collect();
    let mut seen = std::collections::HashSet::new();
    let mut parts: Vec<&str> = Vec::new();
    for entry in extra
        .iter()
        .map(String::as_str)
        .chain(existing)
        .chain(tail.iter().map(String::as_str))
    {
        if seen.insert(key(entry)) {
            parts.push(entry);
        }
    }
    parts.join(&separator.to_string())
}

pub fn child_environment() -> Vec<(String, String)> {
    let mut environment = inherited_environment();
    for (key, value) in environment.iter_mut() {
        let is_path = if cfg!(windows) {
            key.eq_ignore_ascii_case("PATH")
        } else {
            key == "PATH"
        };
        if is_path {
            *value = path_with_extra(value);
        }
    }
    for (key, value) in extra_environment()
        .into_iter()
        .chain(BASE_ENVIRONMENT.read().clone())
    {
        // Nunca se pisa una variable que ya trae el entorno del usuario.
        let present = environment.iter().any(|(existing, _)| {
            if cfg!(windows) {
                existing.eq_ignore_ascii_case(&key)
            } else {
                *existing == key
            }
        });
        if !present {
            environment.push((key, value));
        }
    }
    environment
}

fn inherited_environment() -> Vec<(String, String)> {
    let isolate_appimage = running_from_appimage();
    let appdir = isolate_appimage.then(appimage_directory).flatten();
    std::env::vars()
        .filter(|(key, _)| !isolate_appimage || !APPIMAGE_PRIVATE_ENV.contains(&key.as_str()))
        .map(|(key, value)| {
            let value = if key == "PATH" {
                appdir
                    .as_deref()
                    .map(|appdir| strip_appdir_paths(&value, appdir))
                    .unwrap_or(value)
            } else {
                value
            };
            (key, value)
        })
        .collect()
}

/// Reduce a PATH to entries outside the AppDir. Kept separate from process
/// state so the relocation behavior can be tested without mutating global env.
fn strip_appdir_paths(value: &str, appdir: &std::ffi::OsStr) -> String {
    let appdir = Path::new(appdir);
    let host_paths = std::env::split_paths(value)
        .filter(|entry| !entry.starts_with(appdir))
        .collect::<Vec<_>>();
    std::env::join_paths(host_paths)
        .map(|joined| joined.to_string_lossy().into_owned())
        .unwrap_or_else(|_| value.to_owned())
}

/// Aplica el aislamiento al `Command` normal de Rust. Los procesos creados
/// desde una AppImage siguen viendo PATH, locale y preferencias del usuario,
/// pero nunca las bibliotecas del montaje efímero.
pub fn sanitize_child_environment(command: &mut Command) {
    if running_from_appimage() {
        for key in APPIMAGE_PRIVATE_ENV {
            command.env_remove(key);
        }
        if let (Some(appdir), Ok(path)) = (appimage_directory(), std::env::var("PATH")) {
            command.env("PATH", strip_appdir_paths(&path, &appdir));
        }
    }
}

/// El `CommandBuilder` de `portable-pty` precarga el entorno global. Añadirle
/// solo las variables saneadas no basta: las variables omitidas siguen dentro
/// de su mapa base. Hay que quitarlas explícitamente antes de arrancar shells.
pub fn sanitize_pty_child_environment(command: &mut portable_pty::CommandBuilder) {
    if !running_from_appimage() {
        return;
    }

    remove_appimage_private_environment_from_pty(command);
    if let (Some(appdir), Ok(path)) = (appimage_directory(), std::env::var("PATH")) {
        command.env("PATH", strip_appdir_paths(&path, &appdir));
    }
}

fn remove_appimage_private_environment_from_pty(command: &mut portable_pty::CommandBuilder) {
    for key in APPIMAGE_PRIVATE_ENV {
        command.env_remove(key);
    }
}

/// ¿Es `program` Windows PowerShell 5.1 (`powershell` o `powershell.exe`,
/// con o sin ruta)? PowerShell 7 es `pwsh` y no entra aquí.
pub fn is_windows_powershell(program: &str) -> bool {
    let name = Path::new(program)
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    name == "powershell" || name == "powershell.exe"
}

/// `PSModulePath` para un Windows PowerShell 5.1 lanzado desde WTerminal.
///
/// Si WTerminal se abrió desde PowerShell 7, hereda su `PSModulePath`, con
/// las carpetas de pwsh y sin la de usuario de 5.1: el PowerShell 5.1 hijo
/// no veía el PSReadLine instalado en `Documentos\WindowsPowerShell\Modules`
/// (la sonda lo daba por ausente y lo ofrecía otra vez) y sus pestañas
/// cargaban el 2.0 del sistema, sin sugerencias. Se quitan las carpetas de
/// PowerShell 7, se conservan las demás (también las personalizadas) y se
/// asegura que estén las tres de 5.1, con la de usuario delante.
pub fn windows_powershell_module_path(
    inherited: &str,
    documents: &Path,
    program_files: &Path,
    system_root: &Path,
) -> String {
    let defaults = [
        documents.join("WindowsPowerShell").join("Modules"),
        program_files.join("WindowsPowerShell").join("Modules"),
        system_root
            .join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("Modules"),
    ];
    let is_pwsh_dir = |entry: &str| {
        let lower = entry.replace('/', "\\").to_ascii_lowercase();
        lower.contains("\\powershell\\") && !lower.contains("\\windowspowershell\\")
    };
    let mut entries: Vec<String> = vec![defaults[0].to_string_lossy().into_owned()];
    entries.extend(
        inherited
            .split(';')
            .map(str::trim)
            .filter(|entry| !entry.is_empty() && !is_pwsh_dir(entry))
            .map(str::to_string),
    );
    entries.extend(
        defaults[1..]
            .iter()
            .map(|path| path.to_string_lossy().into_owned()),
    );
    let mut seen = std::collections::HashSet::new();
    entries
        .into_iter()
        .filter(|entry| seen.insert(entry.trim_end_matches('\\').to_ascii_lowercase()))
        .collect::<Vec<_>>()
        .join(";")
}

/// El `PSModulePath` de 5.1 para este equipo y este proceso.
pub fn current_windows_powershell_module_path() -> String {
    let program_files = std::env::var_os("ProgramFiles")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Program Files"));
    let system_root = std::env::var_os("SystemRoot")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"));
    windows_powershell_module_path(
        &std::env::var("PSModulePath").unwrap_or_default(),
        &crate::paths::documents_dir(),
        &program_files,
        &system_root,
    )
}

/// La ruta completa de un lanzador `.cmd`/`.bat` para un nombre suelto.
/// `Command::new("npm")` no encuentra `npm.cmd`: Rust solo prueba `.exe`, y
/// junto a `npm.cmd` Node deja un `npm` sin extensión (un script de bash) que
/// Windows no puede ejecutar. Los gestores que en Windows son `.cmd` o `.bat`
/// (npm, gem, composer…) salían «ausentes» en el inventario de ecosistemas y
/// nada suyo se veía instalado (28-11, VM nueva). Con la ruta completa, Rust
/// los lanza a través de cmd.exe.
fn batch_launcher(program: &str, found: Option<std::path::PathBuf>) -> Option<std::path::PathBuf> {
    if !cfg!(windows)
        || program.contains(['\\', '/'])
        || std::path::Path::new(program).extension().is_some()
    {
        return None;
    }
    let found = found?;
    let extension = found.extension()?.to_string_lossy().to_ascii_lowercase();
    matches!(extension.as_str(), "cmd" | "bat").then_some(found)
}

/// Un `Command` con la salida capturada, sin stdin y sin ventana.
pub fn hidden_command(program: &str) -> Command {
    let launcher = if cfg!(windows) {
        batch_launcher(program, crate::path_env::which(program))
    } else {
        None
    };
    let mut command = match launcher {
        Some(path) => Command::new(path),
        None => Command::new(program),
    };
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    crate::platform::host().configure_background_command(&mut command);
    sanitize_child_environment(&mut command);
    // Las sondas (por ejemplo `npm root -g` o `pip list`) deben ver las
    // mismas cachés que las terminales; las variables del usuario mandan.
    // También el entorno base: sin `GEMINI_CLI_SYSTEM_DEFAULTS_PATH`, Gemini
    // y Qwen preguntados desde el chat se autoactualizaban con `npm install
    // -g` en una consola aparte que abría Windows Terminal (13-11, Romen:
    // «error 0x800700e8 al iniciar … install -g @google/gemini-cli@0.68.0»).
    for (key, value) in extra_environment()
        .into_iter()
        .chain(BASE_ENVIRONMENT.read().clone())
    {
        if std::env::var_os(&key).is_none() {
            command.env(key, value);
        }
    }
    if !EXTRA_PATH.read().is_empty() || !EXTRA_PATH_TAIL.read().is_empty() {
        command.env(
            "PATH",
            path_with_extra(&std::env::var("PATH").unwrap_or_default()),
        );
    }
    if cfg!(windows) && is_windows_powershell(program) {
        command.env("PSModulePath", current_windows_powershell_module_path());
    }
    command
}

/// Ejecuta y espera, con un tope de tiempo. Un proceso que se cuelga (un
/// `wsl.exe` esperando a un servicio, un `docker` sin daemon) no debe dejar la
/// app bloqueada: pasado el plazo se mata y se devuelve `None`.
pub fn run_with_timeout(program: &str, args: &[&str], timeout: Duration) -> Option<Output> {
    run_with_timeout_env(program, args, timeout, &[])
}

/// Variante que aplica variables de entorno controladas antes de arrancar el
/// proceso. Se usa para obtener salida estable de herramientas del sistema
/// (por ejemplo, listados de paquetes en locale C) sin mutar el entorno global
/// de LTerminal ni cambiar el comportamiento de los demás procesos.
pub fn run_with_timeout_env(
    program: &str,
    args: &[&str],
    timeout: Duration,
    environment: &[(&str, &str)],
) -> Option<Output> {
    run_with_timeout_inner(program, args, timeout, environment, false, None)
}

/// Como `run_with_timeout_env`, pero también recoge la salida de errores:
/// para herramientas cuyo motivo de fallo hay que enseñar (por ejemplo `gh`).
pub fn run_with_timeout_capture(
    program: &str,
    args: &[&str],
    timeout: Duration,
    environment: &[(&str, &str)],
) -> Option<Output> {
    run_with_timeout_inner(program, args, timeout, environment, true, None)
}

/// Igual que [`run_with_timeout_capture`], escribiendo `input` en la entrada
/// estándar del proceso y cerrándola. Para lo que no debe ir nunca en los
/// argumentos (el valor de un secreto de GitHub, que se vería en la lista de
/// procesos y en el registro).
pub fn run_with_timeout_capture_stdin(
    program: &str,
    args: &[&str],
    timeout: Duration,
    environment: &[(&str, &str)],
    input: &[u8],
) -> Option<Output> {
    run_with_timeout_inner(program, args, timeout, environment, true, Some(input))
}

/// Cuántas sondas pueden correr a la vez (26-11, Romen: «de forma dinámica en
/// función de las capacidades, el modo bajo rendimiento…»). Un número en
/// Ajustes (`probeMaxParallel`) manda; con 0, automático: una sola con el modo
/// de bajo consumo y, si no, la mitad de los hilos de la CPU (como mínimo
/// una). Antes corrían todas a la vez y frenaban la salida de las pestañas.
pub fn probe_parallel_limit(configured: i64, low_power: bool, cpu_threads: usize) -> usize {
    if configured > 0 {
        return configured as usize;
    }
    if low_power {
        return 1;
    }
    (cpu_threads / 2).max(1)
}

fn current_probe_limit() -> usize {
    let preferences = crate::preferences::current();
    let threads = std::thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(1);
    probe_parallel_limit(
        preferences.probe_max_parallel,
        preferences.low_power_mode,
        threads,
    )
}

struct ProbeSlots {
    running: std::sync::Mutex<usize>,
    freed: std::sync::Condvar,
}

fn probe_slots() -> &'static ProbeSlots {
    static SLOTS: std::sync::OnceLock<ProbeSlots> = std::sync::OnceLock::new();
    SLOTS.get_or_init(|| ProbeSlots {
        running: std::sync::Mutex::new(0),
        freed: std::sync::Condvar::new(),
    })
}

/// El turno de una sonda: se suelta al terminar, aunque falle. Guarda de qué
/// contador es: la app usa el global y las pruebas uno propio (con el global,
/// las demás pruebas en paralelo cambiaban la cuenta y la del turno fallaba
/// a ratos).
struct ProbeSlot {
    /// `None`: una orden que pide el usuario, fuera de la cola (`interactive`).
    slots: Option<&'static ProbeSlots>,
}

thread_local! {
    static INTERACTIVE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Lo que el usuario está esperando en pantalla (Mi GitHub, la sugerencia de
/// importar al hacer `cd`, el Git de un proyecto) no se pone a la cola de las
/// sondas de fondo ni baja de prioridad. Con muchos programas instalados, el
/// inventario del arranque ocupaba los turnos unos 25 s en un equipo de 4
/// hilos: «Mi GitHub» se quedaba en «Consultando…» y el `git remote` de la
/// sugerencia agotaba sus 5 s sin llegar a correr (build 91, 30-11).
pub fn interactive<R>(run: impl FnOnce() -> R) -> R {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            INTERACTIVE.with(|flag| flag.set(self.0));
        }
    }
    let _restore = Restore(INTERACTIVE.with(|flag| flag.replace(true)));
    run()
}

fn is_interactive() -> bool {
    INTERACTIVE.with(std::cell::Cell::get)
}

impl ProbeSlot {
    /// Espera a que haya sitio. El límite se lee cada vez: cambiarlo en
    /// Ajustes vale para las sondas siguientes, sin reiniciar.
    fn acquire() -> Self {
        Self::acquire_in(probe_slots(), current_probe_limit)
    }

    fn acquire_in(slots: &'static ProbeSlots, limit: impl Fn() -> usize) -> Self {
        let mut running = slots
            .running
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while *running >= limit() {
            running = slots
                .freed
                .wait_timeout(running, Duration::from_millis(250))
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .0;
        }
        *running += 1;
        ProbeSlot { slots: Some(slots) }
    }
}

impl Drop for ProbeSlot {
    fn drop(&mut self) {
        let Some(slots) = self.slots else {
            return;
        };
        let mut running = slots
            .running
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *running = running.saturating_sub(1);
        slots.freed.notify_all();
    }
}

/// Una sonda: hueco entre las que corren a la vez y, si se pide, prioridad
/// baja. El plazo de la sonda cuenta desde que le toca, no desde la cola.
fn prepare_probe(command: &mut Command) -> ProbeSlot {
    if is_interactive() {
        return ProbeSlot { slots: None };
    }
    let slot = ProbeSlot::acquire();
    crate::platform::host()
        .configure_probe_priority(command, crate::preferences::current().probe_low_priority);
    slot
}

fn run_with_timeout_inner(
    program: &str,
    args: &[&str],
    timeout: Duration,
    environment: &[(&str, &str)],
    capture_stderr: bool,
    input: Option<&[u8]>,
) -> Option<Output> {
    let mut command = hidden_command(program);
    configure_process_tree(&mut command);
    let _slot = prepare_probe(&mut command);
    command.envs(environment.iter().copied());
    if capture_stderr {
        command.stderr(Stdio::piped());
    }
    if input.is_some() {
        command.stdin(Stdio::piped());
    }
    let mut child = command.args(args).spawn().ok()?;
    if let Some(input) = input {
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write as _;
            let _ = stdin.write_all(input);
            // Al soltarla se cierra: el proceso ve el fin de la entrada.
        }
    }
    // La salida se lee mientras el proceso corre: si solo se leyera al
    // terminar, un hijo que escribe más de lo que cabe en la tubería (el
    // catálogo de WTools, un `winget list` largo) se quedaría bloqueado
    // escribiendo y la espera acabaría en timeout.
    let stdout = child.stdout.take().map(drain_in_background);
    let stderr = child.stderr.take().map(drain_in_background);

    // `Child` no ofrece espera con plazo en la biblioteca estándar. Un sondeo
    // corto es suficiente: estas llamadas o responden en milisegundos o no
    // responden nunca.
    let deadline = std::time::Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    terminate_process_tree(&mut child);
                    return None;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(_) => {
                terminate_process_tree(&mut child);
                return None;
            }
        }
    };
    // Un nieto que siga vivo con la tubería heredada no deja llegar el fin de
    // archivo: se espera como mucho lo que quede del plazo (y un margen
    // mínimo para vaciar lo ya escrito), nunca indefinidamente.
    let grace = deadline
        .saturating_duration_since(std::time::Instant::now())
        .max(Duration::from_millis(500));
    let collect = |reader: Option<std::sync::mpsc::Receiver<Vec<u8>>>| match reader {
        Some(reader) => reader.recv_timeout(grace).ok(),
        None => Some(Vec::new()),
    };
    Some(Output {
        status,
        stdout: collect(stdout)?,
        stderr: collect(stderr)?,
    })
}

/// Lee una tubería hasta el final en un hilo aparte y entrega el contenido.
fn drain_in_background(
    mut pipe: impl std::io::Read + Send + 'static,
) -> std::sync::mpsc::Receiver<Vec<u8>> {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut buffer = Vec::new();
        let _ = pipe.read_to_end(&mut buffer);
        let _ = sender.send(buffer);
    });
    receiver
}

/// Hace que el proceso y sus descendientes compartan una unidad de apagado.
/// En Unix es un grupo de procesos; en Windows `taskkill /T` recorre el árbol
/// del PID aunque el hijo haya creado PowerShell, WSL o herramientas auxiliares.
fn configure_process_tree(command: &mut Command) {
    #[cfg(unix)]
    unsafe {
        command.pre_exec(|| {
            if setpgid(0, 0) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }

    #[cfg(not(unix))]
    let _ = command;
}

fn terminate_process_tree(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        // El PID es también el ID del grupo creado en `configure_process_tree`.
        // El signo negativo de kill() apunta al grupo completo, no solo al
        // proceso que heredó el timeout.
        let pid = child.id() as libc::pid_t;
        unsafe {
            let _ = kill(-pid, SIGKILL);
        }
    }

    #[cfg(windows)]
    {
        let pid = child.id().to_string();
        let mut killer = hidden_command("taskkill");
        let _ = killer.args(["/PID", &pid, "/T", "/F"]).status();
    }

    // Fallback para permisos, procesos que terminaron durante la carrera o
    // plataformas donde no se pudo crear el grupo.
    let _ = child.kill();
    let _ = child.wait();
}

/// Termina todo lo que ha lanzado `parent`, sin tocarlo a él. Lo que corre como
/// administrador no se deja y sigue.
pub fn kill_descendants(parent: u32) {
    let mut system = sysinfo::System::new();
    system.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::All,
        true,
        sysinfo::ProcessRefreshKind::nothing(),
    );
    let mut pending = vec![sysinfo::Pid::from_u32(parent)];
    let mut seen = std::collections::HashSet::new();
    while let Some(id) = pending.pop() {
        let Some(owner) = system.process(id).filter(|_| seen.insert(id)) else {
            continue;
        };
        for (child, process) in system.processes() {
            // Windows reutiliza los números: un hijo no es anterior a su padre.
            if process.parent() == Some(id) && process.start_time() >= owner.start_time() {
                process.kill();
                pending.push(*child);
            }
        }
    }
}

/// La salida estándar como texto, o `None` si el proceso falló, no existe o
/// agotó el plazo.
pub fn output_text(program: &str, args: &[&str], timeout: Duration) -> Option<String> {
    match output_text_probe(program, args, timeout) {
        ProbeOutput::Success(output) => Some(output),
        ProbeOutput::Failed | ProbeOutput::NotFound | ProbeOutput::TimedOut => None,
    }
}

/// Igual que `output_text`, pero conserva la causa de un resultado no válido
/// para que la detección no confunda un timeout con una herramienta ausente.
pub fn output_text_probe(program: &str, args: &[&str], timeout: Duration) -> ProbeOutput {
    let mut command = hidden_command(program);
    configure_process_tree(&mut command);
    let _slot = prepare_probe(&mut command);
    let Ok(mut child) = command.args(args).spawn() else {
        return ProbeOutput::NotFound;
    };
    // Como en `run_with_timeout_inner`: la salida se lee mientras corre. Si
    // solo se leyera al terminar, una sonda que escribe más de lo que cabe en
    // la tubería (el lote de sondas `powershell:` con muchas marcas) se
    // quedaba bloqueada escribiendo y acababa en TimedOut.
    let stdout = child.stdout.take().map(drain_in_background);

    let deadline = std::time::Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    terminate_process_tree(&mut child);
                    return ProbeOutput::TimedOut;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(_) => {
                terminate_process_tree(&mut child);
                return ProbeOutput::Failed;
            }
        }
    };
    // Un nieto que conserve la tubería no deja llegar el fin de archivo:
    // antes `wait_with_output` esperaba sin límite; ahora, lo que quede del
    // plazo (con un margen mínimo para vaciar lo ya escrito).
    let grace = deadline
        .saturating_duration_since(std::time::Instant::now())
        .max(Duration::from_millis(500));
    let output = match stdout {
        Some(reader) => match reader.recv_timeout(grace) {
            Ok(output) => output,
            Err(_) => return ProbeOutput::TimedOut,
        },
        None => Vec::new(),
    };
    if status.success() {
        ProbeOutput::Success(decode_console_output(&output))
    } else {
        ProbeOutput::Failed
    }
}

/// WinGet no admite bien consultas simultáneas: con cuatro `winget list` a la
/// vez, una de ellas termina al instante con error y sin salida aunque las
/// demás respondan. Al arrancar coincidían el aviso de actualizaciones y las
/// listas de la precarga de Dependencias; la que perdía dejaba decenas de
/// familias sin confirmar. Todas las consultas de la app pasan por aquí.
static WINGET_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
/// Un fallo de contención llega antes de que WinGet imprima nada.
const WINGET_FAST_FAILURE: Duration = Duration::from_millis(1500);
const WINGET_RETRY_DELAY: Duration = Duration::from_millis(400);

/// Fallo inmediato y sin salida: el patrón de otra instancia de WinGet
/// ocupando su estado. Un «no encontrado» real sí escribe un mensaje.
fn winget_contention_failure(output: &Output, elapsed: Duration) -> bool {
    !output.status.success()
        && elapsed < WINGET_FAST_FAILURE
        && output.stdout.iter().all(u8::is_ascii_whitespace)
}

/// Ejecuta WinGet con el cerrojo tomado. Si falla por contención (otra
/// instancia ajena a la app, como una terminal del usuario o la Store), se
/// reintenta una vez tras una pausa breve.
pub fn winget_run_env(
    args: &[&str],
    timeout: Duration,
    environment: &[(&str, &str)],
) -> Option<Output> {
    let _guard = WINGET_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let started = std::time::Instant::now();
    let first = run_with_timeout_env("winget", args, timeout, environment)?;
    if !winget_contention_failure(&first, started.elapsed()) {
        return Some(first);
    }
    std::thread::sleep(WINGET_RETRY_DELAY);
    run_with_timeout_env("winget", args, timeout, environment)
}

/// `APPINSTALLER_CLI_ERROR_NO_APPLICATIONS_FOUND` (0x8A150014): `winget list`
/// funcionó pero no hay ningún paquete instalado que coincida. Es una
/// respuesta, no un fallo: leído como fallo, una herramienta recién
/// desinstalada se quedaba en «Comprobar» en vez de ofrecer «Instalar» (07-12).
pub const WINGET_NO_PACKAGE_FOUND: i32 = 0x8A15_0014_u32 as i32;

fn winget_answered(status: &std::process::ExitStatus) -> bool {
    status.success() || status.code() == Some(WINGET_NO_PACKAGE_FOUND)
}

/// Consulta de solo lectura a WinGet, serializada, con la misma clasificación
/// que `output_text_probe`, salvo que «ningún paquete coincide» es una
/// respuesta válida (sin el paquete en la salida).
pub fn winget_probe(args: &[&str], timeout: Duration) -> ProbeOutput {
    let _guard = WINGET_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let attempt = || {
        let started = std::time::Instant::now();
        let output = run_with_timeout_env("winget", args, timeout, &[]);
        (output, started.elapsed())
    };
    let (mut output, mut elapsed) = attempt();
    if output
        .as_ref()
        .is_some_and(|output| winget_contention_failure(output, elapsed))
    {
        std::thread::sleep(WINGET_RETRY_DELAY);
        (output, elapsed) = attempt();
    }
    match output {
        Some(output) if winget_answered(&output.status) => {
            ProbeOutput::Success(decode_console_output(&output.stdout))
        }
        Some(_) => ProbeOutput::Failed,
        // `run_with_timeout_env` devuelve `None` tanto si no pudo arrancar
        // como si agotó el plazo; el tiempo transcurrido los distingue.
        None if elapsed >= timeout => ProbeOutput::TimedOut,
        None => ProbeOutput::NotFound,
    }
}

/// La salida de las utilidades de consola de Windows no siempre es UTF-8 (`reg`
/// y `where` usan la página de códigos OEM). Se decoda de forma tolerante: lo
/// que interesa de estas salidas son rutas y palabras clave ASCII.
fn decode_console_output(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// «Saltar este» de la cola: se corta el programa y su shell sigue con lo
    /// que venía después.
    #[cfg(windows)]
    #[test]
    fn cortar_lo_que_corre_deja_viva_su_shell() {
        let mut shell = hidden_command("cmd");
        // Dos por debajo: el `.cmd` y lo que lanza él.
        shell.args(["/d", "/c", "cmd /d /c ping -n 60 127.0.0.1 >nul & exit 7"]);
        let mut shell = shell.spawn().unwrap();
        std::thread::sleep(Duration::from_millis(700));
        assert!(shell.try_wait().unwrap().is_none());
        kill_descendants(shell.id());
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let status = loop {
            if let Some(status) = shell.try_wait().unwrap() {
                break status;
            }
            assert!(std::time::Instant::now() < deadline, "sigue corriendo");
            std::thread::sleep(Duration::from_millis(50));
        };
        assert_eq!(status.code(), Some(7), "la shell no llegó a seguir");
    }

    #[test]
    fn un_gestor_que_es_un_cmd_se_lanza_con_su_ruta_completa() {
        // 28-11: `npm root -g`, `gem list`… salían «ausentes» en Windows.
        let npm = std::path::PathBuf::from(r"C:\Program Files\nodejs\npm.cmd");
        let expected = cfg!(windows).then(|| npm.clone());
        assert_eq!(batch_launcher("npm", Some(npm.clone())), expected);
        let gem = std::path::PathBuf::from(r"D:\Ruby33\bin\gem.BAT");
        assert_eq!(
            batch_launcher("gem", Some(gem.clone())),
            cfg!(windows).then_some(gem)
        );
        // Un .exe, un nombre con extensión o una ruta se lanzan como siempre.
        assert_eq!(
            batch_launcher("python", Some(r"C:\Python312\python.exe".into())),
            None
        );
        assert_eq!(batch_launcher("npm.cmd", Some(npm.clone())), None);
        assert_eq!(batch_launcher(r"C:\x\npm", Some(npm)), None);
        assert_eq!(batch_launcher("npm", None), None);
    }

    #[cfg(windows)]
    #[test]
    fn una_sonda_lanza_un_cmd_por_su_nombre() {
        let dir = std::env::temp_dir().join(format!("wterminal-cmd-probe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let launcher = dir.join("wterminal-cmd-probe.cmd");
        std::fs::write(&launcher, "@echo LTERMINAL_CMD_PROBE_OK %1\r\n").unwrap();
        // Con la ruta completa, como hace `hidden_command` tras resolverla.
        let output = Command::new(&launcher).arg("root").output().unwrap();
        assert!(String::from_utf8_lossy(&output.stdout).contains("LTERMINAL_CMD_PROBE_OK root"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn las_sondas_a_la_vez_dependen_del_equipo_salvo_que_se_fijen() {
        // Automático: la mitad de los hilos, una en bajo consumo, nunca cero.
        assert_eq!(probe_parallel_limit(0, false, 8), 4);
        assert_eq!(probe_parallel_limit(0, false, 1), 1);
        assert_eq!(probe_parallel_limit(0, true, 16), 1);
        // Un número en Ajustes manda, también en bajo consumo.
        assert_eq!(probe_parallel_limit(6, true, 2), 6);
    }

    /// 29-11: `output_text_probe` solo leía la salida al terminar y una sonda
    /// que escribía más de lo que cabe en la tubería se quedaba bloqueada.
    #[test]
    fn una_sonda_con_mucha_salida_no_se_queda_bloqueada() {
        let size = 300_000;
        #[cfg(windows)]
        let output = output_text_probe(
            "powershell",
            &[
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &format!("[Console]::Out.Write('x' * {size})"),
            ],
            Duration::from_secs(120),
        );
        #[cfg(unix)]
        let output = output_text_probe(
            "sh",
            &["-c", &format!("head -c {size} /dev/zero | tr '\\0' x")],
            Duration::from_secs(120),
        );
        let ProbeOutput::Success(text) = output else {
            panic!("la sonda no terminó: {output:?}");
        };
        assert_eq!(text.trim_end().len(), size);
    }

    #[test]
    fn el_turno_de_una_sonda_se_devuelve_al_terminar() {
        // Un contador propio: el global lo mueven a la vez las demás pruebas
        // que lanzan sondas, y la cuenta fallaba a ratos.
        let slots: &'static ProbeSlots = Box::leak(Box::new(ProbeSlots {
            running: std::sync::Mutex::new(0),
            freed: std::sync::Condvar::new(),
        }));
        {
            let _first = ProbeSlot::acquire_in(slots, || 2);
            let _second = ProbeSlot::acquire_in(slots, || 2);
            assert_eq!(*slots.running.lock().unwrap(), 2);
        }
        assert_eq!(*slots.running.lock().unwrap(), 0);
        // Con el límite lleno, el siguiente espera a que se suelte uno.
        let held = ProbeSlot::acquire_in(slots, || 1);
        let waiter = std::thread::spawn(move || {
            let _slot = ProbeSlot::acquire_in(slots, || 1);
        });
        std::thread::sleep(Duration::from_millis(100));
        assert!(!waiter.is_finished());
        drop(held);
        waiter.join().unwrap();
        assert_eq!(*slots.running.lock().unwrap(), 0);
    }

    #[test]
    fn lo_que_pide_el_usuario_no_espera_turno_detras_de_las_sondas() {
        // Build 91 (30-11): «Mi GitHub» y la sugerencia de importar esperaban
        // detrás del inventario del arranque.
        assert!(!is_interactive());
        let slot = interactive(|| {
            assert!(is_interactive());
            // Anidado: al salir del de dentro sigue siendo interactivo.
            interactive(|| ());
            assert!(is_interactive());
            prepare_probe(&mut Command::new("git"))
        });
        assert!(slot.slots.is_none());
        drop(slot);
        assert!(!is_interactive());
        // Fuera, una sonda normal sí toma turno del contador global.
        let normal = prepare_probe(&mut Command::new("git"));
        assert!(normal.slots.is_some());
    }

    /// Lo que lanza el chat (`hidden_command`) recibe el entorno base, como
    /// las pestañas: ahí van los ajustes que apagan la autoactualización de
    /// Gemini y Qwen. Una variable propia del usuario manda.
    #[test]
    fn los_procesos_ocultos_reciben_el_entorno_base() {
        let key = "WTERMINAL_PRUEBA_ENTORNO_BASE_1311";
        BASE_ENVIRONMENT
            .write()
            .push((key.to_string(), "base".to_string()));
        let command = hidden_command("cmd");
        let found = command
            .get_envs()
            .find(|(name, _)| *name == std::ffi::OsStr::new(key))
            .and_then(|(_, value)| value.map(|value| value.to_string_lossy().to_string()));
        BASE_ENVIRONMENT.write().retain(|(name, _)| name != key);
        assert_eq!(found.as_deref(), Some("base"));
    }

    #[test]
    fn las_carpetas_extra_van_delante_del_path_sin_repetirse() {
        let sep = if cfg!(windows) { ";" } else { ":" };
        let extra = vec!["/wt/npm".to_string(), "/wt/cargo/bin".to_string()];
        let path = ["/usr/bin", "/wt/cargo/bin/", "/bin"].join(sep);
        assert_eq!(
            surround_path(&extra, &path, &[]),
            ["/wt/npm", "/wt/cargo/bin", "/usr/bin", "/bin"].join(sep)
        );
        // Sin carpetas extra el PATH no cambia.
        assert_eq!(surround_path(&[], &path, &[]), path);
    }

    /// 06-12: las carpetas de los programas que su instalador deja fuera del
    /// PATH van detrás, para no tapar nunca lo que el PATH ya encuentra.
    #[test]
    fn las_carpetas_de_programas_fuera_del_path_van_detras_sin_repetirse() {
        let sep = if cfg!(windows) { ";" } else { ":" };
        let extra = vec!["/wt/npm".to_string()];
        let tail = vec!["/opt/mariadb/bin".to_string(), "/usr/bin/".to_string()];
        let path = ["/usr/bin", "/bin"].join(sep);
        assert_eq!(
            surround_path(&extra, &path, &tail),
            ["/wt/npm", "/usr/bin", "/bin", "/opt/mariadb/bin"].join(sep)
        );
        assert_eq!(
            surround_path(&[], &path, &tail),
            ["/usr/bin", "/bin", "/opt/mariadb/bin"].join(sep)
        );
    }

    #[test]
    fn un_programa_inexistente_no_entra_en_panico() {
        let result = output_text(
            "programa-que-no-existe-en-ningun-sistema",
            &[],
            Duration::from_millis(500),
        );
        assert!(result.is_none());
    }

    #[test]
    fn devuelve_la_salida_de_un_comando_que_si_existe() {
        // `cmd /c echo` en Windows, `echo` en el resto: los dos están siempre.
        // Plazo amplio: aquí se mira la salida, y con el equipo cargado abrir
        // cmd pasó de 5 s (26-12).
        let output = if cfg!(windows) {
            output_text("cmd", &["/c", "echo", "hola"], Duration::from_secs(30))
        } else {
            output_text("echo", &["hola"], Duration::from_secs(30))
        };
        assert_eq!(output.unwrap_or_default().trim(), "hola");
    }

    fn output_with(code: u32, stdout: &str) -> Output {
        #[cfg(windows)]
        let status = {
            use std::os::windows::process::ExitStatusExt;
            std::process::ExitStatus::from_raw(code)
        };
        #[cfg(unix)]
        let status = {
            use std::os::unix::process::ExitStatusExt;
            std::process::ExitStatus::from_raw((code as i32) << 8)
        };
        Output {
            status,
            stdout: stdout.as_bytes().to_vec(),
            stderr: Vec::new(),
        }
    }

    #[test]
    fn winget_solo_reintenta_el_fallo_inmediato_sin_salida() {
        let fast = Duration::from_millis(300);
        // Contención: error al instante y sin una sola línea.
        assert!(winget_contention_failure(&output_with(1, ""), fast));
        assert!(winget_contention_failure(&output_with(1, " \r\n"), fast));
        // Un «no hay paquete» real escribe su mensaje: no se repite.
        assert!(!winget_contention_failure(
            &output_with(1, "No se encontró ningún paquete instalado."),
            fast
        ));
        // Ni los éxitos ni los fallos lentos son contención.
        assert!(!winget_contention_failure(&output_with(0, ""), fast));
        assert!(!winget_contention_failure(
            &output_with(1, ""),
            Duration::from_secs(3)
        ));
    }

    #[cfg(windows)]
    #[test]
    fn la_lista_de_winget_sin_coincidencias_es_una_respuesta_y_no_un_fallo() {
        // `winget list --id RProject.R -e` sin R instalado sale con 0x8A150014.
        let none = output_with(0x8A15_0014, "No se encontró ningún paquete.");
        assert_eq!(none.status.code(), Some(-1_978_335_212));
        assert!(winget_answered(&none.status));
        assert!(winget_answered(&output_with(0, "").status));
        assert!(!winget_answered(&output_with(1, "").status));
        assert!(!winget_answered(&output_with(0x8A15_0010, "").status));
    }

    #[test]
    fn la_sonda_distingue_un_programa_ausente() {
        assert_eq!(
            output_text_probe(
                "programa-que-no-existe-en-ningun-sistema",
                &[],
                Duration::from_millis(250),
            ),
            ProbeOutput::NotFound
        );
    }

    #[cfg(windows)]
    #[test]
    fn la_sonda_distingue_un_timeout_de_un_comando_ausente() {
        assert_eq!(
            output_text_probe(
                "cmd",
                &["/c", "ping -n 8 127.0.0.1 >nul"],
                Duration::from_millis(50),
            ),
            ProbeOutput::TimedOut
        );
    }

    #[cfg(windows)]
    #[test]
    fn windows_powershell_51_no_hereda_las_carpetas_de_modulos_de_pwsh() {
        let documents = Path::new(r"C:\Users\Ana\Documents");
        let program_files = Path::new(r"C:\Program Files");
        let system_root = Path::new(r"C:\Windows");
        // Lo que hereda WTerminal si se abrió desde PowerShell 7.
        let from_pwsh = r"C:\Users\Ana\Documents\PowerShell\Modules;C:\Program Files\PowerShell\Modules;c:\program files\powershell\7\Modules;D:\MisModulos;C:\Program Files\WindowsPowerShell\Modules;C:\Windows\system32\WindowsPowerShell\v1.0\Modules";
        let fixed =
            windows_powershell_module_path(from_pwsh, documents, program_files, system_root);
        assert_eq!(
            fixed,
            r"C:\Users\Ana\Documents\WindowsPowerShell\Modules;D:\MisModulos;C:\Program Files\WindowsPowerShell\Modules;C:\Windows\system32\WindowsPowerShell\v1.0\Modules"
        );
        // Ya correcto: no cambia ni se duplica nada.
        assert_eq!(
            windows_powershell_module_path(&fixed, documents, program_files, system_root),
            fixed
        );
        // Vacío: las tres carpetas de 5.1, la de usuario delante.
        assert_eq!(
            windows_powershell_module_path("", documents, program_files, system_root),
            r"C:\Users\Ana\Documents\WindowsPowerShell\Modules;C:\Program Files\WindowsPowerShell\Modules;C:\Windows\System32\WindowsPowerShell\v1.0\Modules"
        );
        assert!(is_windows_powershell("powershell"));
        assert!(is_windows_powershell(
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"
        ));
        assert!(!is_windows_powershell("pwsh"));
        assert!(!is_windows_powershell(
            r"C:\Program Files\PowerShell\7\pwsh.exe"
        ));
    }

    /// Un catálogo grande (el de WTools ronda 75 KB) no cabe en la tubería: si
    /// solo se leyera al terminar, el hijo se bloquearía al escribir y la
    /// espera acabaría en timeout aunque el programa respondiera al instante.
    #[test]
    fn una_salida_mayor_que_la_tuberia_llega_entera_y_sin_timeout() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("grande.txt");
        let line = "0123456789abcdefghijklmnopqrstuvwxyz0123456789abcdefghijklmnopqrstuv\n";
        let content = line.repeat(300 * 1024 / line.len());
        std::fs::write(&file, &content).unwrap();
        let path = file.to_string_lossy().into_owned();
        let output = if cfg!(windows) {
            run_with_timeout("cmd", &["/d", "/c", "type", &path], Duration::from_secs(10))
        } else {
            run_with_timeout("cat", &[&path], Duration::from_secs(10))
        }
        .expect("el proceso responde aunque su salida no quepa en la tubería");
        assert!(output.status.success());
        assert_eq!(output.stdout.len(), content.len());
    }

    #[cfg(unix)]
    #[test]
    fn la_sonda_distingue_un_timeout_de_un_comando_ausente() {
        assert_eq!(
            output_text_probe("sh", &["-c", "sleep 5"], Duration::from_millis(50)),
            ProbeOutput::TimedOut
        );
    }

    #[cfg(unix)]
    #[test]
    fn el_timeout_termina_tambien_a_los_hijos_de_la_shell() {
        let dir = tempfile::tempdir().unwrap();
        let pid_file = dir.path().join("child.pid");
        let script = format!(
            "sleep 30 & child=$!; printf '%s' \"$child\" > '{}'; wait",
            pid_file.display()
        );
        assert!(run_with_timeout("sh", &["-c", &script], Duration::from_millis(250)).is_none());

        let child_pid = std::fs::read_to_string(&pid_file).unwrap();
        let mut sigue_vivo = false;
        for _ in 0..20 {
            sigue_vivo = Command::new("kill")
                .args(["-0", child_pid.trim()])
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success());
            if !sigue_vivo {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        if sigue_vivo {
            let _ = Command::new("kill")
                .args(["-KILL", child_pid.trim()])
                .stderr(Stdio::null())
                .status();
        }
        assert!(!sigue_vivo, "el hijo de la shell sobrevivió al timeout");
    }

    #[test]
    fn las_variables_privadas_del_appimage_son_conocidas_y_acotadas() {
        assert!(APPIMAGE_PRIVATE_ENV.contains(&"LD_LIBRARY_PATH"));
        assert!(APPIMAGE_PRIVATE_ENV.contains(&"APPIMAGE"));
        assert!(APPIMAGE_PRIVATE_ENV.contains(&"APPIMAGE_EXTRACT_AND_RUN"));
        assert!(APPIMAGE_PRIVATE_ENV.contains(&"PYTHONHOME"));
        assert!(APPIMAGE_PRIVATE_ENV.contains(&"PYTHONPATH"));
        assert!(!APPIMAGE_PRIVATE_ENV.contains(&"PATH"));
    }

    #[test]
    fn el_pty_quita_del_entorno_base_las_variables_privadas_del_appimage() {
        let mut command = portable_pty::CommandBuilder::new("xonsh");
        for key in APPIMAGE_PRIVATE_ENV {
            command.env(key, "valor-privado-de-prueba");
        }

        remove_appimage_private_environment_from_pty(&mut command);

        for key in APPIMAGE_PRIVATE_ENV {
            assert!(command.get_env(key).is_none(), "{key} sigue en el PTY");
        }
    }

    #[test]
    fn una_shell_del_appimage_conserva_path_del_host_y_no_hereda_el_appdir() {
        let appdir = std::env::temp_dir().join("LTerminal.AppDir");
        let private_bin = appdir.join("usr").join("bin");
        let host_bins = [
            std::env::temp_dir().join("host-tools"),
            std::env::temp_dir().join("system-bin"),
        ];
        let original =
            std::env::join_paths([private_bin, host_bins[0].clone(), host_bins[1].clone()])
                .unwrap()
                .to_string_lossy()
                .into_owned();

        let sanitized = strip_appdir_paths(&original, appdir.as_os_str());
        let entries = std::env::split_paths(std::ffi::OsStr::new(&sanitized)).collect::<Vec<_>>();

        assert_eq!(entries, host_bins);
    }

    #[test]
    fn appimage_extract_and_run_se_puede_identificar_desde_pythonhome() {
        let appdir = std::env::temp_dir().join("appimage_extracted_regression");
        let python_home = appdir.join("usr");
        let identified = appimage_directory_from(None, Some(python_home.into_os_string()));
        assert_eq!(identified.as_deref(), Some(appdir.as_os_str()));
    }

    #[test]
    fn detecta_las_rutas_temporales_de_appimage_montado_y_extraido() {
        assert!(contains_appimage_runtime_path(
            "/tmp/.mount_LTerminal/usr/lib"
        ));
        assert!(contains_appimage_runtime_path(
            "/tmp/appimage_extracted_1234/usr"
        ));
        assert!(!contains_appimage_runtime_path("/opt/python/usr"));
    }
}
