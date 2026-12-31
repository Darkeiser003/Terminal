//! Las pestañas de la ventana y su pty.
//!
//! Port de la gestión de pestañas de `electron/main.js`. Cada pestaña tiene su
//! propio pty; el frontend las distingue por `tabId`, que viaja en todos los
//! eventos y en todos los comandos.

use std::collections::VecDeque;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::environments::Environment;
use crate::platform::traits::HostPlatform;
use crate::pty::{self, PtySession, SpawnConfig, Viewport};
use crate::semantic_zones::SemanticZoneSplitter;
use crate::stream::PtyEvent;
use crate::{paths, spawn_cwd};

/// Una sesión que se muere nada más nacer y con error no ha llegado a ser
/// usable: casi siempre es un entorno mal configurado (una distro WSL que no
/// arranca, un contenedor que sale al instante, un dispositivo ADB que rechaza
/// la shell). Ahí la pestaña se queda abierta con el código a la vista, porque
/// cerrarla haría desaparecer la única pista de qué ha pasado.
const FAILED_SESSION: Duration = Duration::from_millis(3000);
/// Un REPL que termina con error antes de esto no se cierra: su pestaña se
/// queda con la salida y el código, para ver por qué no arrancó.
const FAILED_REPL_SESSION: Duration = Duration::from_secs(15);
/// Espera antes de reabrir una sesión WSL que WSL cerró al arrancar: da
/// tiempo a que termine de apagarse la instancia anterior de la distro.
const WSL_STARTUP_RETRY_DELAY: Duration = Duration::from_secs(2);
/// Como mucho un reintento por pestaña y entorno en este intervalo: si WSL
/// sigue fallando, la pestaña muestra el error en vez de reintentar sin fin.
const WSL_STARTUP_RETRY_WINDOW: Duration = Duration::from_secs(120);
/// Solo una sesión que muere poco después de abrirse es un arranque fallido;
/// medido: `wsl.exe` se rinde a los ~20 s.
const WSL_STARTUP_RETRY_MAX_SESSION: Duration = Duration::from_secs(60);
/// `actionCommandsAtOnce`: lo más que se espera a que la shell empiece a
/// repintar la orden de una acción para retenerla. Desde ahí se junta
/// mientras siga llegando eco (`pty::ECHO_HOLD_GAP`, como mucho 8 s). Eran 2 s
/// contados desde que se pedía: con el equipo cargado, Clink tardaba más en
/// empezar y se veía letra a letra (15-11).
const ACTION_ECHO_HOLD_MAX: Duration = Duration::from_secs(5);
/// Cuánto tiene que llevar callada una shell recién abierta (ya con su prompt
/// pintado) para escribirle las órdenes que esperaban en cola, y lo más que se
/// espera aunque no se calle. Ver `flush_pending_commands`.
const QUEUED_COMMAND_QUIET: Duration = Duration::from_millis(250);
const QUEUED_COMMAND_QUIET_MAX: Duration = Duration::from_secs(3);

/// Salida de `wsl.exe` que indica que la VM o el contenedor de la distro se
/// cerró por la fuerza mientras la sesión arrancaba (`0x80370107`), o que el
/// servicio de WSL falló sin más detalle («Error catastrófico»,
/// `Wsl/Service/E_UNEXPECTED`). Las dos salen en la misma carrera: una shell
/// nueva de la distro mientras se apaga la anterior. También el servicio que
/// no contesta a tiempo (`Wsl/Service/WSAETIMEDOUT`): en la build 96 un REPL de
/// Ubuntu abierto justo tras cerrar otro salió así con código -1.
fn is_transient_wsl_exit(code: Option<i32>, startup_output: &str) -> bool {
    let output = startup_output.to_ascii_lowercase();
    code.unwrap_or(-1) != 0
        && (output.contains("0x80370107")
            || output.contains("wsl/service/e_unexpected")
            || output.contains("wsl/service/wsaetimedout"))
}

/// Un programa que no es una shell (un REPL o una IA de terminal) y que ha
/// terminado con error: ¿se queda su pestaña con la salida y el código?
///
/// Un REPL, si salió poco después de abrirse (no llegó a arrancar). Una IA,
/// tarde lo que tarde: casi siempre sale porque le falta la clave o la sesión,
/// y antes de decirlo mira actualizaciones, red o credenciales. Grok tardó
/// 9,5 s en la build 65 y 16 s en la 66 (equipo cargado): con el límite de los
/// REPL, la pestaña se cerraba llevándose el mensaje y el aviso de configurar
/// la clave (`aiKeyOffer`), y si era la última, la ventana entera.
fn failed_program_start(env: &Environment, elapsed: Duration) -> bool {
    if env.id.starts_with("ai:") {
        return true;
    }
    let limit = if env.transport == crate::environments::Transport::Wsl {
        WSL_STARTUP_RETRY_MAX_SESSION
    } else {
        FAILED_REPL_SESSION
    };
    (env.repl || env.kind == crate::environments::ShellKind::Repl) && elapsed < limit
}

#[cfg(test)]
mod wsl_startup_retry_tests {
    #[test]
    fn solo_el_cierre_forzado_de_la_vm_de_wsl_se_reintenta_y_una_vez() {
        let error = "Se forzó el cierre de la máquina virtual o del contenedor.\r\nCódigo de error: Wsl/Service/0x80370107";
        assert!(super::is_transient_wsl_exit(Some(-1), error));
        assert!(!super::is_transient_wsl_exit(Some(0), error));
        assert!(!super::is_transient_wsl_exit(Some(1), "bash: exit"));
        let unexpected = "Error catastrófico \r\nCódigo de error: Wsl/Service/E_UNEXPECTED";
        assert!(super::is_transient_wsl_exit(Some(-1), unexpected));
        assert!(!super::is_transient_wsl_exit(Some(0), unexpected));
        let timed_out = "Se produjo un error durante el intento de conexión ya que la parte conectada no respondió adecuadamente tras un periodo de tiempo.\r\nCódigo de error: Wsl/Service/WSAETIMEDOUT";
        assert!(super::is_transient_wsl_exit(Some(-1), timed_out));
        assert!(!super::is_transient_wsl_exit(Some(0), timed_out));
        assert!(!super::is_transient_wsl_exit(
            Some(1),
            "E_UNEXPECTED en la salida de un programa"
        ));
        assert!(super::allow_wsl_startup_retry(
            "tab-retry-test",
            "wsl:Alpine"
        ));
        assert!(
            !super::allow_wsl_startup_retry("tab-retry-test", "wsl:Alpine"),
            "una sola vez"
        );
        // Otro entorno en la misma pestaña tiene su propio reintento: en el
        // E2E, Alpine lo gastaba y Perl de Ubuntu, medio minuto después, ya no
        // podía reintentar y su pestaña se cerraba.
        assert!(super::allow_wsl_startup_retry(
            "tab-retry-test",
            "wsl:Ubuntu:lang:perl"
        ));
        assert!(super::allow_wsl_startup_retry(
            "tab-retry-test-2",
            "wsl:Alpine"
        ));
    }
}

fn allow_wsl_startup_retry(tab_id: &str, env_id: &str) -> bool {
    static LAST_RETRY: once_cell::sync::Lazy<Mutex<std::collections::HashMap<String, Instant>>> =
        once_cell::sync::Lazy::new(|| Mutex::new(std::collections::HashMap::new()));
    let key = format!("{tab_id}/{env_id}");
    let mut retries = LAST_RETRY.lock();
    retries.retain(|_, at| at.elapsed() < WSL_STARTUP_RETRY_WINDOW);
    if retries.contains_key(&key) {
        return false;
    }
    retries.insert(key, Instant::now());
    true
}

/// La ConPTY redistribuida nace con `PSEUDOCONSOLE_INHERIT_CURSOR` y pregunta
/// la posición mediante DSR antes de procesar la primera orden. Si nadie
/// contesta, su espera interna es de unos tres segundos. El xterm aún no ve la
/// salida durante la inicialización, así que el backend responde que la nueva
/// pantalla empieza en 1,1 y consume únicamente esa sonda de arranque. Si la
/// cabecera la pone el backend (`Tab::startup_cursor_row`), la fila es la que
/// queda debajo de ella.
const STARTUP_CURSOR_QUERY: &str = "\x1b[6n";
/// Lo primero que escribe la ConPTY redistribuida («restaurar la ventana»), a
/// veces en la misma lectura que sus preguntas y casi siempre en otra.
const STARTUP_WINDOW_RESTORE: &str = "\x1b[1t";
/// Posición en la que `clear_view` deja el cursor de xterm antes de arrancar
/// la PTY de un entorno nuevo: la fila 1 que contesta el backend.
const CLEAR_VIEW_CURSOR_HOME: &str = "\x1b[1;1H";
const STARTUP_ATTRIBUTES_QUERY: &str = "\x1b[c";
const STARTUP_ATTRIBUTES_QUERY_WITH_ZERO: &str = "\x1b[0c";
const STARTUP_ATTRIBUTES_REPORT: &str = "\x1b[?1;2c";

fn startup_cursor_report(row: u16) -> String {
    format!("\x1b[{row};1R")
}

fn remove_startup_query(data: &mut String, query: &str) -> bool {
    if !data.contains(query) {
        return false;
    }
    *data = data.replace(query, "");
    true
}

/// ConPTY hace sus preguntas en cuanto nace, en milisegundos. Un programa
/// que pregunte lo mismo (Gemini CLI pregunta los atributos antes de dibujar)
/// tarda más en arrancar: pasado este plazo, sus preguntas van a xterm.
const STARTUP_PROBES_WINDOW: Duration = Duration::from_millis(1500);

/// Quita de la salida las sondas de arranque de ConPTY (posición y atributos)
/// mientras la pestaña arranca o su ventana de sondas sigue abierta, y apunta
/// cuáles hay que contestar.
///
/// En los entornos sin limpieza inicial (los REPL y las IA) la ventana se
/// cierra con lo primero que pase: la pregunta de atributos (la última que
/// hace ConPTY), la primera salida de verdad o el plazo. Build 87: cerrarla
/// solo con la salida se comía la pregunta del propio Gemini CLI, que se
/// quedaba en negro esperando su respuesta.
fn take_startup_probes(tab: &mut Tab, data: &mut String) -> bool {
    if !tab.initializing
        && tab.startup_probes_open
        && tab.startup_cursor_row.is_some()
        && tab.startup_probes_opened_at.elapsed() >= STARTUP_PROBES_WINDOW
    {
        tab.startup_probes_open = false;
    }
    if !tab.initializing && !tab.startup_probes_open {
        return false;
    }
    // Sin esto ese primer trozo cerraba la ventana y la pregunta la contestaba
    // xterm, con la cabecera pintada o sin pintar según llegara.
    if tab.startup_cursor_row.is_none() {
        remove_startup_query(data, STARTUP_WINDOW_RESTORE);
    }
    let cursor = remove_startup_query(data, STARTUP_CURSOR_QUERY);
    let attributes = remove_startup_query(data, STARTUP_ATTRIBUTES_QUERY);
    let attributes_with_zero = remove_startup_query(data, STARTUP_ATTRIBUTES_QUERY_WITH_ZERO);
    tab.startup_cursor_query_pending |= cursor;
    tab.startup_attributes_query_pending |= attributes || attributes_with_zero;
    if !data.is_empty() || attributes || attributes_with_zero {
        tab.startup_probes_open = false;
    }
    cursor || attributes || attributes_with_zero
}

/// La salida del pty empieza a llegar en cuanto se spawnea, pero el frontend
/// puede no estar listo todavía para esa pestaña: en el primer arranque ni
/// siquiera se ha montado el componente, y en una pestaña nueva el xterm se
/// crea después de que `create_tab` devuelva. Sin esto, el banner y el primer
/// prompt de la shell se perderían.
///
/// El tope evita que el buffer crezca sin límite si el frontend nunca llega a
/// estar listo (p. ej. falla al cargar): se descartan los mensajes más
/// antiguos, conservando los recientes.
const MAX_PENDING_OUTPUT: usize = 500;

/// Cuenta las filas que ocupa un bloque de texto en xterm, no solo sus saltos
/// de línea. Al estrechar una casilla, una línea que antes cabía en una fila
/// puede ocupar varias y dejar el final del banner antiguo visible si se
/// limpia usando únicamente `text.lines().count()`.
fn banner_visual_rows(text: &str, columns: u16) -> usize {
    // `0` aparece durante el primer frame de xterm y significa "todavía no
    // medido", no una terminal de una columna. Mantener el mismo valor de
    // respaldo que usa `build_banner` evita limpiar cientos de filas ficticias
    // y desplazar el prompt cuando llega ese primer resize.
    let width = if columns == 0 {
        80
    } else {
        usize::from(columns)
    };
    text.split('\n')
        .map(|line| {
            let visible = crate::current_dir::strip_ansi(line.trim_end_matches('\r'))
                .chars()
                .count();
            visible.max(1).div_ceil(width)
        })
        .sum::<usize>()
        .max(1)
}

fn banner_with_environment_note(env: &Environment, banner: &str) -> String {
    if banner.is_empty() {
        return String::new();
    }
    let note = env
        .note
        .as_deref()
        .map(|value| format!("\x1b[33m{value}\x1b[0m\r\n\r\n"))
        .unwrap_or_default();
    format!("{banner}{note}")
}

pub const MAX_PTY_INPUT_CHARS: usize = 4 * 1024 * 1024;

// ---- Eventos hacia el frontend ----

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataEvent {
    pub tab_id: String,
    pub data: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExitEvent {
    pub tab_id: String,
    pub code: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearEvent {
    pub tab_id: String,
    pub new_session: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabClosedEvent {
    pub tab_id: String,
    pub active_tab_id: Option<String>,
    /// Para volver a abrirla (`reopenTab`); nada si no es de las que se
    /// recuperan.
    pub closed: Option<crate::terminal::saved_tabs::SavedTab>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandNotFoundEvent {
    pub tab_id: String,
    pub suggestion: crate::command_not_found::ToolSuggestion,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvChangedEvent {
    pub tab_id: String,
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SemanticZoneEvent {
    pub tab_id: String,
    pub kind: String,
    pub payload: Option<String>,
}

/// Recorta una cola de texto a sus últimos `max` caracteres, sin partir un
/// carácter multibyte por la mitad.
fn emit_missing_suggestion(
    app: &AppHandle,
    tab_id: &str,
    suggestion: Option<crate::command_not_found::ToolSuggestion>,
) {
    let Some(suggestion) = suggestion else {
        return;
    };
    log_info!(
        "Comando no encontrado",
        serde_json::json!({ "tabId": tab_id, "tool": suggestion.tool })
    );
    let _ = app.emit(
        "command-not-found",
        CommandNotFoundEvent {
            tab_id: tab_id.to_string(),
            suggestion,
        },
    );
}

fn trim_to_last_chars(buffer: &mut String, max: usize) {
    let length = buffer.chars().count();
    if length <= max {
        return;
    }
    let start = buffer
        .char_indices()
        .nth(length - max)
        .map(|(index, _)| index)
        .unwrap_or(0);
    buffer.drain(..start);
}

/// Diagnóstico del arranque: dónde deja ConPTY el cursor según lo que pintó
/// antes del marcador de inicialización (esa salida no llega a xterm). Solo
/// interpreta lo que ConPTY usa al repintar —posicionamiento CSI, CR, LF y
/// texto—; el resto se ignora. Devuelve (fila, columna) desde 0.
fn startup_cursor_hint(output: &str) -> (u32, u32) {
    let (mut row, mut col) = (0u32, 0u32);
    let mut chars = output.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\x1b' => match chars.next() {
                Some('[') => {
                    let mut params = String::new();
                    let mut final_byte = None;
                    for next in chars.by_ref() {
                        if ('\x40'..='\x7e').contains(&next) {
                            final_byte = Some(next);
                            break;
                        }
                        params.push(next);
                    }
                    let mut numbers = params
                        .split(';')
                        .map(|part| part.parse::<u32>().unwrap_or(1).max(1));
                    let first = numbers.next().unwrap_or(1);
                    match final_byte {
                        Some('H' | 'f') => {
                            row = first - 1;
                            col = numbers.next().unwrap_or(1) - 1;
                        }
                        Some('A') => row = row.saturating_sub(first),
                        Some('B') => row += first,
                        Some('C') => col += first,
                        Some('D') => col = col.saturating_sub(first),
                        Some('G') => col = first - 1,
                        _ => {}
                    }
                }
                // OSC (títulos): hasta BEL o ST.
                Some(']') => {
                    while let Some(next) = chars.next() {
                        if next == '\x07' {
                            break;
                        }
                        if next == '\x1b' {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\r' => col = 0,
            '\n' => row += 1,
            '\x08' => col = col.saturating_sub(1),
            other if !other.is_control() => col += 1,
            _ => {}
        }
    }
    (row, col)
}

/// Lo que se añade al banner sustituto para que xterm acabe donde ConPTY dejó
/// el cursor al terminar el arranque. xterm sale del banner en `expected_row`,
/// columna 0. Bajar se hace con saltos de línea, que al llegar abajo hacen
/// scroll igual que hizo ConPTY; subir, con CUU. Si ya coinciden, nada.
fn startup_alignment(row: u32, col: u32, expected_row: u32) -> Option<String> {
    if row == expected_row {
        return None;
    }
    let mut sequence = if row > expected_row {
        "\r\n".repeat((row - expected_row) as usize)
    } else {
        format!("\x1b[{}A", expected_row - row)
    };
    if col > 0 {
        sequence.push_str(&format!("\x1b[{}G", col + 1));
    }
    Some(sequence)
}

/// El gestor de paquetes de Windows de esta máquina, detectado una sola vez.
fn windows_package_manager() -> Option<&'static str> {
    if !crate::platform::host().is_windows() {
        return None;
    }
    static MANAGER: once_cell::sync::Lazy<Option<&'static str>> =
        once_cell::sync::Lazy::new(|| {
            crate::package_aliases::detect_windows_manager(&crate::path_env::is_tool_installed)
        });
    *MANAGER
}

/// La carpeta de scripts del usuario: la que haya elegido o la de fábrica.
pub fn scripts_folder() -> PathBuf {
    crate::settings::string_setting(&crate::settings::load_settings(), "scriptsFolder")
        .map(PathBuf::from)
        .unwrap_or_else(paths::default_scripts_dir)
}

/// El contenido de la biblioteca no cambia entre dos pestañas abiertas en
/// rápida sucesión. Escanearlo de nuevo para cada PTY hacía que el coste del
/// disco quedase dentro del camino crítico, especialmente en Windows Defender
/// o en una carpeta sincronizada. El sello del directorio invalida la entrada
/// cuando se añade o elimina un script; la caducidad corta cubre también los
/// cambios internos que no actualicen el sello del directorio.
struct ScriptAliasCache {
    key: String,
    aliases: Vec<crate::alias_profiles::ScriptAlias>,
    refreshed_at: Instant,
}

static SCRIPT_ALIAS_CACHE: once_cell::sync::Lazy<Mutex<Option<ScriptAliasCache>>> =
    once_cell::sync::Lazy::new(|| Mutex::new(None));

const SCRIPT_ALIAS_CACHE_TTL: Duration = Duration::from_secs(2);
// ConPTY puede tardar más en equipos lentos o al iniciar una shell fría. La
// espera ocurre en segundo plano; este margen evita descartar arranques válidos
// como el que fallaba tras ocho segundos sin bloquear la ventana.
const PTY_SPAWN_TIMEOUT: Duration = Duration::from_secs(30);

fn script_alias_cache_key(env: &Environment, folder: &Path, manual_aliases: &str) -> String {
    let language = crate::i18n::active_language();
    let modified = std::fs::metadata(folder)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let mut manual_hasher = std::collections::hash_map::DefaultHasher::new();
    manual_aliases.hash(&mut manual_hasher);
    let manual_hash = manual_hasher.finish();
    format!(
        "{}|{:?}|{:?}|{}|{}|{}|{}|{}|{}",
        env.id,
        env.kind,
        env.transport,
        env.host_root.as_deref().unwrap_or_default(),
        env.container_root.as_deref().unwrap_or_default(),
        folder.to_string_lossy(),
        modified,
        manual_hash,
        language,
    )
}

/// Un alias por script detectado, con su comando de lanzamiento ya construido
/// para esta shell. Los scripts que no se pueden lanzar desde aquí (un `.ps1`
/// dentro de un contenedor, por ejemplo) se quedan fuera.
fn script_aliases_for(env: &Environment) -> Vec<crate::alias_profiles::ScriptAlias> {
    let folder = scripts_folder();
    let manual_text = crate::preferences::current().manual_aliases_text;
    let key = script_alias_cache_key(env, &folder, &manual_text);
    {
        let cache = SCRIPT_ALIAS_CACHE.lock();
        if let Some(cached) = cache.as_ref().filter(|cached| {
            cached.key == key && cached.refreshed_at.elapsed() < SCRIPT_ALIAS_CACHE_TTL
        }) {
            return cached.aliases.clone();
        }
    }

    let types = crate::scripts::FileTypes::here();
    let scripts = crate::scripts::list_all_scripts(&folder, &types, &types.default_ids());
    let context = crate::app::panel_commands::launch_context(env);
    let mut aliases: Vec<_> = crate::scripts::resolve_script_aliases(&scripts, env.kind)
        .into_iter()
        .filter_map(|(alias_name, script)| {
            let launch_command =
                crate::scripts::build_launch_command(script, env.kind, false, "", &context)
                    .map(|command| crate::scripts::with_active_language(env.kind, command))?;
            Some(crate::alias_profiles::ScriptAlias {
                alias_name,
                launch_command,
            })
        })
        .collect();
    for alias in manual_aliases_from_text(&manual_text) {
        if aliases
            .iter()
            .any(|known| known.alias_name == alias.alias_name)
        {
            continue;
        }
        aliases.push(alias);
    }
    let mut cache = SCRIPT_ALIAS_CACHE.lock();
    *cache = Some(ScriptAliasCache {
        key,
        aliases: aliases.clone(),
        refreshed_at: Instant::now(),
    });
    aliases
}

/// Las shells del host reciben un script que termina en nuestro marcador de
/// limpieza. Los REPL, contenedores y dispositivos no lo reciben: su prompt
/// inicial no debe quedar retenido esperando un marcador que nunca llegará.
fn waits_for_initial_clear(env: &Environment) -> bool {
    let is_repl = env.repl || env.kind == crate::environments::ShellKind::Repl;
    env.loads_host_files() && !is_repl
}

/// Contenedores, dispositivos y distros que no ven el disco de Windows: sin
/// archivos que leer, su cabecera la escribe el backend.
fn backend_paints_banner(env: &Environment) -> bool {
    !env.loads_host_files() && !env.repl && env.kind != crate::environments::ShellKind::Repl
}

/// La cabecera del backend acaba de salir: ya se sabe en qué fila queda xterm.
fn note_backend_banner(tab: &mut Tab) {
    if tab.startup_cursor_row.is_none() {
        let row = u16::try_from(tab.banner_rows).unwrap_or(u16::MAX);
        tab.startup_cursor_row = Some(row.clamp(1, tab.viewport.rows.max(1)));
    }
}

/// ConPTY espera su respuesta unos tres segundos; pasados, lo que se le
/// conteste le llega a la shell como texto tecleado.
const STARTUP_BANNER_LIMIT: Duration = Duration::from_secs(2);

fn take_pending_banner(tab: &mut Tab) -> Option<String> {
    if !tab.initial_banner_pending {
        return None;
    }
    tab.initial_banner_pending = false;
    tab.initializing = false;
    note_backend_banner(tab);
    Some(tab.banner_text.clone())
}

/// Se acabó el plazo: sale la cabecera que haya, aunque la casilla no se haya
/// medido. Si aún no está hecha, esta sesión empieza sin ella.
fn settle_startup_banner(tab: &mut Tab) -> Option<String> {
    let banner = take_pending_banner(tab);
    tab.startup_cursor_row.get_or_insert(1);
    banner
}

/// Un transporte sin script de inicio (como ADB) no tiene un marcador que
/// libere la salida retenida: necesita el primer resize medido por xterm. Al
/// cambiar de entorno se reutiliza un xterm ya listo y puede conservar el
/// mismo tamaño, por lo que el frontend no enviará otro resize por sí solo.
/// Entorno WSL cuya distro no respondió durante la detección.
fn is_unverified_wsl(env: &Environment) -> bool {
    env.transport == crate::environments::Transport::Wsl
        && env
            .label
            .ends_with(crate::environments::WSL_UNVERIFIED_SUFFIX)
}

fn should_release_transport_startup(tab: &Tab) -> bool {
    tab.ready && tab.pending_init_command.is_none() && tab.initial_banner_pending
}

/// La geometría con la que se libera el arranque de una pestaña: la que ya
/// confirmó el frontend si llegó antes que la preparación en segundo plano;
/// si no, la de nacimiento, que se guarda hasta el primer `pty_resize`.
fn effective_startup_viewport(tab: &mut Tab, birth: Viewport) -> Viewport {
    if !tab.viewport_confirmed {
        tab.viewport = birth;
    }
    tab.viewport
}

/// Valor numérico de una variable que solo se respeta bajo E2E.
fn e2e_number(name: &str) -> Option<u64> {
    if std::env::var("LTERMINAL_E2E_TESTING").as_deref() != Ok("1") {
        return None;
    }
    std::env::var(name).ok()?.trim().parse().ok()
}

/// Retraso de la preparación del banner que solo existe bajo E2E
/// (`LTERMINAL_E2E_BANNER_DELAY_MS`, máximo 10 s).
fn e2e_banner_delay() -> Option<std::time::Duration> {
    let millis = e2e_number("LTERMINAL_E2E_BANNER_DELAY_MS")?;
    (millis > 0).then(|| std::time::Duration::from_millis(millis.min(10_000)))
}

/// Filas de nacimiento forzadas bajo E2E (`LTERMINAL_E2E_BIRTH_ROWS`): simulan
/// la geometría heredada de la ventana antes de que el panel anterior informe
/// de su nuevo alto tras dividir.
fn e2e_birth_rows() -> Option<u16> {
    let rows = e2e_number("LTERMINAL_E2E_BIRTH_ROWS")?;
    (1..=500).contains(&rows).then_some(rows as u16)
}

fn manual_aliases_from_text(text: &str) -> Vec<crate::alias_profiles::ScriptAlias> {
    let mut aliases = Vec::new();
    for line in text.lines().take(200) {
        let Some((raw_name, raw_command)) = line.split_once('=') else {
            continue;
        };
        let name = raw_name.trim();
        let command = raw_command.trim();
        if name.is_empty() || command.is_empty() || name.len() > 40 || command.len() > 2048 {
            continue;
        }
        if !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            continue;
        }
        if aliases
            .iter()
            .any(|alias: &crate::alias_profiles::ScriptAlias| alias.alias_name == name)
        {
            continue;
        }
        aliases.push(crate::alias_profiles::ScriptAlias {
            alias_name: name.to_string(),
            launch_command: command.to_string(),
        });
    }
    aliases
}

/// El idioma con el que se generan los textos que escribe el backend.
fn active_language() -> String {
    let preference = crate::preferences::current().language;
    crate::i18n::resolve_language(&preference, &crate::i18n::system_locale())
}

/// Lo que se le entrega al frontend, ya sea al momento o desde la cola.
#[derive(Debug, Clone)]
enum Outbound {
    Data(String),
    /// `new_session`: detrás viene otra shell. Sin él es un `clear` escrito (o
    /// el banner), y la orden en marcha la tiene que cerrar su prompt.
    Clear {
        new_session: bool,
    },
    Exit(Option<i32>),
}

impl Outbound {
    fn emit(self, app: &AppHandle, tab_id: &str) {
        let result = match self {
            Outbound::Data(data) => app.emit(
                "pty-data",
                DataEvent {
                    tab_id: tab_id.to_string(),
                    data,
                },
            ),
            Outbound::Clear { new_session } => app.emit(
                "pty-clear",
                ClearEvent {
                    tab_id: tab_id.to_string(),
                    new_session,
                },
            ),
            Outbound::Exit(code) => app.emit(
                "pty-exit",
                ExitEvent {
                    tab_id: tab_id.to_string(),
                    code,
                },
            ),
        };
        if let Err(error) = result {
            log_debug!(
                "No se pudo emitir un evento de pestaña",
                serde_json::json!({ "tabId": tab_id, "error": error.to_string() })
            );
        }
    }
}

/// Lo que el frontend ve de una pestaña.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabSummary {
    pub id: String,
    pub label: String,
    pub env_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabList {
    pub tabs: Vec<TabSummary>,
    pub active_tab_id: Option<String>,
}

// ---- Estado ----

/// Cuánta salida reciente se conserva para reconocer el prompt y los mensajes
/// de "comando no encontrado". El prompt cabe de sobra en 4 KiB; para el
/// directorio se guarda más porque un comando ruidoso puede empujarlo lejos.
const OUTPUT_BUFFER_CHARS: usize = 4_000;
const CWD_BUFFER_CHARS: usize = 12_000;
/// Límite de columnas que puede reservar la terminal horizontal. Debe ser
/// mayor que la reserva preventiva del frontend (1024); si el backend la
/// rechazara, xterm quedaría ancho mientras ConPTY seguiría envolviendo la
/// entrada con la rejilla corta y el eco aparecería escalonado.
const MAX_TERMINAL_COLS: i64 = 16_384;
const MIN_INTERACTIVE_COLS: u16 = 1_024;

struct Tab {
    id: String,
    label: String,
    /// El nombre que pidió quien la abrió desde fuera (`wterminal open
    /// --title`, un traspaso de consola). Manda sobre el del entorno.
    title: Option<String>,
    env_id: Option<String>,
    /// El entorno con el que corre ahora mismo. Hace falta entero para traducir
    /// las rutas del prompt y para saber a qué distro apunta una sugerencia de
    /// instalación.
    env: Option<Environment>,
    cwd: Option<PathBuf>,
    /// Sube en cada respawn. Una entrega que llega con una generación vieja es
    /// de un pty ya reemplazado y se descarta.
    generation: u64,
    /// Instante en que se solicitó esta sesión. Se consume al primer bloque de
    /// salida posterior al marcador de limpieza para medir el tiempo que el
    /// usuario realmente espera al cambiar de shell.
    startup_started_at: Option<Instant>,
    session: Option<Arc<PtySession>>,
    /// El frontend aún no tiene un xterm para esta pestaña.
    ready: bool,
    pending: VecDeque<Outbound>,
    /// El título completo de la última limpieza. Repetirlo significa que ConPTY
    /// ha reemitido un título antiguo, no que la shell haya limpiado otra vez.
    last_clear_marker: Option<String>,
    /// Cola de salida reciente para el detector de "comando no encontrado".
    output_buffer: String,
    /// Cola más larga, para reconocer el prompt aunque haya scrolleado.
    cwd_buffer: String,
    /// La carpeta en la que estaba la pestaña antes de pasar a una shell
    /// NSudo (TrustedInstaller). Al volver a una shell normal se recupera
    /// esta, no la de la sesión elevada (21-11).
    cwd_before_elevated: Option<PathBuf>,
    /// El último comando que se reportó como no encontrado, para no sugerir lo
    /// mismo dos veces seguidas.
    last_missing_command: Option<String>,
    /// Metadatos OSC 133, separados de la salida visible y tolerantes a
    /// secuencias partidas entre lecturas del PTY.
    semantic_zones: SemanticZoneSplitter,
    /// Filas que ocupa el último banner calculado. Es solo metadato para
    /// diagnósticos y no reserva ni limpia filas dentro de xterm.
    banner_rows: usize,
    /// Texto del último banner, conservado para la impresión inicial y para
    /// regenerar el archivo que imprime el alias explícito `sysinfo`.
    banner_text: String,
    /// Tamaño real de esta casilla. El viewport global solo sirve como valor
    /// inicial: en una rejilla cada pestaña puede tener unas dimensiones
    /// distintas (y la última en redimensionarse no debe dictar el banner de
    /// las demás).
    viewport: Viewport,
    /// Número de paneles visibles cuando se pintó el banner. Se conserva para
    /// que el repintado progresivo no vuelva accidentalmente al modo de una
    /// sola terminal mientras llegan los datos lentos del sistema.
    pane_count: usize,
    /// Durante el arranque la shell aún está cargando aliases, limpiando la
    /// pantalla y mostrando el banner/prompt inicial.
    initializing: bool,
    /// Salida provisional del arranque. Normalmente se descarta al recibir el
    /// marcador de inicialización, pero si la shell muere antes de llegar a él
    /// contiene el diagnóstico del lanzador (NSudo, WSL, Docker, etc.).
    startup_output: String,
    /// ConPTY pidió la posición inicial antes de que `spawn_pty` pudiera
    /// guardar la sesión. Se responde en cuanto el writer queda disponible.
    startup_cursor_query_pending: bool,
    /// Igual que la posición, ConPTY consulta los atributos VT del terminal y
    /// espera una respuesta antes de liberar la shell.
    startup_attributes_query_pending: bool,
    /// La fila (desde 1) que se contesta a esa pregunta. `None`: la cabecera la
    /// pone el backend y aún no ha salido. Contestar 1 y pintarla después dejaba
    /// el prompt encima de ella (build 50, 2 de cada 392 arranques).
    startup_cursor_row: Option<u16>,
    /// Ventana de las sondas de arranque de ConPTY en los entornos que no
    /// esperan la limpieza inicial (los REPL). Se cierra con la primera
    /// salida que no sea sonda. Sin esto las contestaba xterm, y si la
    /// interfaz iba cargada y tardaba más de los ~3 s que espera ConPTY, la
    /// respuesta (`62;4;9;22c`) le llegaba al REPL como texto tecleado
    /// (build 86, Node).
    startup_probes_open: bool,
    /// Cuándo se abrió esa ventana: pasado `STARTUP_PROBES_WINDOW` se cierra
    /// aunque el programa no haya escrito nada.
    startup_probes_opened_at: Instant,
    /// El script que limpia la consola y carga los aliases. En una pestaña
    /// nueva se retiene hasta el primer `pty_resize` real del frontend; usar
    /// el viewport persistido aquí hacía nacer el banner con el ancho de una
    /// rejilla anterior y después intentaba refluirlo encima del prompt.
    pending_init_command: Option<String>,
    /// El script de inicialización ya fue escrito en el PTY y puede haber
    /// más `resize` antes de que llegue su marcador. Mientras esté activo no
    /// se debe liberar el banner desde `resize`: hacerlo dejaba la nueva
    /// casilla con el cursor después del banner y sin el prompt.
    init_command_in_flight: bool,
    /// El frontend ya envió la geometría medida de su xterm. Hasta entonces
    /// `viewport` es el de otra pestaña (`TabManager::viewport`) y la shell
    /// no debe empezar a escribir: ConPTY posiciona el eco con coordenadas
    /// absolutas y un banner impreso con otras filas desplazaba la primera
    /// orden una o dos filas por debajo del prompt.
    viewport_confirmed: bool,
    /// Un programa a pantalla completa ocupa la pestaña (`full-screen-app.ts`
    /// en el frontend): la PTY usa justo las columnas visibles, sin la
    /// reserva mínima de las shells, para que dibuje en lo que se ve.
    exact_width: bool,
    /// Para transportes sin script de inicialización (Docker/ADB/Wine), el
    /// banner se entrega como salida PTY en el primer resize real, o al
    /// reutilizar el viewport vigente cuando el xterm ya estaba montado. Los
    /// REPL dejan este indicador vacío para no intercalar texto con su prompt.
    initial_banner_pending: bool,
    /// Carpeta que el panel «Aquí» está escaneando para esta pestaña.
    here_scripts_dir: Option<String>,
    /// La eligió el usuario a mano: entonces no la pisa el cwd de la shell.
    here_manual: bool,
    /// Carpeta que el explorador lateral enseña para esta pestaña.
    explorer_dir: Option<String>,
    /// La shell está esperando el Enter de una pausa, no un comando. Ver
    /// `write_command`.
    awaiting_pause: bool,
    /// Comandos solicitados por paneles mientras una shell nueva todavía está
    /// ejecutando su inicializador. Se liberan después del marcador de
    /// limpieza, cuando ya acepta entrada; sin esta cola el primer script
    /// podía perderse al cambiar de cmd a PowerShell (o a otra shell). Cada
    /// una con lo que se teclea y la orden de verdad (para la pestaña).
    pending_commands: VecDeque<(String, String)>,
    /// La cola se está escribiendo desde otro hilo, a la espera de que la
    /// shell recién abierta se calle: lo que escriba un panel mientras tanto
    /// se pone detrás, para no adelantarse.
    flushing_commands: bool,
    /// La ocupa la cola de instalaciones: lo que se teclee aquí caería dentro
    /// del instalador o pegado a la orden siguiente. Ver [`TabManager::reserve`].
    reserved: bool,
    /// Hay una orden en marcha, según las marcas que ve la interfaz: al cerrar
    /// la ventana se pregunta (`closeWarning`).
    running: bool,
}

/// Una respuesta de xterm a la aplicación, no algo tecleado.
fn is_terminal_reply(data: &str) -> bool {
    if matches!(data, "\x1b[I" | "\x1b[O") {
        return true;
    }
    if data.starts_with("\x1b]") || data.starts_with("\x1bP") {
        return true;
    }
    data.strip_prefix("\x1b[").is_some_and(|rest| {
        rest.ends_with(['R', 'c', 'n', 'y', 't'])
            && rest[..rest.len() - 1]
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, ';' | '?' | '>' | '=' | '$'))
    })
}

impl Tab {
    fn pending(id: String, env: &Environment, viewport: Viewport, pane_count: usize) -> Self {
        Self {
            id,
            label: env.label.clone(),
            title: None,
            // La pestaña ya representa el entorno solicitado aunque el hilo
            // PTY todavía no haya terminado. Publicarlo desde el principio
            // mantiene marcada la shell activa en el selector del frontend.
            env_id: Some(env.id.clone()),
            env: None,
            cwd: None,
            generation: 0,
            startup_started_at: None,
            session: None,
            ready: false,
            pending: VecDeque::new(),
            last_clear_marker: None,
            output_buffer: String::new(),
            cwd_buffer: String::new(),
            cwd_before_elevated: None,
            last_missing_command: None,
            semantic_zones: SemanticZoneSplitter::new(),
            banner_rows: 0,
            banner_text: String::new(),
            viewport,
            pane_count: pane_count.max(1),
            initializing: waits_for_initial_clear(env),
            startup_cursor_row: Some(1),
            startup_output: String::new(),
            startup_cursor_query_pending: false,
            startup_attributes_query_pending: false,
            startup_probes_open: true,
            startup_probes_opened_at: Instant::now(),
            pending_init_command: None,
            init_command_in_flight: false,
            viewport_confirmed: false,
            exact_width: false,
            initial_banner_pending: false,
            here_scripts_dir: None,
            here_manual: false,
            explorer_dir: None,
            awaiting_pause: false,
            pending_commands: VecDeque::new(),
            flushing_commands: false,
            reserved: false,
            running: false,
        }
    }

    /// Lo que hace falta para volver a abrirla. Ni la cola de instalaciones ni
    /// una consola traspasada se pueden repetir, y una shell elevada con NSudo
    /// no se vuelve a elevar sola: en su lugar, la de fábrica donde estaba.
    fn saved(&self) -> Option<crate::terminal::saved_tabs::SavedTab> {
        if self.reserved || self.env_id.as_deref() == Some(crate::terminal::handoff::ADOPTED_ENV_ID)
        {
            return None;
        }
        let elevated = self.env_id.as_deref().is_some_and(is_nsudo_env);
        let cwd = if elevated {
            self.cwd_before_elevated.as_ref()
        } else {
            self.cwd.as_ref()
        };
        Some(crate::terminal::saved_tabs::SavedTab {
            env_id: self.env_id.clone().filter(|_| !elevated),
            cwd: cwd.map(|cwd| cwd.to_string_lossy().into_owned()),
            ..Default::default()
        })
    }

    /// Con qué se instala un programa que falta en esta pestaña; `None` si no
    /// se sabe o si ya se dijo.
    fn missing_suggestion(
        &mut self,
        program: &str,
    ) -> Option<crate::command_not_found::ToolSuggestion> {
        let env = self.env.as_ref()?;
        let program = program.to_lowercase();
        if self.last_missing_command.as_deref() == Some(program.as_str()) {
            return None;
        }
        let suggestion = crate::command_not_found::resolve_tool_suggestion(
            &program,
            std::env::consts::OS,
            &crate::command_not_found::SuggestionContext {
                is_wsl: env.transport == crate::environments::Transport::Wsl,
                distro: env.distro.clone(),
            },
        );
        self.last_missing_command = Some(program);
        suggestion
    }

    fn summary(&self) -> TabSummary {
        TabSummary {
            id: self.id.clone(),
            label: self.title.clone().unwrap_or_else(|| self.label.clone()),
            env_id: self.env_id.clone(),
        }
    }
}

#[derive(Default)]
struct Registry {
    /// En orden de creación: el frontend pinta las pestañas en este orden y el
    /// cierre de la activa pasa a la primera que quede.
    tabs: Vec<Tab>,
    active_tab_id: Option<String>,
    counter: u64,
}

impl Registry {
    /// Los números van seguidos y no se reutilizan: hasta el último, existieron.
    fn was_opened(&self, tab_id: &str) -> bool {
        tab_id
            .strip_prefix("tab-")
            .and_then(|number| number.parse::<u64>().ok())
            .is_some_and(|number| (1..=self.counter).contains(&number))
    }

    fn find(&self, tab_id: &str) -> Option<&Tab> {
        self.tabs.iter().find(|tab| tab.id == tab_id)
    }

    fn find_mut(&mut self, tab_id: &str) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|tab| tab.id == tab_id)
    }
}

pub struct TabManager {
    registry: Mutex<Registry>,
    viewport: Mutex<Viewport>,
    viewport_saver: ViewportSaver,
    /// `pty-data` puede llegar desde el lector del PTY al mismo tiempo que una
    /// impresión explícita del banner. `AppHandle::emit` no ofrece
    /// un orden total entre hilos y xterm puede procesar el segundo bloque
    /// antes de terminar el primero, dejando etiquetas y valores intercalados.
    /// Una única compuerta mantiene el orden de bytes/eventos que ve cada
    /// pestaña (también durante `mark_ready`, cuando se vacía la cola inicial).
    outbound_lock: Mutex<()>,
    /// Emisor opcional para avisar al xterm de los resizes que nacen en un
    /// panel. Los comandos escritos por el usuario ya pasan por el frontend;
    /// las acciones de Biblioteca/Proyectos llegan directamente aquí.
    app_handle: Mutex<Option<AppHandle>>,
    /// El propio gestor, para escribir desde otro hilo la cola de una pestaña
    /// recién abierta cuando su shell ya se ha callado (ver
    /// [`flush_pending_commands`](Self::flush_pending_commands)). Vacío en los
    /// tests de unidad, que no lo envuelven en un `Arc`.
    self_ref: Mutex<std::sync::Weak<TabManager>>,
}

impl TabManager {
    pub fn new(viewport: Viewport) -> TabManager {
        TabManager {
            registry: Mutex::new(Registry::default()),
            viewport: Mutex::new(viewport),
            viewport_saver: ViewportSaver::default(),
            outbound_lock: Mutex::new(()),
            app_handle: Mutex::new(None),
            self_ref: Mutex::new(std::sync::Weak::new()),
        }
    }

    /// Conecta el emisor de eventos una vez que Tauri ha creado el estado.
    /// Mantenerlo opcional conserva los tests unitarios del gestor sin una
    /// ventana real.
    pub fn attach_app(self: &Arc<Self>, app: &AppHandle) {
        *self.app_handle.lock() = Some(app.clone());
        *self.self_ref.lock() = Arc::downgrade(self);
    }

    pub fn viewport(&self) -> Viewport {
        *self.viewport.lock()
    }

    pub fn list(&self) -> TabList {
        let registry = self.registry.lock();
        TabList {
            tabs: registry.tabs.iter().map(Tab::summary).collect(),
            active_tab_id: registry.active_tab_id.clone(),
        }
    }

    pub fn active_tab_id(&self) -> Option<String> {
        self.registry.lock().active_tab_id.clone()
    }

    /// Directorio de la pestaña en uso: una pestaña nueva se abre donde estaba
    /// el usuario, no en su carpeta personal.
    pub fn active_cwd(&self) -> Option<PathBuf> {
        let registry = self.registry.lock();
        let active = registry.active_tab_id.as_deref()?;
        let tab = registry.find(active)?;
        // Una pestaña nueva abierta desde una NSudo no hereda la carpeta de
        // la sesión elevada, sino la de antes de elevarse.
        if tab_is_elevated(tab) {
            return tab.cwd_before_elevated.clone();
        }
        tab.cwd.clone()
    }

    /// Carpeta en la que debe empezar `next` al sustituir la shell de una
    /// pestaña. Salir de NSudo devuelve la de antes de entrar; entrar o
    /// seguir en NSudo usa la actual.
    pub fn cwd_for_switch(&self, tab_id: &str, next: &Environment) -> Option<PathBuf> {
        let registry = self.registry.lock();
        let tab = registry.find(tab_id)?;
        if tab_is_elevated(tab) && !is_nsudo_env(&next.id) {
            return tab.cwd_before_elevated.clone();
        }
        tab.cwd.clone()
    }

    pub fn activate(&self, tab_id: &str) {
        let mut registry = self.registry.lock();
        if registry.find(tab_id).is_some() {
            registry.active_tab_id = Some(tab_id.to_string());
        }
    }

    pub fn exists(&self, tab_id: &str) -> bool {
        self.registry.lock().find(tab_id).is_some()
    }

    /// Si esta pestaña se abrió alguna vez, aunque ya esté cerrada.
    pub fn was_opened(&self, tab_id: &str) -> bool {
        self.registry.lock().was_opened(tab_id)
    }

    /// El entorno con el que corre una pestaña ahora mismo.
    pub fn environment_of(&self, tab_id: &str) -> Option<Environment> {
        self.registry.lock().find(tab_id)?.env.clone()
    }

    pub fn cwd_of(&self, tab_id: &str) -> Option<PathBuf> {
        self.registry.lock().find(tab_id)?.cwd.clone()
    }

    pub fn has_session(&self, tab_id: &str) -> bool {
        self.registry
            .lock()
            .find(tab_id)
            .map(|tab| tab.session.is_some())
            .unwrap_or(false)
    }

    /// La carpeta que el panel «Aquí» escanea para esta pestaña. Si el usuario
    /// no ha elegido ninguna a mano, sigue al directorio de la shell.
    pub fn here_dir(&self, tab_id: &str) -> Option<String> {
        let mut registry = self.registry.lock();
        let tab = registry.find_mut(tab_id)?;
        let current_cwd = tab
            .cwd
            .as_ref()
            .map(|cwd| cwd.to_string_lossy().to_string());
        // Si el prompt reveló un cwd nuevo desde la última búsqueda, se usa ese
        // directorio en vez de conservar una selección anterior obsoleta.
        if !tab.here_manual && current_cwd.is_some() && current_cwd != tab.here_scripts_dir {
            tab.here_scripts_dir = current_cwd.clone();
        }
        tab.here_scripts_dir.clone().or(current_cwd)
    }

    pub fn set_here_dir(&self, tab_id: &str, dir: &str, manual: bool) {
        let mut registry = self.registry.lock();
        if let Some(tab) = registry.find_mut(tab_id) {
            tab.here_scripts_dir = Some(dir.to_string());
            tab.here_manual = manual;
        }
    }

    /// La carpeta que el explorador lateral enseña. Sin una elegida, la de la
    /// shell.
    pub fn explorer_dir(&self, tab_id: &str) -> Option<String> {
        let registry = self.registry.lock();
        let tab = registry.find(tab_id)?;
        tab.explorer_dir.clone().or_else(|| {
            tab.cwd
                .as_ref()
                .map(|cwd| cwd.to_string_lossy().to_string())
        })
    }

    pub fn set_explorer_dir(&self, tab_id: &str, dir: &str) {
        let mut registry = self.registry.lock();
        if let Some(tab) = registry.find_mut(tab_id) {
            tab.explorer_dir = Some(dir.to_string());
        }
    }

    pub fn is_empty(&self) -> bool {
        self.registry.lock().tabs.is_empty()
    }

    /// El frontend ya creó el xterm de esta pestaña: se le entrega todo lo que
    /// el pty haya escrito mientras tanto (inicialización + primer prompt).
    pub fn mark_ready(&self, app: &AppHandle, tab_id: &str) {
        let _outbound = self.outbound_lock.lock();
        let (pending_banner, pending, generation) = {
            let mut registry = self.registry.lock();
            let Some(tab) = registry.find_mut(tab_id) else {
                return;
            };
            tab.ready = true;
            // Los transportes sin script de inicialización no tienen dónde
            // anteponer el banner. Emitirlo antes de vaciar la cola garantiza
            // que un prompt temprano nunca quede por encima del fastfetch.
            let banner = take_pending_banner(tab);
            (banner, std::mem::take(&mut tab.pending), tab.generation)
        };
        if let Some(text) = pending_banner.filter(|text| !text.is_empty()) {
            Outbound::Data(text).emit(app, tab_id);
        }
        for message in pending {
            message.emit(app, tab_id);
        }
        self.respond_startup_cursor_query(tab_id, generation);
        self.flush_pending_commands(tab_id);
    }

    /// Entrega una salida suponiendo que `outbound_lock` ya está tomado.
    /// Mantener la misma compuerta durante la construcción y emisión evita que
    /// dos hilos (resize + PTY) escriban bloques de salida en orden inverso.
    fn send_locked(&self, app: &AppHandle, tab_id: &str, message: Outbound) {
        {
            let mut registry = self.registry.lock();
            let Some(tab) = registry.find_mut(tab_id) else {
                return;
            };
            if !tab.ready {
                tab.pending.push_back(message);
                if tab.pending.len() > MAX_PENDING_OUTPUT {
                    tab.pending.pop_front();
                }
                return;
            }
        }
        message.emit(app, tab_id);
    }

    fn send(&self, app: &AppHandle, tab_id: &str, message: Outbound) {
        let _outbound = self.outbound_lock.lock();
        self.send_locked(app, tab_id, message);
    }

    /// Limpia el xterm antes de reemplazar un entorno. Debe emitirse antes de
    /// arrancar la nueva PTY: shells rápidas pueden imprimir su prompt antes de
    /// que llegue `env-changed`, mezclándolo con el historial anterior.
    pub fn clear_view(&self, app: &AppHandle, tab_id: &str) {
        let _outbound = self.outbound_lock.lock();
        self.send_locked(app, tab_id, Outbound::Clear { new_session: true });
        // La PTY nueva nace con PSEUDOCONSOLE_INHERIT_CURSOR y el backend le
        // responde que el cursor está en 1;1 (`STARTUP_CURSOR_REPORT`). El
        // clear no mueve el cursor de xterm: si quedaba abajo, la shell nueva
        // pintaba su prompt al final y ConPTY colocaba el eco de la primera
        // orden (`ESC[fila;colH`) arriba, separado del prompt.
        self.send_locked(
            app,
            tab_id,
            Outbound::Data(CLEAR_VIEW_CURSOR_HOME.to_string()),
        );
    }

    // ---- Ciclo de vida ----

    /// Crea una pestaña y solicita su pty sin bloquear a quien llama. Si la
    /// shell no puede arrancar, la pestaña queda creada y recibe el diagnóstico
    /// visible desde el hilo de conexión, igual que en la versión Electron.
    pub fn create_tab(
        self: &Arc<Self>,
        app: &AppHandle,
        env: &Environment,
        initial_cwd: Option<&Path>,
    ) -> TabSummary {
        self.create_tab_with_panes(app, env, initial_cwd, 1)
    }

    /// Igual que `create_tab`, pero permite que una pestaña que nace dentro
    /// de una rejilla genere desde el primer byte el banner compacto. Así no
    /// hay una ventana intermedia en la que el xterm nuevo pinte el formato
    /// completo y luego solo se redimensionen las casillas antiguas.
    pub fn create_tab_with_panes(
        self: &Arc<Self>,
        app: &AppHandle,
        env: &Environment,
        initial_cwd: Option<&Path>,
        pane_count: usize,
    ) -> TabSummary {
        self.open_tab(app, env, initial_cwd, pane_count, false)
    }

    /// La pestaña de la cola de instalaciones: nace reservada, y por eso con
    /// las marcas de orden aunque estén quitadas en Ajustes.
    pub fn create_queue_tab(self: &Arc<Self>, app: &AppHandle, env: &Environment) -> TabSummary {
        self.open_tab(app, env, None, 1, true)
    }

    fn open_tab(
        self: &Arc<Self>,
        app: &AppHandle,
        env: &Environment,
        initial_cwd: Option<&Path>,
        pane_count: usize,
        reserved: bool,
    ) -> TabSummary {
        let stored_viewport = self.viewport();
        // La shell puede recibir el primer comando antes de que WebView2
        // termine de publicar su primer `fit()`. Nacer con una PTY corta y
        // ensancharla después hace que cmd marque las continuaciones como
        // filas ya envueltas; mantener una reserva inicial estable evita ese
        // reflow irrecuperable.
        let initial_viewport = Viewport {
            cols: stored_viewport.cols.max(MIN_INTERACTIVE_COLS),
            rows: e2e_birth_rows().unwrap_or(stored_viewport.rows).max(1),
        };
        let pane_count = pane_count.max(1);
        let tab_id = {
            let mut registry = self.registry.lock();
            registry.counter += 1;
            let id = format!("tab-{}", registry.counter);
            let mut tab = Tab::pending(id.clone(), env, initial_viewport, pane_count);
            tab.reserved = reserved;
            // Se abre detrás de la activa y nadie la mide hasta que se mira: sin
            // esto su shell no arrancaba y la cola se quedaba esperando.
            tab.viewport_confirmed = reserved;
            // Si la ventana se cierra antes de que nazca la shell, la pestaña
            // vuelve igual a su carpeta.
            tab.cwd = initial_cwd.map(Path::to_path_buf);
            registry.tabs.push(tab);
            registry.active_tab_id = Some(id.clone());
            id
        };

        self.spawn_pty(app, &tab_id, env, initial_cwd);
        let summary = self
            .registry
            .lock()
            .find(&tab_id)
            .map(Tab::summary)
            .unwrap_or(TabSummary {
                id: tab_id.clone(),
                label: env.label.clone(),
                env_id: Some(env.id.clone()),
            });
        log_info!(
            "Pestaña creada",
            serde_json::json!({ "tabId": summary.id, "envId": env.id })
        );
        summary
    }

    /// El nombre pedido desde fuera para una pestaña (`wterminal open
    /// --title`). Vacío lo quita.
    pub fn set_title(&self, tab_id: &str, title: Option<&str>) {
        if let Some(tab) = self.registry.lock().find_mut(tab_id) {
            tab.title = title
                .map(str::trim)
                .filter(|title| !title.is_empty())
                .map(str::to_string);
        }
    }

    /// Una consola que el sistema le traspasa a WTerminal
    /// (`terminal/handoff.rs`): una pestaña nueva cuya sesión son las
    /// tuberías de esa consola, sin shell de WTerminal detrás (ni alias, ni
    /// banner, ni script de inicio). Usa el ancho exacto, como un programa a
    /// pantalla completa.
    pub fn create_adopted_tab(
        self: &Arc<Self>,
        app: &AppHandle,
        console: crate::terminal::handoff::AdoptedConsole,
        title: &str,
        cwd: Option<PathBuf>,
    ) -> anyhow::Result<TabSummary> {
        let env = crate::terminal::handoff::adopted_environment(title);
        let viewport = self.viewport();
        let tab_id = {
            let mut registry = self.registry.lock();
            registry.counter += 1;
            let id = format!("tab-{}", registry.counter);
            let mut tab = Tab::pending(id.clone(), &env, viewport, 1);
            tab.generation = 1;
            tab.exact_width = true;
            tab.env = Some(env.clone());
            tab.cwd = cwd;
            tab.title = Some(title.to_string());
            registry.tabs.push(tab);
            registry.active_tab_id = Some(id.clone());
            id
        };
        let manager = Arc::clone(self);
        let app_for_data = app.clone();
        let tab_for_data = tab_id.clone();
        let exit_manager = Arc::clone(self);
        let app_for_exit = app.clone();
        let tab_for_exit = tab_id.clone();
        let started = Instant::now();
        let session = pty::adopt(
            console,
            viewport,
            move |event| manager.on_pty_event(&app_for_data, &tab_for_data, 1, event),
            move |code| {
                exit_manager.on_pty_exit(&app_for_exit, &tab_for_exit, 1, code, started.elapsed())
            },
        );
        let session = match session {
            Ok(session) => session,
            Err(error) => {
                let mut registry = self.registry.lock();
                registry.tabs.retain(|tab| tab.id != tab_id);
                if registry.active_tab_id.as_deref() == Some(tab_id.as_str()) {
                    registry.active_tab_id = registry.tabs.first().map(|tab| tab.id.clone());
                }
                return Err(error);
            }
        };
        let process_id = session.process_id();
        let summary = {
            let mut registry = self.registry.lock();
            let Some(tab) = registry.find_mut(&tab_id) else {
                session.kill();
                anyhow::bail!("la pestaña se cerró mientras se adoptaba la consola");
            };
            tab.session = Some(Arc::new(session));
            tab.summary()
        };
        self.respond_startup_cursor_query(&tab_id, 1);
        log_info!(
            "Consola traspasada adoptada en una pestaña",
            serde_json::json!({ "tabId": tab_id, "title": title, "clientPid": process_id })
        );
        Ok(summary)
    }

    /// Arranca (o reemplaza) el pty de una pestaña sin bloquear el IPC.
    ///
    /// `portable-pty` puede quedarse desplanificado durante varios segundos
    /// cuando el escritorio está bajo carga. Esperar aquí hacía que
    /// `tabs_create` no devolviera la pestaña y dejaba al frontend mostrando
    /// un error aunque el resto de la ventana siguiera viva.
    pub fn spawn_pty(
        self: &Arc<Self>,
        app: &AppHandle,
        tab_id: &str,
        env: &Environment,
        initial_cwd: Option<&Path>,
    ) -> bool {
        let startup_started_at = Instant::now();
        let generation = {
            let mut registry = self.registry.lock();
            let Some(tab) = registry.find_mut(tab_id) else {
                return false;
            };
            tab.generation += 1;
            // La sesión anterior se mata antes de nacer la nueva.
            if let Some(previous) = tab.session.take() {
                previous.kill();
            }
            // También se aplica al cambiar de entorno: la shell nueva puede
            // escribir su prompt antes de que termine de cargarse el script
            // de inicialización, y esa salida debe descartarse hasta el
            // marcador de limpieza.
            tab.initializing = waits_for_initial_clear(env);
            tab.startup_cursor_row = (!backend_paints_banner(env)).then_some(1);
            tab.startup_cursor_query_pending = false;
            tab.startup_attributes_query_pending = false;
            tab.startup_probes_open = true;
            tab.startup_probes_opened_at = Instant::now();
            tab.startup_started_at = Some(startup_started_at);
            tab.pending_init_command = None;
            tab.init_command_in_flight = false;
            tab.initial_banner_pending = false;
            tab.pending_commands.clear();
            tab.generation
        };

        // Invalidar la generación antes de limpiar la vista es esencial. Si se
        // emitía el clear desde `env_switch` y solo después se incrementaba la
        // generación, el lector de la shell anterior todavía podía entregar un
        // último bloque entre ambos pasos y dejarlo delante del fastfetch nuevo.
        // La primera creación no necesita limpiar nada: el xterm aún está vacío
        // y su salida inicial se retiene hasta el handshake.
        if generation > 1 {
            self.clear_view(app, tab_id);
        }

        let spawn_dir = spawn_cwd::resolve_spawn_cwd(initial_cwd, env, &paths::home_cwd());
        let (viewport, spawn_exact_width) = {
            let mut registry = self.registry.lock();
            match registry.find_mut(tab_id) {
                Some(tab) => {
                    // Solo una IA (o Python en Windows) hereda el ancho exacto
                    // de la anterior: una shell que sustituye a una IA a
                    // pantalla completa vuelve a la reserva. Si naciera con el
                    // ancho estrecho, al ensancharla después su prompt quedaba
                    // descolocado.
                    tab.exact_width = tab.exact_width && keeps_exact_width(&env.id);
                    tab.viewport = Viewport {
                        cols: interactive_cols(tab.viewport.cols, tab.exact_width),
                        rows: tab.viewport.rows,
                    };
                    (tab.viewport, tab.exact_width)
                }
                None => (self.viewport(), false),
            }
        };

        let manager = Arc::clone(self);
        let app_for_data = app.clone();
        let tab_for_data = tab_id.to_string();
        let tab_for_spawn_log = tab_id.to_string();
        let env_for_spawn_log = env.id.clone();

        let exit_manager = Arc::clone(self);
        let app_for_exit = app.clone();
        let tab_for_exit = tab_id.to_string();
        let exe = env.exe.clone();
        let (args, powershell_bootstrap) =
            crate::terminal::powershell::prepare_spawn_args(env.kind, &env.args);
        let cwd = spawn_dir.clone();
        log_info!(
            "Preparando pty",
            serde_json::json!({
                "tabId": tab_id,
                "envId": env.id,
                "exe": exe,
                "args": args,
                "powershellBootstrap": powershell_bootstrap,
                "cwd": cwd.to_string_lossy(),
                "sideloadedConpty": crate::pty::sideloaded_conpty().map(|path| path.to_string_lossy().to_string()),
            })
        );
        // La guía de WTerminal para la IA de esta pestaña, al abrir su sesión
        // (`agentTabGuide`, 14-11). Después del log: es larga y no aporta.
        let mut args = args;
        // NSudo no hereda la carpeta del proceso que lo lanza: sin esto, la
        // shell elevada empezaba en la suya y no donde estaba el usuario.
        if is_nsudo_env(&env.id) {
            insert_nsudo_current_directory(&mut args, &spawn_dir);
        }
        // El proceso de WSL sigue en la carpeta de Windows, pero la pestaña
        // está en la de la distro.
        let in_distro = spawn_cwd::insert_wsl_folder(&mut args, initial_cwd, env);
        let spawn_dir = initial_cwd
            .filter(|_| in_distro)
            .map_or(spawn_dir, Path::to_path_buf);
        args.extend(crate::environments::agent_guide::tab_args(&env.id));
        // La clave guardada de una IA (Grok, Codex…), si la hay: se pasa como
        // su variable de entorno. No se registra en el log.
        let mut extra_env = crate::environments::ai_keys::spawn_env(&env.id);
        // Una IA puede manejar WTerminal con `wterminal --ctl` (14-11): la
        // dirección, la llave y su pestaña, solo para las IA.
        if env.id.starts_with("ai:") {
            extra_env.extend(crate::app::agent_control::spawn_env(Some(tab_id)));
        }
        let (spawn_tx, spawn_rx) = std::sync::mpsc::sync_channel(1);
        let spawn_thread = std::thread::Builder::new()
            .name(format!("pty-spawn-{tab_id}"))
            .spawn(move || {
                let spawn_started_at = Instant::now();
                let result = pty::spawn(
                    SpawnConfig {
                        exe: &exe,
                        args: &args,
                        cwd: &cwd,
                        viewport,
                        // Una IA o Python que hereda el ancho exacto agrupa su
                        // salida desde el primer byte (`PtySession::set_coalesce`).
                        coalesce: spawn_exact_width,
                        extra_env: &extra_env,
                    },
                    move |event| {
                        manager.on_pty_event(&app_for_data, &tab_for_data, generation, event)
                    },
                    move |code| {
                        exit_manager.on_pty_exit(
                            &app_for_exit,
                            &tab_for_exit,
                            generation,
                            code,
                            startup_started_at.elapsed(),
                        );
                    },
                );
                let spawn_duration_ms = spawn_started_at.elapsed().as_millis();
                match &result {
                    Ok(session) => log_info!(
                        "PTY creado",
                        serde_json::json!({
                            "tabId": tab_for_spawn_log,
                            "envId": env_for_spawn_log,
                            "processId": session.process_id(),
                            "durationMs": spawn_duration_ms,
                        })
                    ),
                    Err(error) => log_warn!(
                        "Falló la creación del PTY",
                        serde_json::json!({
                            "tabId": tab_for_spawn_log,
                            "envId": env_for_spawn_log,
                            "durationMs": spawn_duration_ms,
                            "error": error.to_string(),
                        })
                    ),
                }
                let _ = spawn_tx.send(result);
            });

        let manager = Arc::clone(self);
        let app_for_attach = app.clone();
        let tab_for_attach = tab_id.to_string();
        let env_for_attach = env.clone();
        let spawn_dir_for_attach = spawn_dir.clone();
        let attach_thread = std::thread::Builder::new()
            .name(format!("pty-attach-{tab_id}"))
            .spawn(move || {
                let session = match spawn_thread {
                    Err(error) => Err(anyhow::anyhow!("no se pudo crear el hilo PTY: {error}")),
                    Ok(_) => match spawn_rx.recv_timeout(PTY_SPAWN_TIMEOUT) {
                        Ok(result) => result,
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                            log_warn!(
                                "El PTY sigue sin responder al límite de arranque",
                                serde_json::json!({
                                    "tabId": tab_for_attach,
                                    "envId": env_for_attach.id,
                                    "timeoutMs": PTY_SPAWN_TIMEOUT.as_millis(),
                                })
                            );
                            // La pestaña ya se devolvió al frontend, así que
                            // este límite solo evita dejar una sesión huérfana:
                            // nunca bloquea la creación de la pestaña. Si el
                            // hilo acaba entregando un PTY tarde, se destruye.
                            let _ = std::thread::Builder::new()
                                .name(format!("pty-timeout-cleanup-{tab_for_attach}"))
                                .spawn(move || {
                                    if let Ok(Ok(late)) = spawn_rx.recv() {
                                        late.kill();
                                    }
                                });
                            Err(anyhow::anyhow!(
                                "la creación del PTY superó el límite de {} segundos",
                                PTY_SPAWN_TIMEOUT.as_secs()
                            ))
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Err(
                            anyhow::anyhow!("el hilo de creación del PTY terminó sin resultado"),
                        ),
                    },
                };
                manager.finish_spawn_result(
                    &app_for_attach,
                    &tab_for_attach,
                    &env_for_attach,
                    &spawn_dir_for_attach,
                    generation,
                    session,
                );
            });

        if let Err(error) = attach_thread {
            log_warn!(
                "No se pudo crear el hilo de conexión del pty",
                serde_json::json!({
                    "tabId": tab_id,
                    "envId": env.id,
                    "error": error.to_string(),
                })
            );
            self.finish_spawn_result(
                app,
                tab_id,
                env,
                &spawn_dir,
                generation,
                Err(anyhow::anyhow!(
                    "no se pudo crear el hilo de conexión del PTY: {error}"
                )),
            );
            return false;
        }

        // La pestaña ya existe y el frontend puede montar xterm mientras el
        // hilo anterior termina. `finish_spawn_result` entregará la salida
        // retenida o el diagnóstico de error en cuanto tenga el resultado.
        true
    }

    fn finish_spawn_result(
        &self,
        app: &AppHandle,
        tab_id: &str,
        env: &Environment,
        spawn_dir: &Path,
        generation: u64,
        session: anyhow::Result<PtySession>,
    ) -> bool {
        let powershell_bootstrap =
            crate::terminal::powershell::prepare_spawn_args(env.kind, &env.args).1;
        match session {
            Ok(session) => {
                // Un REPL no deja procesos suyos al cerrarse (`kill_tree`).
                if env.repl || env.kind == crate::environments::ShellKind::Repl {
                    session.kill_whole_tree_on_close();
                }
                let mut registry = self.registry.lock();
                let Some(tab) = registry.find_mut(tab_id) else {
                    // La pestaña se cerró mientras arrancaba la shell.
                    session.kill();
                    return false;
                };
                if tab.generation != generation {
                    session.kill();
                    return false;
                }
                tab.session = Some(Arc::new(session));
                // Al entrar en NSudo se guarda la carpeta de la shell normal;
                // al salir se olvida (la nueva ya empezó en ella).
                if is_nsudo_env(&env.id) {
                    if !tab_is_elevated(tab) {
                        tab.cwd_before_elevated =
                            Some(tab.cwd.clone().unwrap_or_else(|| spawn_dir.to_path_buf()));
                    }
                } else {
                    tab.cwd_before_elevated = None;
                }
                tab.env_id = Some(env.id.clone());
                tab.env = Some(env.clone());
                tab.label = env.label.clone();
                tab.cwd = Some(spawn_dir.to_path_buf());
                tab.last_clear_marker = None;
                tab.output_buffer.clear();
                tab.cwd_buffer.clear();
                tab.semantic_zones.reset();
                tab.last_missing_command = None;
                let viewport = tab.viewport;
                let exact_width = tab.exact_width;
                let pane_count = tab.pane_count.max(1);
                let new_session = tab.session.clone();
                drop(registry);
                // Una IA pudo recibir su ancho exacto mientras arrancaba (el
                // aviso del frontend llegó a la sesión anterior): se aplica
                // ahora a la nueva. Con el mismo tamaño ConPTY no hace nada.
                // La agrupación de la salida sigue al mismo modo.
                if let Some(session) = new_session {
                    session.set_coalesce(exact_width);
                    if exact_width {
                        let _ = session.resize(viewport);
                    }
                }
                self.respond_startup_cursor_query(tab_id, generation);
                if backend_paints_banner(env) {
                    let tabs = self.self_ref.lock().clone();
                    let (app, tab_id) = (app.clone(), tab_id.to_string());
                    std::thread::spawn(move || {
                        std::thread::sleep(STARTUP_BANNER_LIMIT);
                        if let Some(tabs) = tabs.upgrade() {
                            tabs.finish_startup_banner(&app, &tab_id, generation);
                        }
                    });
                }

                log_info!(
                    "pty spawneado",
                    serde_json::json!({
                        "tabId": tab_id,
                        "envId": env.id,
                        "label": env.label,
                        "exe": env.exe,
                        "generation": generation,
                        "cwd": spawn_dir.to_string_lossy(),
                    })
                );

                // Los alias, la ayuda y los datos de `sysinfo` van en archivos
                // que la shell carga con una línea corta. El banner inicial se
                // imprime una sola vez dentro de esa inicialización; para los
                // transportes sin archivos lo entrega el backend por PTY.
                let t = crate::i18n::Translator::new(&active_language());
                let is_repl = env.repl || env.kind == crate::environments::ShellKind::Repl;
                let aliases_started = Instant::now();
                // Un REPL no carga aliases ni archivos de sesión. Evitar el
                // escaneo de la Biblioteca aquí hace que Python/Ruby/Node
                // puedan mostrar su prompt sin esperar a la detección de
                // scripts del resto de la aplicación.
                let aliases = if is_repl {
                    Vec::new()
                } else {
                    script_aliases_for(env)
                };
                let aliases_ms = aliases_started.elapsed().as_millis();
                // La fachada devuelve siempre None fuera de Windows. Así el
                // alias NSudo no puede filtrarse a builds Linux ni siquiera si
                // existe un ejecutable con ese nombre en PATH.
                let nsudo_path = crate::platform::nsudo_path();
                let banner_started = Instant::now();
                let banner = if is_repl {
                    String::new()
                } else {
                    crate::system_info::build_banner(
                        &env.label,
                        crate::identity::current().name,
                        viewport.cols,
                        viewport.rows,
                        pane_count,
                        &t,
                    )
                };
                let build_banner_ms = banner_started.elapsed().as_millis();
                // Los REPL tienen una línea de entrada propia; su prompt no
                // puede compartir scrollback con una inyección de fastfetch.
                // La capa de archivos también lo filtra, pero mantenerlo aquí
                // evita marcar la pestaña como pendiente de banner durante la
                // carrera entre el primer prompt y el resize del xterm.
                // Incluso si el primer viewport es demasiado bajo y el banner
                // sale vacío, hay que crear su archivo y dejar que el script
                // lo lea después del primer resize real. En ese momento
                // `refresh_initial_banner_files` ya habrá escrito el texto
                // completo y la inicialización no perderá el fastfetch.
                let show_banner = crate::preferences::current().show_system_banner && !is_repl;
                let session_files_started = Instant::now();
                let session_files = crate::session_files::write_session_files(
                    &crate::session_files::SessionRequest {
                        tab_id,
                        env,
                        script_aliases: &aliases,
                        app_name: crate::identity::current().name,
                        nsudo_path: nsudo_path.as_deref(),
                        windows_manager: windows_package_manager(),
                        manager_label: windows_package_manager()
                            .and_then(crate::package_aliases::windows_manager_by_id)
                            .map(|manager| manager.label),
                        show_banner,
                        // El ancho de la pestaña, para que el marco no salga
                        // más ancho que la casilla donde se va a leer.
                        banner: &banner,
                        // El banner se imprime una sola vez como salida normal
                        // de la shell. Los cambios posteriores solo ocurren
                        // por una orden explícita del usuario.
                        initial_banner: true,
                        clear_reprint_banner: crate::preferences::current().clear_reprint_banner,
                        command_marks: crate::preferences::current().terminal_command_marks
                            || self.is_reserved(tab_id),
                    },
                    &t,
                );
                // Guardar el texto de presentación (incluidos el salto inicial
                // y la nota del entorno) permite que `sysinfo` y los metadatos
                // conozcan sus filas físicas cuando la casilla se estrecha.
                let banner_text = session_files.banner_text.clone();
                let banner_rows = if banner_text.is_empty() {
                    0
                } else {
                    banner_visual_rows(&banner_text, viewport.cols)
                };
                log_info!(
                    "Banner inicial preparado",
                    serde_json::json!({
                        "tabId": tab_id,
                        "envId": env.id,
                        "cols": viewport.cols,
                        "rows": viewport.rows,
                        "bannerRows": banner_rows,
                        "visible": show_banner,
                        "buildBannerMs": build_banner_ms,
                        "aliasesMs": aliases_ms,
                        "bannerDataReady": crate::system_info::banner_data_ready(),
                        "sessionFilesMs": session_files_started.elapsed().as_millis(),
                        "durationMs": banner_started.elapsed().as_millis(),
                    })
                );
                // Solo E2E: retrasa el final de la preparación para reproducir
                // de forma determinista que el primer `pty_resize` del
                // frontend llegue antes (`E2E_NEW_TAB_ECHO_FORCED_RACE`).
                if let Some(delay) = e2e_banner_delay() {
                    std::thread::sleep(delay);
                }
                // La preparación corre en segundo plano con el viewport con el
                // que nació la pestaña (heredado de la ventana). Si mientras
                // tanto el frontend ya midió la casilla real con `pty_resize`,
                // esa medida manda: sobrescribirla liberaba la shell y
                // redimensionaba ConPTY a la rejilla heredada (26 filas frente
                // a las 4 de xterm), el banner desplazaba solo a xterm y el eco
                // de la primera orden salía despegado al crecer la casilla.
                let (release_transport_startup, viewport) = if let Some(tab) =
                    self.registry.lock().find_mut(tab_id)
                {
                    tab.banner_rows = banner_rows;
                    tab.banner_text = banner_text.clone();
                    let viewport = effective_startup_viewport(tab, viewport);
                    let too_late = backend_paints_banner(env) && tab.startup_cursor_row.is_some();
                    let initial_banner_pending = session_files.init_command.is_none()
                        && !banner_text.is_empty()
                        && !too_late;
                    tab.initializing =
                        session_files.init_command.is_some() || initial_banner_pending;
                    tab.initial_banner_pending = initial_banner_pending;
                    if !initial_banner_pending {
                        // Cabecera apagada: no hay nada que esperar.
                        tab.startup_cursor_row.get_or_insert(1);
                    }
                    (should_release_transport_startup(tab), viewport)
                } else {
                    (false, viewport)
                };

                self.respond_startup_cursor_query(tab_id, generation);

                match session_files.init_command {
                    Some(command) => {
                        // El script se prepara en segundo plano y puede
                        // terminar después del primer `resize` del frontend.
                        // En ese caso no habrá otro cambio de geometría que
                        // consuma `pending_init_command`, dejando la PTY en
                        // blanco indefinidamente. Guardarlo y liberar siempre
                        // con el último viewport conocido cierra esa carrera;
                        // `resize` conserva además el orden de salida hasta que
                        // xterm confirme que está montado.
                        // Sin geometría confirmada por el frontend se retiene:
                        // su primer `pty_resize` lo liberará con las filas
                        // reales del xterm.
                        let release_viewport = {
                            let mut registry = self.registry.lock();
                            let Some(tab) = registry.find_mut(tab_id) else {
                                return false;
                            };
                            tab.pending_init_command = Some(command);
                            tab.viewport_confirmed.then_some(tab.viewport)
                        };
                        if let Some(viewport) = release_viewport {
                            self.resize(app, tab_id, viewport.cols, viewport.rows);
                        }
                    }
                    None => {
                        // Docker/ADB/Wine no pueden cargar el archivo temporal
                        // del host. Su banner se entrega como salida PTY en el
                        // primer resize real, cuando xterm ya tiene sus
                        // dimensiones definitivas. Si el xterm ya estaba
                        // montado al cambiar de entorno, sus medidas actuales
                        // también son definitivas: reutilizarlas aquí evita
                        // retener para siempre el prompt de ADB cuando el
                        // tamaño no cambia y no llega otro evento resize.
                        if release_transport_startup {
                            self.resize(app, tab_id, viewport.cols, viewport.rows);
                            log_info!(
                                "Inicio de transporte liberado con el viewport existente",
                                serde_json::json!({
                                    "tabId": tab_id,
                                    "envId": env.id,
                                    "cols": viewport.cols,
                                    "rows": viewport.rows,
                                })
                            );
                        }
                        if powershell_bootstrap {
                            // El envoltorio de PowerShell espera una primera
                            // línea incluso si no se pudo generar el script de
                            // sesión. Dejar pasar la salida ya permite que el
                            // prompt quede encolado detrás del banner cuando
                            // el frontend aún no está listo.
                            if let Some(tab) = self.registry.lock().find_mut(tab_id) {
                                tab.initializing = false;
                            }
                            if !self.write(tab_id, "\r") {
                                log_warn!(
                                    "No se pudo liberar el prompt de PowerShell sin inicializador",
                                    serde_json::json!({ "tabId": tab_id })
                                );
                            }
                        }
                        // Los REPL no reciben banner: su prompt es una línea
                        // de entrada viva.
                    }
                }
                true
            }
            Err(error) => {
                // Invalida también los callbacks de una creación que haya
                // terminado tarde después del timeout.
                if let Some(tab) = self.registry.lock().find_mut(tab_id) {
                    if tab.generation == generation {
                        tab.generation += 1;
                    }
                }
                log_warn!(
                    "No se pudo spawnear el pty",
                    serde_json::json!({
                        "tabId": tab_id,
                        "envId": env.id,
                        "exe": env.exe,
                        "error": error.to_string(),
                    })
                );
                self.send(
                    app,
                    tab_id,
                    Outbound::Data(format!(
                        "\r\n\x1b[31m[No se pudo iniciar {}: {}]\x1b[0m\r\n",
                        env.label, error
                    )),
                );
                false
            }
        }
    }

    /// Ofrece instalar un programa que hace falta en una pestaña sin esperar a
    /// que la shell diga que no lo encuentra: cada una lo dice a su manera y en
    /// el idioma de Windows.
    pub fn suggest_missing(&self, app: &AppHandle, tab_id: &str, program: &str) {
        let suggestion = {
            let mut registry = self.registry.lock();
            registry
                .find_mut(tab_id)
                .and_then(|tab| tab.missing_suggestion(program))
        };
        emit_missing_suggestion(app, tab_id, suggestion);
    }

    /// Lee la salida al vuelo para dos cosas que no se pueden preguntar al
    /// sistema: dónde está la shell (se reconoce su prompt) y si acaba de
    /// quejarse de un comando que no existe.
    fn inspect_output(&self, app: &AppHandle, tab_id: &str, data: &str) {
        let (suggestion, cwd_changed, semantic_events) = {
            let mut registry = self.registry.lock();
            let Some(tab) = registry.find_mut(tab_id) else {
                return;
            };
            let Some(env) = tab.env.clone() else {
                return;
            };

            tab.output_buffer.push_str(data);
            trim_to_last_chars(&mut tab.output_buffer, OUTPUT_BUFFER_CHARS);
            tab.cwd_buffer.push_str(data);
            trim_to_last_chars(&mut tab.cwd_buffer, CWD_BUFFER_CHARS);
            let semantic_events = tab.semantic_zones.push(data);

            let previous = tab
                .cwd
                .as_ref()
                .map(|cwd| cwd.to_string_lossy().to_string());
            let cwd_changed = if let Some(next) = crate::current_dir::detect_current_directory(
                &tab.cwd_buffer,
                &env,
                previous.as_deref(),
            ) {
                if previous.as_deref() != Some(next.as_str()) {
                    tab.cwd = Some(PathBuf::from(&next));
                    Some(next)
                } else {
                    None
                }
            } else {
                None
            };

            let missing = crate::command_not_found::detect_missing_command(&tab.output_buffer);
            let suggestion = missing.and_then(|missing| tab.missing_suggestion(&missing));
            (suggestion, cwd_changed, semantic_events)
        };

        if let Some(cwd) = cwd_changed {
            log_info!(
                "Directorio de terminal actualizado",
                serde_json::json!({ "tabId": tab_id, "cwd": cwd })
            );
            let _ = app.emit(
                "terminal-cwd-changed",
                serde_json::json!({ "tabId": tab_id, "cwd": cwd }),
            );
            crate::terminal::saved_tabs::save(|id| self.saved_tab(id));
        }

        for event in semantic_events {
            let _ = app.emit(
                "terminal-semantic-zone",
                SemanticZoneEvent {
                    tab_id: tab_id.to_string(),
                    kind: event.kind.as_str().to_string(),
                    payload: event.payload,
                },
            );
        }

        emit_missing_suggestion(app, tab_id, suggestion);
    }

    fn is_current(&self, tab_id: &str, generation: u64) -> bool {
        self.registry
            .lock()
            .find(tab_id)
            .map(|tab| tab.generation == generation)
            .unwrap_or(false)
    }

    /// Una distro WSL marcada «sin comprobar» (su sonda caducó con la VM en
    /// frío) cuya pestaña acaba de producir salida sí responde: se descarta la
    /// caché de WSL y se vuelve a detectar en segundo plano para que el
    /// selector deje de marcarla. Como mucho una vez cada 30 s.
    fn heal_unverified_wsl(&self, app: &AppHandle, tab_id: &str) {
        let unverified = self
            .registry
            .lock()
            .find(tab_id)
            .and_then(|tab| tab.env.clone())
            .is_some_and(|env| is_unverified_wsl(&env));
        if !unverified {
            return;
        }
        static LAST_HEAL: once_cell::sync::Lazy<Mutex<Option<Instant>>> =
            once_cell::sync::Lazy::new(|| Mutex::new(None));
        {
            let mut last = LAST_HEAL.lock();
            if last.is_some_and(|at| at.elapsed() < Duration::from_secs(30)) {
                return;
            }
            *last = Some(Instant::now());
        }
        log_info!(
            "La distro WSL marcada sin comprobar responde; se vuelve a detectar",
            serde_json::json!({ "tabId": tab_id })
        );
        let app = app.clone();
        let _ = std::thread::Builder::new()
            .name("wsl-heal".into())
            .spawn(move || {
                crate::wsl_env::reset_cache();
                if let Some(state) = app.try_state::<Arc<crate::state::AppState>>() {
                    let inventory = state.refresh_environments();
                    let _ = app.emit("envs-updated", inventory);
                }
            });
    }

    fn on_pty_event(&self, app: &AppHandle, tab_id: &str, generation: u64, event: PtyEvent) {
        if !self.is_current(tab_id, generation) {
            return;
        }
        match event {
            PtyEvent::Data(mut data) => {
                if !data.is_empty() {
                    let startup_cursor_query = {
                        let mut registry = self.registry.lock();
                        let Some(tab) = registry.find_mut(tab_id) else {
                            return;
                        };
                        take_startup_probes(tab, &mut data)
                    };
                    if startup_cursor_query {
                        self.respond_startup_cursor_query(tab_id, generation);
                    }
                    if data.is_empty() {
                        return;
                    }
                    // Las shells interactivas suelen pintar un prompt nada
                    // más nacer, antes de que la app pueda cargar sus alias
                    // y ejecutar la limpieza inicial. Esa salida ya no forma
                    // parte de la sesión visible: si la enviamos, el prompt
                    // antiguo puede quedarse entre las secciones del banner
                    // cuando llega el repintado.
                    let (initializing, first_output) = {
                        let mut registry = self.registry.lock();
                        let Some(tab) = registry.find_mut(tab_id) else {
                            return;
                        };
                        if tab.initializing {
                            (true, None)
                        } else {
                            // Solo se mide el primer bloque que ya puede
                            // verse. En shells con inicializador, cualquier
                            // prompt previo se descarta hasta `PtyEvent::Clear`.
                            (
                                false,
                                tab.startup_started_at
                                    .take()
                                    .map(|started| started.elapsed()),
                            )
                        }
                    };
                    if initializing {
                        let mut registry = self.registry.lock();
                        if let Some(tab) = registry.find_mut(tab_id) {
                            tab.startup_output.push_str(&data);
                            trim_to_last_chars(&mut tab.startup_output, OUTPUT_BUFFER_CHARS);
                        }
                        // Las sondas de arranque ya se han respondido arriba.
                        // El resto de esta salida es provisional: incluye el
                        // prompt y cualquier fastfetch que el usuario tenga
                        // en config.fish/.bashrc. No debe llegar a xterm antes
                        // del marcador, porque el clear posterior ocurre como
                        // un evento separado y puede dejar ese bloque visible
                        // delante del banner de LTerminal.
                        return;
                    }
                    if let Some(elapsed) = first_output {
                        log_info!(
                            "Primer output de shell",
                            serde_json::json!({
                                "tabId": tab_id,
                                "generation": generation,
                                "durationMs": elapsed.as_millis() as u64,
                            })
                        );
                        self.heal_unverified_wsl(app, tab_id);
                    }
                    self.inspect_output(app, tab_id, &data);
                    self.send(app, tab_id, Outbound::Data(data));
                }
            }
            PtyEvent::Clear(marker) => {
                let (marker_elapsed, pending_banner, startup_trace) = {
                    let mut registry = self.registry.lock();
                    let Some(tab) = registry.find_mut(tab_id) else {
                        return;
                    };
                    // Una reemisión del mismo título no es una limpieza nueva.
                    // Sin esto, cada proceso hijo que restaura el título de la
                    // consola al terminar borraba la salida que acababa de dejar.
                    if !marker.is_empty() && tab.last_clear_marker.as_deref() == Some(&marker) {
                        return;
                    }
                    tab.last_clear_marker = Some(marker);
                    // Este es el marcador del script inicial. A partir de aquí
                    // el siguiente Data pertenece ya a la shell inicializada.
                    let was_initializing = tab.initializing;
                    // xterm nunca ve esta salida: si ConPTY no terminó en la
                    // fila que xterm supone, el primer eco cae fuera de sitio.
                    let startup_trace = was_initializing.then(|| {
                        // Si la salida se recortó, falta el borrado inicial
                        // y la fila calculada no es fiable para corregir.
                        let complete = tab.startup_output.chars().count() < OUTPUT_BUFFER_CHARS;
                        let mut tail = tab.startup_output.clone();
                        trim_to_last_chars(&mut tail, 400);
                        (startup_cursor_hint(&tab.startup_output), complete, tail)
                    });
                    tab.initializing = false;
                    tab.init_command_in_flight = false;
                    tab.startup_output.clear();
                    tab.startup_cursor_query_pending = false;
                    tab.startup_attributes_query_pending = false;
                    let elapsed = tab
                        .startup_started_at
                        .as_ref()
                        .map(|started| started.elapsed());
                    // En una pestaña creada en segundo plano el primer
                    // `resize` puede llegar mucho después de que termine el
                    // inicializador. Emitir aquí el banner ya calculado lo
                    // deja en la cola antes del prompt, sin esperar a que el
                    // usuario active la pestaña y escriba encima.
                    let banner = (was_initializing || tab.initial_banner_pending)
                        .then(|| {
                            tab.initial_banner_pending = false;
                            tab.banner_text.clone()
                        })
                        .filter(|text| !text.is_empty());
                    (elapsed, banner, startup_trace)
                };
                let mut alignment = None;
                if let Some(((row, col), complete, tail)) = startup_trace {
                    // xterm sigue en la fila 0 tras el clear y solo recibe el
                    // banner sustituto: debe acabar en la misma fila que la
                    // shell dejó en ConPTY o el primer eco saldrá despegado.
                    let expected_row = pending_banner
                        .as_deref()
                        .map_or(0, |text| text.matches('\n').count() as u32);
                    if complete {
                        alignment = startup_alignment(row, col, expected_row);
                    }
                    let details = serde_json::json!({
                        "tabId": tab_id,
                        "generation": generation,
                        "cursorRow": row,
                        "cursorCol": col,
                        "expectedRow": expected_row,
                        "corrected": alignment.is_some(),
                        "tail": format!("{tail:?}"),
                    });
                    if row == expected_row {
                        log_debug!("Salida de arranque descartada antes del marcador", details);
                    } else {
                        // Se corrige para el usuario, pero sigue siendo un
                        // aviso: algo del inicializador imprimió tras el
                        // banner y el E2E (`assertCurrentLog`) lo exige limpio.
                        log_warn!(
                            "Desalineación entre ConPTY y xterm tras el arranque",
                            details
                        );
                    }
                }
                if let Some(elapsed) = marker_elapsed {
                    log_info!(
                        "Marcador de inicializacion recibido",
                        serde_json::json!({
                            "tabId": tab_id,
                            "generation": generation,
                            "durationMs": elapsed.as_millis() as u64,
                        })
                    );
                }
                // El marcador se emite antes del clear nativo: se elimina la
                // pantalla anterior antes de que ConPTY pinte el prompt.
                self.send(app, tab_id, Outbound::Clear { new_session: false });
                let banner = pending_banner.filter(|text| !text.is_empty());
                let had_banner = banner.is_some();
                let text = banner.unwrap_or_default() + alignment.as_deref().unwrap_or_default();
                if !text.is_empty() {
                    self.send(app, tab_id, Outbound::Data(text));
                }
                if had_banner {
                    log_debug!(
                        "Banner inicial emitido tras el marcador de inicialización",
                        serde_json::json!({ "tabId": tab_id, "generation": generation })
                    );
                }
                self.flush_pending_commands(tab_id);
            }
        }
    }

    /// Responde a la sonda inicial sin mandarla al xterm. Si el callback de
    /// lectura ganó la carrera a `spawn_pty`, la marca queda pendiente y esta
    /// misma función se vuelve a llamar después de guardar la sesión.
    fn respond_startup_cursor_query(&self, tab_id: &str, generation: u64) {
        let (session, cursor, attributes, row) = {
            let registry = self.registry.lock();
            let Some(tab) = registry.find(tab_id) else {
                return;
            };
            // Sin exigir `initializing`: en un REPL la pregunta se guarda en
            // la ventana de sondas y se contesta igual. Las marcas se borran
            // al cambiar de generación.
            if tab.generation != generation
                || (!tab.startup_cursor_query_pending && !tab.startup_attributes_query_pending)
            {
                return;
            }
            let Some(row) = tab.startup_cursor_row else {
                return;
            };
            (
                tab.session.clone(),
                tab.startup_cursor_query_pending,
                tab.startup_attributes_query_pending,
                row,
            )
        };
        let Some(session) = session else {
            return;
        };
        let mut report = String::new();
        if cursor {
            report.push_str(&startup_cursor_report(row));
        }
        if attributes {
            report.push_str(STARTUP_ATTRIBUTES_REPORT);
        }
        if session.write(&report).is_err() {
            return;
        }
        if let Some(tab) = self.registry.lock().find_mut(tab_id) {
            if tab.generation == generation {
                if cursor {
                    tab.startup_cursor_query_pending = false;
                }
                if attributes {
                    tab.startup_attributes_query_pending = false;
                }
            }
        }
        log_debug!(
            "Sondas VT iniciales respondidas",
            serde_json::json!({ "tabId": tab_id, "generation": generation })
        );
    }

    fn finish_startup_banner(&self, app: &AppHandle, tab_id: &str, generation: u64) {
        let banner = {
            let mut registry = self.registry.lock();
            let Some(tab) = registry.find_mut(tab_id) else {
                return;
            };
            if tab.generation != generation || tab.startup_cursor_row.is_some() {
                return;
            }
            settle_startup_banner(tab)
        };
        log_warn!(
            "La cabecera no salió a tiempo y la shell arranca sin esperar más",
            serde_json::json!({ "tabId": tab_id, "printed": banner.is_some() })
        );
        if let Some(text) = banner {
            self.send(app, tab_id, Outbound::Data(text));
        }
        self.respond_startup_cursor_query(tab_id, generation);
    }

    fn on_pty_exit(
        self: &Arc<Self>,
        app: &AppHandle,
        tab_id: &str,
        generation: u64,
        code: Option<i32>,
        elapsed: Duration,
    ) {
        if !self.is_current(tab_id, generation) {
            log_debug!(
                "Salida ignorada de un pty reemplazado",
                serde_json::json!({ "tabId": tab_id, "code": code, "generation": generation })
            );
            return;
        }
        let (startup_output, startup_exe, startup_is_nsudo, startup_env, recent_output) = {
            let mut registry = self.registry.lock();
            if let Some(tab) = registry.find_mut(tab_id) {
                let output = std::mem::take(&mut tab.startup_output);
                let executable = tab.env.as_ref().map(|env| env.exe.clone());
                let is_nsudo = tab
                    .env_id
                    .as_deref()
                    .is_some_and(|id| id.starts_with("nsudo:"));
                tab.session = None;
                (
                    output,
                    executable,
                    is_nsudo,
                    tab.env.clone(),
                    // WSL no retiene su salida de arranque: el error de
                    // `wsl.exe` llega a la vista y queda en este búfer.
                    {
                        let mut tail = tab.output_buffer.clone();
                        trim_to_last_chars(&mut tail, 2000);
                        tail
                    },
                )
            } else {
                (String::new(), None, false, None, String::new())
            }
        };
        log_info!(
            "pty finalizado",
            serde_json::json!({
                "tabId": tab_id,
                "code": code,
                "generation": generation,
                "elapsedMs": elapsed.as_millis() as u64,
            })
        );

        // Al cambiar de shell dentro de la misma distro, WSL puede estar
        // apagando aún la instancia de la sesión anterior (con systemd tarda
        // unos segundos) y la nueva se engancha a ese contenedor: a los ~20 s
        // sale con -1 y «Se forzó el cierre de la máquina virtual o del
        // contenedor (Wsl/Service/0x80370107)», o con «Error catastrófico»
        // (Wsl/Service/E_UNEXPECTED). Es transitorio: se reabre la
        // misma sesión una vez, sin cerrar la pestaña.
        if let Some(env) = startup_env.clone().filter(|env| {
            env.transport == crate::environments::Transport::Wsl
                && elapsed < WSL_STARTUP_RETRY_MAX_SESSION
                && (is_transient_wsl_exit(code, &startup_output)
                    || is_transient_wsl_exit(code, &recent_output))
        }) {
            if allow_wsl_startup_retry(tab_id, &env.id) {
                log_warn!(
                    "WSL cerró la sesión mientras arrancaba; se reabre una vez",
                    serde_json::json!({ "tabId": tab_id, "envId": env.id, "code": code })
                );
                let manager = Arc::clone(self);
                let app = app.clone();
                let tab_id = tab_id.to_string();
                let _ = std::thread::Builder::new()
                    .name("wsl-startup-retry".into())
                    .spawn(move || {
                        std::thread::sleep(WSL_STARTUP_RETRY_DELAY);
                        // El usuario puede haber cambiado de entorno o cerrado
                        // la pestaña mientras tanto.
                        if manager.is_current(&tab_id, generation) {
                            let cwd = manager.cwd_of(&tab_id);
                            manager.spawn_pty(&app, &tab_id, &env, cwd.as_deref());
                        }
                    });
                return;
            }
        }

        // Si el lanzador alcanzó a escribir un diagnóstico, conserva la
        // pestaña aunque haya tardado más que el umbral de arranque. Es
        // especialmente importante para NSudo: al iniciar TrustedInstaller
        // puede esperar al servicio y después fallar, pero cerrar la pestaña
        // haría desaparecer precisamente la explicación que necesitamos.
        // Un REPL no retiene su salida de arranque (va directa a la vista), así
        // que «escribió un diagnóstico» no se puede saber por `startup_output`.
        // Si termina con error poco después de abrirse es un arranque fallido:
        // en el E2E, Elm salió con código 1 a los 3,004 s (el límite general
        // era 3 s) y la pestaña se cerró llevándose el mensaje. Dentro de WSL
        // el plazo es el del arranque de WSL: `wsl.exe` se rinde a los ~20 s y
        // la pestaña del REPL desaparecía sin decir por qué.
        let failed_repl_start = startup_env
            .as_ref()
            .is_some_and(|env| failed_program_start(env, elapsed));
        if code.unwrap_or(-1) != 0
            && (elapsed < FAILED_SESSION || !startup_output.trim().is_empty() || failed_repl_start)
        {
            let diagnostic = if !startup_output.trim().is_empty() {
                startup_output.trim_end().to_string()
            } else if startup_is_nsudo {
                format!(
                    "NSudo se detectó en {}, pero no pudo crear la shell TrustedInstaller.\r\nComprueba que el servicio TrustedInstaller está disponible y que NSudo puede ejecutarse con la configuración actual.",
                    startup_exe.as_deref().unwrap_or("la ruta detectada")
                )
            } else if startup_env
                .as_ref()
                .is_some_and(|env| env.id.starts_with("gsudo:"))
            {
                // 21-11: lo normal es que se rechazara el permiso de Windows.
                crate::i18n::Translator::new(&crate::i18n::active_language()).t(
                    "env.gsudoFailed",
                    "gsudo no pudo abrir la shell de administrador. Lo más habitual es que se cancelara el permiso de Windows (UAC): vuelve a elegirla en el selector para intentarlo.",
                )
            } else {
                String::new()
            };
            if !diagnostic.is_empty() {
                self.send(
                    app,
                    tab_id,
                    Outbound::Data(format!(
                        "\r\n\x1b[31m[Diagnóstico del arranque]\x1b[0m\r\n{}\r\n",
                        diagnostic
                    )),
                );
            }
            self.send(app, tab_id, Outbound::Exit(code));
            return;
        }

        // El caso normal: el usuario escribió `exit` (o Ctrl+D). La pestaña se
        // cierra sola, como en cualquier terminal, y con la última se cierra la
        // aplicación.
        let reason = match code {
            Some(code) => format!("la shell terminó con código {code}"),
            None => "la shell terminó por una señal".to_string(),
        };
        self.close_tab(app, tab_id, &reason);
    }

    /// Cierre de una pestaña, tanto si lo pide el usuario con la ✕ como si la
    /// shell termina sola (`exit`, Ctrl+D, o el proceso que se cae). Las dos
    /// cosas dejan lo mismo: una pestaña sin sesión detrás, que no sirve para
    /// nada.
    pub fn close_tab(self: &Arc<Self>, app: &AppHandle, tab_id: &str, reason: &str) {
        // No emitir más salida de esta pestaña después de anunciar su cierre.
        // El lector del PTY puede estar terminando al mismo tiempo que el
        // usuario pulsa la ✕; esta compuerta ordena ambos eventos y evita que
        // un bloque tardío quede pintado durante la transición a otra pestaña.
        let _outbound = self.outbound_lock.lock();
        let (closed, remaining, active_tab_id) = {
            let mut registry = self.registry.lock();
            let Some(index) = registry.tabs.iter().position(|tab| tab.id == tab_id) else {
                return;
            };
            let mut tab = registry.tabs.remove(index);
            if let Some(session) = tab.session.take() {
                session.kill();
            }
            if registry.active_tab_id.as_deref() == Some(tab_id) {
                registry.active_tab_id = registry.tabs.first().map(|tab| tab.id.clone());
            }
            (
                tab.saved(),
                registry.tabs.len(),
                registry.active_tab_id.clone(),
            )
        };
        crate::session_files::remove_for_tab(tab_id);
        log_info!(
            "Pestaña cerrada",
            serde_json::json!({ "tabId": tab_id, "reason": reason })
        );

        if remaining == 0 {
            // Sin pestañas no queda nada útil que mostrar: se cierra la
            // ventana, igual que la mayoría de terminales con pestañas.
            crate::terminal::saved_tabs::forget();
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.close();
            }
            return;
        }

        // El frontend no sabe que la pestaña se cerró hasta que se lo
        // confirmamos (matar el pty no genera por sí solo una señal
        // distinguible de "cierre pedido por el usuario" vs. "el proceso
        // simplemente terminó").
        let _ = app.emit(
            "tab-closed",
            TabClosedEvent {
                tab_id: tab_id.to_string(),
                active_tab_id,
                closed,
            },
        );
    }

    // ---- Entrada y tamaño ----

    fn session_of(&self, tab_id: &str) -> Option<Arc<PtySession>> {
        self.registry.lock().find(tab_id)?.session.clone()
    }

    /// Escribir en un pty cuyo proceso acaba de morir da error. Puede pasar en
    /// carreras normales: el usuario teclea justo cuando la shell sale, o un
    /// panel lanza un comando en una pestaña que se está cerrando. No es un
    /// fallo de la app.
    pub fn write(&self, tab_id: &str, data: &str) -> bool {
        let Some(session) = self.session_of(tab_id) else {
            return false;
        };
        match session.write(data) {
            Ok(()) => true,
            Err(error) => {
                log_warn!(
                    "No se pudo escribir en el pty (proceso terminado)",
                    serde_json::json!({ "tabId": tab_id, "error": error.to_string() })
                );
                false
            }
        }
    }

    /// Escribe un comando completo en nombre de un panel (dependencias,
    /// scripts, proyectos, explorador).
    ///
    /// Las acciones del panel de dependencias terminan en una pausa (`read`,
    /// `pause`) para que su salida se pueda leer. Mientras esa pausa sigue ahí,
    /// la shell no está esperando un comando sino una respuesta: el comando
    /// siguiente se consumía como tal y no llegaba a ejecutarse nunca. Se veía
    /// en la propia terminal, pegado al mensaje: "Pulsa Enter para volver a la
    /// terminal wine cmd /c ver". Un Enter previo cierra la pausa pendiente
    /// antes de escribir nada.
    pub fn write_command(&self, tab_id: &str, command: &str) -> bool {
        if self.is_reserved(tab_id) {
            return false;
        }
        self.write_command_shown(tab_id, command, command)
    }

    /// Como [`write_command`](Self::write_command), con `shown` como la orden
    /// que la pestaña apunta (la de verdad, sin el marco de cabecera y pie).
    ///
    /// La pestaña no ve el Intro de lo que escribe un panel: sin este aviso
    /// (`pty-command-written`) la orden no contaba como orden, y el chat y el
    /// consejero hablaban de la que el usuario tecleó antes (13-11, «epo n»).
    /// Una orden encolada mientras arranca la shell avisa al salir de la cola
    /// (la pestaña la ata al prompt siguiente, que es donde se teclea).
    pub fn write_command_shown(&self, tab_id: &str, command: &str, shown: &str) -> bool {
        let (pending, queued) = {
            let mut registry = self.registry.lock();
            let Some(tab) = registry.find_mut(tab_id) else {
                return false;
            };
            let pending = std::mem::replace(&mut tab.awaiting_pause, false);
            if tab.initializing || tab.flushing_commands {
                let prefix = if pending { "\r" } else { "" };
                tab.pending_commands
                    .push_back((format!("{prefix}{command}\r"), shown.to_string()));
                (pending, true)
            } else {
                (pending, false)
            }
        };
        if queued {
            log_debug!(
                "Comando de panel encolado durante la inicialización de la shell",
                serde_json::json!({ "tabId": tab_id })
            );
            return true;
        }
        self.prepare_command_resize(tab_id, command);
        let prefix = if pending { "\r" } else { "" };
        let data = format!("{prefix}{command}\r");
        self.hold_action_echo(tab_id, &data);
        // Antes de escribir: el aviso llega a la pestaña antes que el eco y
        // que la marca de fin de la orden (mismo canal de eventos, en orden).
        self.emit_command_written(tab_id, shown);
        self.write(tab_id, &data)
    }

    fn emit_command_written(&self, tab_id: &str, shown: &str) {
        if let Some(app) = self.app_handle.lock().clone() {
            let _ = app.emit(
                "pty-command-written",
                serde_json::json!({ "tabId": tab_id, "command": shown.trim() }),
            );
        }
    }

    /// Con `actionCommandsAtOnce`, la pestaña retiene lo que repinta la shell
    /// mientras recibe la orden y lo entrega junto al llegar su Intro (uno por
    /// cada `\r` escrito: el de la pausa anterior y el de la orden). Ver
    /// [`PtySession::hold_echo`]. Encendido de fábrica desde el 15-11; apagado,
    /// nada cambia.
    fn hold_action_echo(&self, tab_id: &str, data: &str) {
        if !crate::preferences::current().action_commands_at_once {
            return;
        }
        if let Some(session) = self.session_of(tab_id) {
            session.hold_echo(ACTION_ECHO_HOLD_MAX, data);
        }
    }

    /// Amplía la ConPTY antes de que una acción de panel entre en la shell.
    ///
    /// El teclado normal reserva columnas en `TerminalPane`, pero los
    /// comandos de Biblioteca, Proyectos y LTools se escriben desde Rust. Si
    /// una cabecera o una barra de progreso supera el panel, cmd recibe la
    /// línea con la anchura corta y la envuelve antes de que xterm pueda
    /// ofrecer el scroll horizontal. El frontend recibe el mismo tamaño para
    /// que ambas rejillas cambien en el mismo ciclo.
    fn prepare_command_resize(&self, tab_id: &str, command: &str) {
        const MAX_COMMAND_COLS: u16 = MAX_TERMINAL_COLS as u16;
        let requested = command
            .split(['\r', '\n'])
            .map(|line| line.chars().count().saturating_add(4))
            .max()
            .unwrap_or(0)
            .min(usize::from(MAX_COMMAND_COLS)) as u16;
        if requested == 0 {
            return;
        }
        let (session, rows, current) = {
            let registry = self.registry.lock();
            let Some(tab) = registry.find(tab_id) else {
                return;
            };
            let Some(session) = tab.session.clone() else {
                return;
            };
            (session, tab.viewport.rows.max(1), tab.viewport.cols)
        };
        if requested <= current {
            return;
        }
        let viewport = Viewport {
            cols: requested,
            rows,
        };
        if session.resize(viewport).is_err() {
            return;
        }
        if let Some(tab) = self.registry.lock().find_mut(tab_id) {
            tab.viewport = viewport;
        }
        if let Some(app) = self.app_handle.lock().clone() {
            let _ = app.emit(
                "pty-command-resize",
                serde_json::json!({
                    "tabId": tab_id,
                    "cols": requested,
                    "rows": rows,
                    "reason": "programmatic-command"
                }),
            );
        }
        // `write_command` se ejecuta desde la biblioteca/proyectos y el
        // evento que ensancha xterm viaja al WebView de forma asíncrona. Si
        // escribimos la orden en el mismo instante, ConPTY ya tiene la nueva
        // anchura pero xterm todavía pinta el eco con la anterior; una orden
        // larga queda partida en filas no marcadas y el reflow posterior no
        // puede recomponerla. Dar un frame nativo al WebView antes del write
        // hace que ambas rejillas entren en la misma transición.
        std::thread::sleep(Duration::from_millis(32));
    }

    /// Libera los comandos de panel que llegaron mientras la shell ejecutaba
    /// su inicializador. Se llama justo después de emitir el marcador de
    /// limpieza/banner; `write` conserva el orden de la cola y evita que el
    /// primer script se pierda en la transición de entorno.
    ///
    /// Con `actionCommandsAtOnce` no se escriben aquí, sino desde otro hilo
    /// cuando la shell se calla: justo tras el marcador aún está pintando su
    /// prompt, y ese salto de línea soltaba la retención del eco antes de
    /// tiempo; además PSReadLine, que aún no leía, repintaba la orden tecla a
    /// tecla. Un `.ps1` de la Biblioteca lanzado desde cmd abre una pestaña
    /// de PowerShell y se veía escribir letra a letra (14-11).
    fn flush_pending_commands(&self, tab_id: &str) {
        let deferred = crate::preferences::current().action_commands_at_once;
        let manager = self.self_ref.lock().upgrade();
        let commands = {
            let mut registry = self.registry.lock();
            let Some(tab) = registry.find_mut(tab_id) else {
                return;
            };
            if tab.initializing || tab.flushing_commands || tab.pending_commands.is_empty() {
                return;
            }
            if deferred && manager.is_some() {
                tab.flushing_commands = true;
                Vec::new()
            } else {
                tab.pending_commands.drain(..).collect::<Vec<_>>()
            }
        };
        if let (true, Some(manager)) = (deferred, manager) {
            let tab = tab_id.to_string();
            let spawned = std::thread::Builder::new()
                .name(format!("pty-queue-{tab_id}"))
                .spawn(move || manager.flush_when_quiet(&tab));
            if spawned.is_err() {
                // Sin hilo, como siempre: ahora mismo y en orden.
                if let Some(tab) = self.registry.lock().find_mut(tab_id) {
                    tab.flushing_commands = false;
                }
                self.flush_pending_commands_now(tab_id);
            }
            return;
        }
        for (command, shown) in commands {
            if !self.write_queued_command(tab_id, &command, &shown) {
                break;
            }
        }
    }

    /// Vacía la cola ahora mismo, en orden.
    fn flush_pending_commands_now(&self, tab_id: &str) {
        let commands = match self.registry.lock().find_mut(tab_id) {
            Some(tab) => tab.pending_commands.drain(..).collect::<Vec<_>>(),
            None => return,
        };
        for (command, shown) in commands {
            if !self.write_queued_command(tab_id, &command, &shown) {
                break;
            }
        }
    }

    /// Espera a que la shell recién abierta deje de escribir (su prompt ya
    /// está pintado y lee teclas) y entonces escribe la cola, una a una. Lo
    /// que llegue mientras se pone detrás (`flushing_commands`).
    fn flush_when_quiet(&self, tab_id: &str) {
        if let Some(session) = self.session_of(tab_id) {
            session.wait_output_quiet(QUEUED_COMMAND_QUIET, QUEUED_COMMAND_QUIET_MAX);
        }
        loop {
            let next = {
                let mut registry = self.registry.lock();
                let Some(tab) = registry.find_mut(tab_id) else {
                    return;
                };
                let next = tab.pending_commands.pop_front();
                if next.is_none() {
                    tab.flushing_commands = false;
                }
                next
            };
            let Some((command, shown)) = next else {
                return;
            };
            if !self.write_queued_command(tab_id, &command, &shown) {
                if let Some(tab) = self.registry.lock().find_mut(tab_id) {
                    tab.flushing_commands = false;
                    tab.pending_commands.clear();
                }
                return;
            }
        }
    }

    fn write_queued_command(&self, tab_id: &str, command: &str, shown: &str) -> bool {
        self.prepare_command_resize(tab_id, command);
        self.hold_action_echo(tab_id, command);
        self.emit_command_written(tab_id, shown);
        if self.write(tab_id, command) {
            return true;
        }
        log_warn!(
            "No se pudo liberar un comando de panel encolado",
            serde_json::json!({ "tabId": tab_id })
        );
        false
    }

    /// Marca (o desmarca) que la pestaña se ha quedado esperando el Enter de
    /// una pausa.
    pub fn set_awaiting_pause(&self, tab_id: &str, awaiting: bool) {
        if let Some(tab) = self.registry.lock().find_mut(tab_id) {
            tab.awaiting_pause = awaiting;
        }
    }

    /// Deja la pestaña solo para la cola de instalaciones, o la devuelve.
    /// Corta lo que corre en la pestaña y deja viva su shell.
    pub fn kill_running(&self, tab_id: &str) {
        let shell = self
            .registry
            .lock()
            .find(tab_id)
            .and_then(|tab| tab.session.as_ref()?.process_id());
        if let Some(shell) = shell {
            crate::process::kill_descendants(shell);
        }
    }

    pub fn reserve(&self, tab_id: &str, reserved: bool) {
        if let Some(tab) = self.registry.lock().find_mut(tab_id) {
            tab.reserved = reserved;
        }
    }

    pub fn is_reserved(&self, tab_id: &str) -> bool {
        self.registry
            .lock()
            .find(tab_id)
            .is_some_and(|tab| tab.reserved)
    }

    pub fn set_running(&self, tab_id: &str, running: bool) {
        if let Some(tab) = self.registry.lock().find_mut(tab_id) {
            tab.running = running;
        }
    }

    /// Si hay una orden en marcha en alguna pestaña.
    pub fn any_running(&self) -> bool {
        self.registry.lock().tabs.iter().any(|tab| tab.running)
    }

    pub fn saved_tab(&self, tab_id: &str) -> Option<crate::terminal::saved_tabs::SavedTab> {
        self.registry.lock().find(tab_id)?.saved()
    }

    /// Si hay una cola de instalaciones en marcha en alguna pestaña.
    pub fn any_reserved(&self) -> bool {
        self.registry.lock().tabs.iter().any(|tab| tab.reserved)
    }

    /// Si `data` puede entrar en la pestaña: en una reservada, solo Ctrl+C y lo
    /// que contesta xterm por su cuenta (posición del cursor, atributos, foco).
    pub fn accepts_input(&self, tab_id: &str, data: &str) -> bool {
        !self.is_reserved(tab_id) || data == "\x03" || is_terminal_reply(data)
    }

    /// El usuario contesta a la pausa por su cuenta la mayoría de las veces: un
    /// Enter suyo la cierra igual que el que escribiría `write_command`.
    pub fn note_user_input(&self, tab_id: &str, data: &str) {
        if data.contains('\r') || data.contains('\n') {
            self.set_awaiting_pause(tab_id, false);
        }
    }

    /// El último tamaño medido por el frontend es con el que nacerán las
    /// sesiones siguientes. Se guarda aunque el pty ya no esté: sigue siendo el
    /// tamaño de la ventana.
    /// `pty_resize`: además de redimensionar, confirma que la geometría ya es
    /// la del xterm que pintará la salida y permite arrancar la shell.
    pub fn resize_from_frontend(
        &self,
        app: &AppHandle,
        tab_id: &str,
        cols: u16,
        rows: u16,
        exact: bool,
    ) {
        if let Some(tab) = self.registry.lock().find_mut(tab_id) {
            tab.viewport_confirmed = true;
            tab.exact_width = exact;
            // A pantalla completa (IA, Python, vim) la salida se agrupa; con
            // la reserva horizontal de una shell, no (`PtySession::set_coalesce`).
            if let Some(session) = &tab.session {
                session.set_coalesce(exact);
            }
        }
        self.resize(app, tab_id, cols, rows);
    }

    pub fn resize(&self, app: &AppHandle, tab_id: &str, cols: u16, rows: u16) {
        // No encoger una PTY interactiva por debajo de la reserva de arranque:
        // xterm puede ocultar esa anchura detrás de su host, pero ConPTY debe
        // conservarla para que una línea que ya está en edición no se vuelva
        // a envolver con una rejilla distinta.
        let exact = self
            .registry
            .lock()
            .find_mut(tab_id)
            .is_some_and(|tab| tab.exact_width);
        let viewport = Viewport {
            cols: interactive_cols(cols, exact),
            rows: rows.max(1),
        };
        // Un programa a pantalla completa no cambia la reserva con la que
        // nacen las pestañas nuevas: ese tamaño es solo de esta.
        if !exact {
            *self.viewport.lock() = viewport;
            self.viewport_saver.remember(viewport);
        }

        // Guardar el tamaño por pestaña evita que una casilla redimensionada
        // en último lugar contamine el repintado progresivo de las otras.
        if let Some(tab) = self.registry.lock().find_mut(tab_id) {
            // Un cambio de ancho a media línea cierra algún REPL (PHP): que
            // el registro diga cuándo lo hubo.
            if tab.viewport.cols != viewport.cols {
                log_debug!(
                    "Ancho de la consola cambiado",
                    serde_json::json!({
                        "tabId": tab_id, "from": tab.viewport.cols, "to": viewport.cols
                    })
                );
            }
            tab.viewport = viewport;
        }

        let Some(session) = self.session_of(tab_id) else {
            return;
        };
        if let Err(error) = session.resize(viewport) {
            log_debug!(
                "Resize PTY ignorado durante una transición",
                serde_json::json!({
                    "tabId": tab_id, "cols": cols, "rows": rows, "error": error.to_string()
                })
            );
        }
        // La primera medición del xterm ya representa la casilla real. Solo
        // entonces se libera el inicializador retenido de una pestaña nueva,
        // evitando que una rejilla anterior deje aliases con rutas obsoletas.
        let pending_init = self.registry.lock().find_mut(tab_id).and_then(|tab| {
            tab.pending_init_command.take().map(|command| {
                tab.init_command_in_flight = true;
                (command, tab.pane_count.max(1))
            })
        });
        if let Some(command) = pending_init {
            let (command, pane_count) = command;
            // El archivo se había generado con el viewport persistido, que
            // puede pertenecer a otra rejilla. Regenerarlo aquí mantiene
            // `sysinfo` y el banner inicial sincronizados con la medida que
            // acaba de aportar xterm.
            self.refresh_initial_banner_files(tab_id, cols, rows, pane_count);
            self.write(tab_id, &format!("{command}\r"));
            log_debug!(
                "Inicialización de shell liberada tras medir el panel",
                serde_json::json!({ "tabId": tab_id, "cols": cols, "rows": rows })
            );
            return;
        }

        let pending_banner = {
            let mut registry = self.registry.lock();
            let Some(tab) = registry.find_mut(tab_id) else {
                return;
            };
            if tab.init_command_in_flight {
                None
            } else {
                take_pending_banner(tab).map(|text| (text, tab.generation))
            }
        };
        if let Some((text, generation)) = pending_banner.filter(|(text, _)| !text.is_empty()) {
            self.send(app, tab_id, Outbound::Data(text));
            self.respond_startup_cursor_query(tab_id, generation);
            log_debug!(
                "Banner inicial emitido como salida PTY",
                serde_json::json!({ "tabId": tab_id, "cols": cols, "rows": rows })
            );
        }
        self.flush_pending_commands(tab_id);
    }

    fn refresh_initial_banner_files(&self, tab_id: &str, cols: u16, rows: u16, pane_count: usize) {
        let env = self
            .registry
            .lock()
            .find(tab_id)
            .and_then(|tab| tab.env.clone());
        let Some(env) = env else { return };
        let is_repl = env.repl || env.kind == crate::environments::ShellKind::Repl;
        if is_repl {
            // Dividir la rejilla dispara un resize. No vuelvas a ejecutar las
            // sondas del sistema para un REPL que nunca muestra banner: antes
            // esto daba la impresión de que el intérprete "despertaba" al
            // pulsar un botón y podía dejar salida a medio pintar.
            if let Some(tab) = self.registry.lock().find_mut(tab_id) {
                tab.viewport = Viewport { cols, rows };
                tab.banner_rows = 0;
                tab.banner_text.clear();
            }
            return;
        }
        let t = crate::i18n::Translator::new(&active_language());
        let banner = crate::system_info::build_banner(
            &env.label,
            crate::identity::current().name,
            cols,
            rows,
            pane_count,
            &t,
        );
        let show_banner = crate::preferences::current().show_system_banner;
        let visible = if show_banner {
            banner_with_environment_note(&env, &banner)
        } else {
            String::new()
        };
        crate::session_files::refresh_banner_files(tab_id, env.note.as_deref(), &banner);
        let banner_text = if visible.is_empty() {
            String::new()
        } else {
            format!("\r\n{visible}")
        };
        let banner_rows = if banner_text.is_empty() {
            0
        } else {
            banner_visual_rows(&banner_text, cols)
        };
        if let Some(tab) = self.registry.lock().find_mut(tab_id) {
            tab.viewport = Viewport { cols, rows };
            tab.banner_rows = banner_rows;
            tab.banner_text = banner_text;
        }
        log_debug!(
            "Banner inicial ajustado al primer viewport",
            serde_json::json!({ "tabId": tab_id, "cols": cols, "rows": rows, "paneCount": pane_count })
        );
    }

    /// Regenera los archivos que consumen `sysinfo` después de guardar
    /// preferencias del banner, sin escribir nada en las terminales activas.
    /// Así el siguiente comando refleja el ajuste y no puede intercalarse con
    /// la línea que el usuario esté editando en otra pestaña.
    pub fn refresh_all_banner_files(&self) {
        let targets = {
            let registry = self.registry.lock();
            registry
                .tabs
                .iter()
                .map(|tab| (tab.id.clone(), tab.viewport, tab.pane_count.max(1)))
                .collect::<Vec<_>>()
        };
        for (tab_id, viewport, pane_count) in targets {
            self.refresh_initial_banner_files(&tab_id, viewport.cols, viewport.rows, pane_count);
        }
    }

    /// Regenera la ayuda de todas las pestañas que cargan archivos del host.
    /// Las shells ya tienen el alias apuntando a `help-<tab>.txt`, por lo que
    /// cambiar el idioma no requiere reiniciar el proceso: basta con sustituir
    /// el contenido y sus temas auxiliares.
    pub fn refresh_all_help_files(&self) {
        let targets = {
            let registry = self.registry.lock();
            registry
                .tabs
                .iter()
                .filter_map(|tab| tab.env.clone().map(|env| (tab.id.clone(), env)))
                .collect::<Vec<_>>()
        };
        let Some(dir) = crate::session_files::dir() else {
            return;
        };
        let t = crate::i18n::Translator::new(&active_language());
        for (tab_id, env) in targets {
            if !env.loads_host_files() {
                continue;
            }
            let help_path = dir.join(format!("help-{tab_id}.txt"));
            let aliases = script_aliases_for(&env);
            let nsudo_path = crate::platform::nsudo_path();
            let windows_manager = windows_package_manager();
            let manager_label = windows_manager
                .and_then(crate::package_aliases::windows_manager_by_id)
                .map(|manager| manager.label);
            let help_path_string = help_path.to_string_lossy().to_string();
            let options = crate::alias_profiles::InitOptions {
                nsudo_path: nsudo_path.as_deref(),
                script_aliases: &aliases,
                banner_path: None,
                banner_clear_path: None,
                clear_banner_flag_path: None,
                help_path: Some(&help_path_string),
                transport: env.transport,
                app_name: crate::identity::current().name,
                env_label: &env.label,
                manager_label,
                platform: std::env::consts::OS,
                windows_manager,
                initial_banner: false,
                assist_lines: &[],
                command_marks: false,
            };
            if let Some(script) = crate::alias_profiles::build_init_script(env.kind, &t, &options) {
                crate::session_files::write_help_files(&tab_id, &help_path, env.kind, &script);
            }
        }
    }

    /// Genera el banner para las dimensiones actuales. El texto se imprime
    /// dentro del mismo scrollback de xterm que el resto de la shell.
    pub fn banner_for_viewport(
        &self,
        tab_id: &str,
        cols: u16,
        rows: u16,
        pane_count: usize,
    ) -> Option<String> {
        let env = self
            .registry
            .lock()
            .find(tab_id)
            .and_then(|tab| tab.env.clone())?;
        // No se debe intercalar un fastfetch con la línea de entrada de un
        // intérprete interactivo: al volver de `:banner` el prompt del REPL
        // seguiría en mitad del texto. Las shells sí conservan el banner.
        if env.repl || env.kind == crate::environments::ShellKind::Repl {
            return None;
        }
        let t = crate::i18n::Translator::new(&active_language());
        let banner = crate::system_info::build_banner(
            &env.label,
            crate::identity::current().name,
            cols,
            rows,
            pane_count.max(1),
            &t,
        );
        let show_banner = crate::preferences::current().show_system_banner;
        Some(if show_banner {
            banner_with_environment_note(&env, &banner)
        } else {
            String::new()
        })
    }

    pub fn print_banner(&self, app: &AppHandle, tab_id: &str) -> bool {
        let (viewport, pane_count) = {
            let registry = self.registry.lock();
            let Some(tab) = registry.find(tab_id) else {
                return false;
            };
            (tab.viewport, tab.pane_count.max(1))
        };
        let Some(banner) =
            self.banner_for_viewport(tab_id, viewport.cols, viewport.rows, pane_count)
        else {
            return false;
        };
        crate::session_files::refresh_banner_files(tab_id, None, &banner);
        let banner_text = if banner.is_empty() {
            String::new()
        } else {
            format!("\r\n{banner}")
        };
        let banner_rows = if banner_text.is_empty() {
            0
        } else {
            banner_visual_rows(&banner_text, viewport.cols)
        };
        if let Some(tab) = self.registry.lock().find_mut(tab_id) {
            tab.banner_rows = banner_rows;
            tab.banner_text = banner_text;
        }
        if !banner.is_empty() {
            // Una impresión explícita sustituye la vista completa: si solo se
            // escribe el bloque nuevo, las filas del fastfetch anterior o de
            // una acción más larga pueden quedar visibles debajo. El evento
            // Clear también vacía el historial que mantiene la app; volver a
            // HOME coloca el nuevo bloque arriba, independientemente de dónde
            // estuviera el cursor de la shell.
            self.send(app, tab_id, Outbound::Clear { new_session: false });
            self.send(app, tab_id, Outbound::Data(format!("\x1b[H\r\n{banner}")));
        }
        log_debug!(
            "Banner de sistema impreso por solicitud explícita",
            serde_json::json!({
                "tabId": tab_id,
                "cols": viewport.cols,
                "rows": viewport.rows,
                "paneCount": pane_count,
                "bannerRows": banner_rows,
            })
        );
        true
    }

    /// Mata todos los pty al cerrar la app, para no dejar shells huérfanas.
    pub fn shutdown(&self) {
        let mut registry = self.registry.lock();
        for tab in &mut registry.tabs {
            if let Some(session) = tab.session.take() {
                session.kill();
            }
        }
    }
}

/// Guardar el tamaño en cada evento de resize escribiría en disco decenas de
/// veces mientras se arrastra el borde de la ventana. Se retiene el último y se
/// escribe cuando el usuario para.
#[derive(Default)]
struct ViewportSaver {
    pending: Arc<Mutex<Option<Viewport>>>,
    scheduled: Arc<Mutex<bool>>,
}

const VIEWPORT_SAVE_DELAY: Duration = Duration::from_millis(800);

impl ViewportSaver {
    fn remember(&self, viewport: Viewport) {
        *self.pending.lock() = Some(viewport);
        let mut scheduled = self.scheduled.lock();
        if *scheduled {
            return;
        }
        *scheduled = true;
        drop(scheduled);

        let pending = Arc::clone(&self.pending);
        let flag = Arc::clone(&self.scheduled);
        std::thread::Builder::new()
            .name("viewport-saver".into())
            .spawn(move || {
                std::thread::sleep(VIEWPORT_SAVE_DELAY);
                let value = pending.lock().take();
                *flag.lock() = false;
                let Some(viewport) = value else { return };
                let mut patch = serde_json::Map::new();
                patch.insert("viewportCols".into(), viewport.cols.into());
                patch.insert("viewportRows".into(), viewport.rows.into());
                crate::settings::save_settings(&patch);
            })
            .ok();
    }
}

/// Límites del tamaño que acepta el backend, iguales a los de la versión
/// Electron. Un valor fuera de rango se ignora en vez de recortarse: viene de
/// una medición del frontend que ha salido mal.
/// Columnas de la PTY de una pestaña: la reserva mínima de las shells o, con
/// un programa a pantalla completa, justo las pedidas.
fn interactive_cols(cols: u16, exact: bool) -> u16 {
    if exact {
        cols.max(1)
    } else {
        cols.max(MIN_INTERACTIVE_COLS)
    }
}

/// Entornos que, al sustituir a otro con el ancho visible, nacen ya con él:
/// las IA y, en Windows, el REPL de Python (con `pyreadline3` repinta toda la
/// ventana a cada tecla y con 1024 columnas el eco iba a 2-3 letras por
/// segundo). El frontend decide si lo pide (`pythonReplVisibleWidth`,
/// `full-screen-app.ts`); si su aviso de ancho exacto llega antes que el
/// cambio de entorno, aquí no se pierde.
fn keeps_exact_width(env_id: &str) -> bool {
    env_id.starts_with("ai:") || (cfg!(windows) && env_id == "lang:python")
}

/// Shells TrustedInstaller abiertas con NSudo (`environments::detect_windows_shells`).
fn is_nsudo_env(env_id: &str) -> bool {
    env_id.starts_with("nsudo:")
}

/// La pestaña corre ahora mismo una shell NSudo.
fn tab_is_elevated(tab: &Tab) -> bool {
    tab.env
        .as_ref()
        .map(|env| env.id.as_str())
        .or(tab.env_id.as_deref())
        .is_some_and(is_nsudo_env)
        && tab.session.is_some()
}

/// Añade `-CurrentDirectory:<carpeta>` a los argumentos de NSudo, delante de
/// la cuenta (`-U:T`), para que la shell elevada empiece donde estaba el
/// usuario y no en la carpeta propia de NSudo.
fn insert_nsudo_current_directory(args: &mut Vec<String>, dir: &Path) {
    if args
        .iter()
        .any(|arg| arg.to_ascii_lowercase().starts_with("-currentdirectory"))
    {
        return;
    }
    let position = args
        .iter()
        .position(|arg| arg.eq_ignore_ascii_case("-U:T"))
        .unwrap_or(0);
    args.insert(
        position,
        format!("-CurrentDirectory:{}", dir.to_string_lossy()),
    );
}

pub fn valid_viewport(cols: i64, rows: i64) -> Option<Viewport> {
    if (1..=MAX_TERMINAL_COLS).contains(&cols) && (1..=500).contains(&rows) {
        Some(Viewport {
            cols: cols as u16,
            rows: rows as u16,
        })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nsudo_empieza_en_la_carpeta_del_usuario() {
        let mut args: Vec<String> = [
            "-Wait",
            "-UseCurrentConsole",
            "-U:T",
            "-P:E",
            "cmd.exe",
            "/d",
        ]
        .iter()
        .map(|arg| arg.to_string())
        .collect();
        insert_nsudo_current_directory(&mut args, Path::new(r"C:\Mis proyectos"));
        assert_eq!(args[2], r"-CurrentDirectory:C:\Mis proyectos");
        assert_eq!(args[3], "-U:T");
        // A través de gsudo la ruta de NSudo va delante y no estorba.
        let mut through: Vec<String> = [r"C:\NSudoLC.exe", "-Wait", "-U:T", "cmd.exe"]
            .iter()
            .map(|arg| arg.to_string())
            .collect();
        insert_nsudo_current_directory(&mut through, Path::new(r"D:\x"));
        assert_eq!(through[2], r"-CurrentDirectory:D:\x");
        // No se repite.
        insert_nsudo_current_directory(&mut through, Path::new(r"E:\y"));
        assert_eq!(
            through
                .iter()
                .filter(|arg| arg.starts_with("-CurrentDirectory"))
                .count(),
            1
        );
        assert!(is_nsudo_env("nsudo:cmd"));
        assert!(!is_nsudo_env("cmd"));
    }

    #[test]
    fn una_ia_que_falla_conserva_su_pestaña_tarde_lo_que_tarde() {
        let ia = Environment {
            id: "ai:grok".into(),
            repl: true,
            ..Environment::default()
        };
        let repl = Environment {
            id: "lang:elm".into(),
            repl: true,
            ..Environment::default()
        };
        let shell = Environment {
            id: "cmd".into(),
            ..Environment::default()
        };
        // Grok en la build 66: pidió la clave a los 16 s.
        assert!(failed_program_start(&ia, Duration::from_secs(16)));
        assert!(failed_program_start(&ia, Duration::from_secs(3600)));
        // Un REPL sigue con su límite de arranque.
        assert!(failed_program_start(&repl, Duration::from_secs(3)));
        assert!(!failed_program_start(&repl, Duration::from_secs(16)));
        // Una shell no entra aquí (tiene su propio límite, `FAILED_SESSION`).
        assert!(!failed_program_start(&shell, Duration::from_secs(1)));
    }

    #[test]
    fn la_pista_de_cursor_sigue_el_repintado_de_conpty() {
        assert_eq!(startup_cursor_hint(""), (0, 0));
        // cls de cmd: HOME y borrado; después, una línea vacía y el prompt.
        assert_eq!(
            startup_cursor_hint("C:\\>call x\r\n\x1b[H\x1b[2J\x1b]0;WTerminal\x07\r\nC:\\>"),
            (1, 4)
        );
        assert_eq!(startup_cursor_hint("\x1b[3;24Hecho\x1b[?25h"), (2, 27));
        assert_eq!(startup_cursor_hint("abc\x1b[2D\x1b[B"), (1, 1));
    }

    #[test]
    fn un_aviso_tras_el_banner_se_corrige_alineando_xterm_con_conpty() {
        // Salida real de ble.sh al regenerar su caché de tput: el banner
        // (5 filas en este recorte) y una línea más antes del marcador.
        let output = "\x1b[H\x1b[2JWTerminal 1.0.0\r\r\nSistema\r\r\nCPU\r\r\nUptime\r\r\nMemoria\r\r\nble/term.sh: updating tput cache for TERM=xterm-256color... \rble/term.sh: updating tput cache for TERM=xterm-256color... done\r\n";
        let (row, col) = startup_cursor_hint(output);
        assert_eq!((row, col), (6, 0));
        // xterm solo recibe el banner (5 saltos): baja una fila más.
        assert_eq!(startup_alignment(row, col, 5).as_deref(), Some("\r\n"));
        // Alineados: no se añade nada.
        assert_eq!(startup_alignment(5, 0, 5), None);
        // ConPTY por encima (banner más corto de lo esperado): sube.
        assert_eq!(startup_alignment(3, 0, 5).as_deref(), Some("\x1b[2A"));
        // Y si se quedó a mitad de línea, también la columna.
        assert_eq!(
            startup_alignment(7, 4, 5).as_deref(),
            Some("\r\n\r\n\x1b[5G")
        );
    }

    #[test]
    fn pestaña_pendiente_publica_el_entorno_solicitado_antes_del_pty() {
        let env = Environment {
            id: "fish".into(),
            label: "fish".into(),
            ..Environment::default()
        };
        let tab = Tab::pending("tab-1".into(), &env, Viewport::default(), 1);

        assert_eq!(tab.summary().env_id.as_deref(), Some("fish"));
        assert!(tab.env.is_none(), "el entorno ejecutándose espera al PTY");
        assert!(tab.session.is_none(), "el PTY aún no se ha creado");
    }

    /// Build 50: el prompt de `sh` salió encima de la cabecera.
    #[test]
    fn la_posicion_inicial_espera_a_la_cabecera_que_pone_el_backend() {
        let env = Environment {
            id: "wsl:Aislada:sh".into(),
            kind: crate::environments::ShellKind::Sh,
            transport: crate::environments::Transport::Wsl,
            host_files_hidden: true,
            ..Environment::default()
        };
        assert!(backend_paints_banner(&env));
        assert!(!backend_paints_banner(&Environment {
            host_files_hidden: false,
            ..env.clone()
        }));
        assert!(!backend_paints_banner(&Environment {
            repl: true,
            ..env.clone()
        }));

        // Juntas o en dos lecturas, las preguntas las contesta el backend.
        for chunks in [
            vec!["\x1b[1t\x1b[6n\x1b[c"],
            vec!["\x1b[1t", "\x1b[6n\x1b[c"],
        ] {
            let mut tab = Tab::pending(
                "tab-1".into(),
                &env,
                Viewport {
                    cols: 1024,
                    rows: 38,
                },
                1,
            );
            tab.startup_cursor_row = None;
            for chunk in chunks {
                let mut data = chunk.to_string();
                take_startup_probes(&mut tab, &mut data);
                assert_eq!(data, "", "nada de esto llega a xterm");
            }
            assert!(tab.startup_cursor_query_pending && tab.startup_attributes_query_pending);
            assert_eq!(
                tab.startup_cursor_row, None,
                "sin cabecera todavía no se contesta"
            );
            tab.banner_rows = banner_visual_rows("\r\nuno\r\ndos\r\n", 1024);
            note_backend_banner(&mut tab);
            assert_eq!(tab.startup_cursor_row, Some(4), "debajo de la cabecera");
        }

        // Sin medir la casilla a tiempo sale igual; sin hacer, se empieza en la 1.
        let mut late = Tab::pending(
            "tab-3".into(),
            &env,
            Viewport {
                cols: 1024,
                rows: 38,
            },
            4,
        );
        late.startup_cursor_row = None;
        late.initial_banner_pending = true;
        late.banner_text = "cabecera".into();
        late.banner_rows = 3;
        assert_eq!(
            settle_startup_banner(&mut late).as_deref(),
            Some("cabecera")
        );
        assert_eq!(
            (late.startup_cursor_row, late.initial_banner_pending),
            (Some(3), false)
        );
        let mut unmade = Tab::pending("tab-4".into(), &env, Viewport::default(), 1);
        unmade.startup_cursor_row = None;
        assert_eq!(settle_startup_banner(&mut unmade), None);
        assert_eq!(unmade.startup_cursor_row, Some(1));

        // En una casilla más baja que la cabecera, la última fila.
        let mut low = Tab::pending(
            "tab-2".into(),
            &env,
            Viewport {
                cols: 1024,
                rows: 3,
            },
            4,
        );
        low.startup_cursor_row = None;
        low.banner_rows = 7;
        note_backend_banner(&mut low);
        assert_eq!(low.startup_cursor_row, Some(3));
    }

    #[test]
    fn transporte_sin_inicializador_reutiliza_el_viewport_si_la_pestana_ya_esta_lista() {
        let env = Environment {
            id: "adb:test-device".into(),
            label: "ADB test device".into(),
            kind: crate::environments::ShellKind::Android,
            transport: crate::environments::Transport::Android,
            ..Environment::default()
        };
        let mut tab = Tab::pending("tab-adb".into(), &env, Viewport::default(), 1);
        tab.ready = true;
        tab.initializing = true;
        tab.initial_banner_pending = true;
        tab.banner_text = "banner".into();

        assert!(should_release_transport_startup(&tab));

        tab.ready = false;
        assert!(!should_release_transport_startup(&tab));
        tab.ready = true;
        tab.pending_init_command = Some("init".into());
        assert!(!should_release_transport_startup(&tab));
    }

    #[test]
    fn la_medida_del_frontend_no_se_pisa_con_la_geometria_de_nacimiento() {
        // Pestaña nacida con las 26 filas de la ventana sin dividir; el
        // frontend mide 4 en la casilla real antes de que termine la
        // preparación del banner en segundo plano.
        let env = Environment {
            id: "cmd".into(),
            label: "cmd.exe".into(),
            ..Environment::default()
        };
        let birth = Viewport {
            cols: 1024,
            rows: 26,
        };
        let mut tab = Tab::pending("tab-2".into(), &env, birth, 2);
        tab.viewport_confirmed = true;
        tab.viewport = Viewport {
            cols: 1024,
            rows: 4,
        };
        assert_eq!(effective_startup_viewport(&mut tab, birth).rows, 4);
        assert_eq!(tab.viewport.rows, 4, "la medida confirmada se conserva");

        // Sin medida del frontend todavía, se guarda la de nacimiento hasta
        // el primer `pty_resize`.
        let mut sin_medir = Tab::pending("tab-3".into(), &env, Viewport::default(), 3);
        assert_eq!(effective_startup_viewport(&mut sin_medir, birth), birth);
        assert_eq!(sin_medir.viewport, birth);
    }

    #[test]
    fn solo_una_pestana_wsl_sin_comprobar_dispara_la_nueva_deteccion() {
        let wsl = |label: &str| Environment {
            id: "wsl:Ubuntu".into(),
            label: label.into(),
            transport: crate::environments::Transport::Wsl,
            ..Environment::default()
        };
        assert!(is_unverified_wsl(&wsl(
            "WSL: Ubuntu · bash (sin comprobar)"
        )));
        assert!(!is_unverified_wsl(&wsl("WSL: Ubuntu · bash")));
        let native = Environment {
            label: "cmd.exe (sin comprobar)".into(),
            ..Environment::default()
        };
        assert!(!is_unverified_wsl(&native));
        // La primera sonda deja margen para arrancar la VM de WSL en frío.
        assert!(crate::wsl_env::FIRST_PROBE_TIMEOUT >= Duration::from_secs(10));
    }

    #[test]
    fn el_tamano_se_rechaza_fuera_de_rango() {
        assert!(valid_viewport(80, 24).is_some());
        assert!(valid_viewport(1, 1).is_some());
        assert!(valid_viewport(1000, 500).is_some());
        assert!(valid_viewport(MAX_TERMINAL_COLS, 500).is_some());
        assert!(valid_viewport(0, 24).is_none());
        assert!(valid_viewport(80, 0).is_none());
        assert!(valid_viewport(MAX_TERMINAL_COLS + 1, 24).is_none());
        assert!(valid_viewport(80, 501).is_none());
        assert!(valid_viewport(-5, 24).is_none());
    }

    #[test]
    fn un_programa_a_pantalla_completa_recibe_el_ancho_visible() {
        // Una shell conserva la reserva de 1024 columnas…
        assert_eq!(interactive_cols(132, false), MIN_INTERACTIVE_COLS);
        assert_eq!(interactive_cols(2000, false), 2000);
        // …pero Claude Code, Amp o vim dibujan en lo que se ve.
        assert_eq!(interactive_cols(132, true), 132);
        assert_eq!(interactive_cols(0, true), 1);
    }

    #[test]
    fn las_ia_y_python_en_windows_heredan_el_ancho_visible() {
        assert!(keeps_exact_width("ai:claude"));
        assert_eq!(keeps_exact_width("lang:python"), cfg!(windows));
        // Las shells y el resto de REPL vuelven a la reserva.
        for id in [
            "cmd",
            "pwsh",
            "lang:node",
            "lang:ipython",
            "wsl:Ubuntu:lang:python",
        ] {
            assert!(!keeps_exact_width(id), "{id}");
        }
    }

    #[test]
    fn la_sonda_de_cursor_inicial_se_consume_sin_borrar_el_resto() {
        let mut data = format!("{STARTUP_CURSOR_QUERY}C:\\Users\\Admin>");
        assert!(remove_startup_query(&mut data, STARTUP_CURSOR_QUERY));
        assert_eq!(data, "C:\\Users\\Admin>");
        assert_eq!(startup_cursor_report(1), "\x1b[1;1R");
    }

    #[test]
    fn el_clear_de_entorno_deja_el_cursor_donde_la_pty_nueva_cree_que_esta() {
        // CSI fila;col R (informe) y CSI fila;col H (posición) deben nombrar
        // la misma celda; si no, el eco de la primera orden queda despegado.
        let report = startup_cursor_report(1);
        let home = CLEAR_VIEW_CURSOR_HOME.trim_end_matches('H');
        assert_eq!(report.trim_end_matches('R'), home);
    }

    #[test]
    fn una_salida_normal_no_se_confunde_con_la_sonda_de_cursor() {
        let mut data = "salida normal".to_string();
        assert!(!remove_startup_query(&mut data, STARTUP_CURSOR_QUERY));
        assert_eq!(data, "salida normal");
    }

    #[test]
    fn la_sonda_de_atributos_con_parametro_cero_tambien_se_consume() {
        let mut data = format!("{STARTUP_ATTRIBUTES_QUERY_WITH_ZERO}resto");
        let consumed = remove_startup_query(&mut data, STARTUP_ATTRIBUTES_QUERY)
            || remove_startup_query(&mut data, STARTUP_ATTRIBUTES_QUERY_WITH_ZERO);
        assert!(consumed);
        assert_eq!(data, "resto");
    }

    #[test]
    fn un_repl_tambien_consume_las_sondas_de_arranque() {
        // Build 86: en Node la respuesta tardía de xterm llegó como texto.
        let env = Environment {
            id: "lang:node".into(),
            label: "Node.js · REPL".into(),
            repl: true,
            ..Environment::default()
        };
        let mut tab = Tab::pending("tab-node".into(), &env, Viewport::default(), 1);
        assert!(!tab.initializing, "un REPL no espera la limpieza inicial");
        let mut data = format!("{STARTUP_CURSOR_QUERY}{STARTUP_ATTRIBUTES_QUERY}");
        assert!(take_startup_probes(&mut tab, &mut data));
        assert!(data.is_empty());
        assert!(tab.startup_cursor_query_pending && tab.startup_attributes_query_pending);
        assert!(
            !tab.startup_probes_open,
            "tras la de atributos, ConPTY ya no pregunta más"
        );

        // Build 87: lo que pregunte después el propio programa (Gemini CLI
        // antes de dibujar nada) sigue yendo a xterm.
        let mut data = STARTUP_ATTRIBUTES_QUERY.to_string();
        assert!(!take_startup_probes(&mut tab, &mut data));
        assert_eq!(data, STARTUP_ATTRIBUTES_QUERY);

        // Solo la de posición y luego salida: la salida cierra la ventana.
        let mut tab = Tab::pending("tab-node-2".into(), &env, Viewport::default(), 1);
        let mut data = format!("{STARTUP_CURSOR_QUERY}Welcome");
        assert!(take_startup_probes(&mut tab, &mut data));
        assert_eq!(data, "Welcome");
        assert!(!tab.startup_probes_open);

        // Pasado el plazo tampoco se quita nada.
        let mut tab = Tab::pending("tab-node-3".into(), &env, Viewport::default(), 1);
        tab.startup_probes_opened_at = Instant::now() - STARTUP_PROBES_WINDOW;
        let mut data = STARTUP_ATTRIBUTES_QUERY.to_string();
        assert!(!take_startup_probes(&mut tab, &mut data));
        assert_eq!(data, STARTUP_ATTRIBUTES_QUERY);
    }

    #[test]
    fn la_consulta_de_atributos_recibe_la_misma_respuesta_que_xterm() {
        let mut data = format!("{STARTUP_ATTRIBUTES_QUERY}resto");
        assert!(remove_startup_query(&mut data, STARTUP_ATTRIBUTES_QUERY));
        assert_eq!(data, "resto");
        assert_eq!(STARTUP_ATTRIBUTES_REPORT, "\x1b[?1;2c");
    }

    #[test]
    fn los_alias_manuales_se_validan_acotan_y_no_se_duplican() {
        let aliases = manual_aliases_from_text(
            "gs=git status\nmal nombre=echo no\ngs=echo duplicado\nvacio=\nserve=npm run dev",
        );
        assert_eq!(aliases.len(), 2);
        assert_eq!(aliases[0].alias_name, "gs");
        assert_eq!(aliases[0].launch_command, "git status");
        assert_eq!(aliases[1].alias_name, "serve");
    }

    #[test]
    fn la_cola_de_salida_descarta_lo_mas_antiguo() {
        let mut pending: VecDeque<Outbound> = VecDeque::new();
        for index in 0..(MAX_PENDING_OUTPUT + 10) {
            pending.push_back(Outbound::Data(index.to_string()));
            if pending.len() > MAX_PENDING_OUTPUT {
                pending.pop_front();
            }
        }
        assert_eq!(pending.len(), MAX_PENDING_OUTPUT);
        let primero = match pending.front() {
            Some(Outbound::Data(text)) => text.clone(),
            _ => panic!("se esperaba salida de texto"),
        };
        assert_eq!(primero, "10");
    }

    #[test]
    fn una_pestana_nueva_no_esta_lista_hasta_que_lo_diga_el_frontend() {
        let manager = TabManager::new(Viewport::default());
        let mut registry = manager.registry.lock();
        registry.tabs.push(Tab {
            title: None,
            id: "tab-1".into(),
            label: "cmd.exe".into(),
            env_id: Some("cmd".into()),
            env: None,
            cwd: None,
            generation: 0,
            startup_started_at: None,
            session: None,
            ready: false,
            pending: VecDeque::new(),
            last_clear_marker: None,
            output_buffer: String::new(),
            cwd_buffer: String::new(),
            cwd_before_elevated: None,
            last_missing_command: None,
            semantic_zones: SemanticZoneSplitter::new(),
            banner_rows: 0,
            banner_text: String::new(),
            viewport: Viewport::default(),
            pane_count: 1,
            initializing: true,
            startup_output: String::new(),
            startup_cursor_query_pending: false,
            startup_attributes_query_pending: false,
            startup_cursor_row: Some(1),
            startup_probes_open: true,
            startup_probes_opened_at: Instant::now(),
            pending_init_command: None,
            init_command_in_flight: false,
            viewport_confirmed: false,
            exact_width: false,
            initial_banner_pending: false,
            here_scripts_dir: None,
            here_manual: false,
            explorer_dir: None,
            awaiting_pause: false,
            pending_commands: VecDeque::new(),
            flushing_commands: false,
            reserved: false,
            running: false,
        });
        assert!(!registry.find("tab-1").unwrap().ready);
        assert!(registry.find("tab-2").is_none());
    }

    #[test]
    fn una_pestana_ya_cerrada_no_es_una_que_nunca_existio() {
        let manager = TabManager::new(Viewport::default());
        assert!(!manager.was_opened("tab-1"), "aún no se ha abierto ninguna");
        manager.registry.lock().counter = 12;
        assert!(!manager.exists("tab-12"));
        assert!(manager.was_opened("tab-1") && manager.was_opened("tab-12"));
        for unknown in ["tab-13", "tab-0", "tab-", "tab-x", "12", ""] {
            assert!(!manager.was_opened(unknown), "{unknown}");
        }
    }

    #[test]
    fn un_comando_de_panel_se_encola_hasta_que_la_shell_esta_lista() {
        let manager = TabManager::new(Viewport::default());
        let mut registry = manager.registry.lock();
        registry.tabs.push(Tab {
            title: None,
            id: "tab-queue".into(),
            label: "Windows PowerShell".into(),
            env_id: Some("powershell".into()),
            env: None,
            cwd: None,
            generation: 1,
            startup_started_at: None,
            session: None,
            ready: false,
            pending: VecDeque::new(),
            last_clear_marker: None,
            output_buffer: String::new(),
            cwd_buffer: String::new(),
            cwd_before_elevated: None,
            last_missing_command: None,
            semantic_zones: SemanticZoneSplitter::new(),
            banner_rows: 0,
            banner_text: String::new(),
            viewport: Viewport::default(),
            pane_count: 1,
            initializing: true,
            startup_output: String::new(),
            startup_cursor_query_pending: false,
            startup_attributes_query_pending: false,
            startup_cursor_row: Some(1),
            startup_probes_open: true,
            startup_probes_opened_at: Instant::now(),
            pending_init_command: None,
            init_command_in_flight: false,
            viewport_confirmed: false,
            exact_width: false,
            initial_banner_pending: false,
            here_scripts_dir: None,
            here_manual: false,
            explorer_dir: None,
            awaiting_pause: false,
            pending_commands: VecDeque::new(),
            flushing_commands: false,
            reserved: false,
            running: false,
        });
        drop(registry);

        assert!(manager.write_command_shown(
            "tab-queue",
            "marco echo script.ps1",
            "echo script.ps1"
        ));
        {
            let registry = manager.registry.lock();
            let tab = registry.find("tab-queue").expect("pestaña encolada");
            assert_eq!(tab.pending_commands.len(), 1);
            // Lo que se teclea y la orden de verdad, para avisar a la pestaña.
            assert_eq!(
                tab.pending_commands
                    .front()
                    .map(|(data, shown)| (data.as_str(), shown.as_str())),
                Some(("marco echo script.ps1\r", "echo script.ps1"))
            );
        }
        // Mientras otro hilo vacía la cola de una shell recién abierta, lo que
        // escriba un panel se pone detrás en vez de adelantarse.
        {
            let mut registry = manager.registry.lock();
            let tab = registry.find_mut("tab-queue").expect("pestaña encolada");
            tab.initializing = false;
            tab.flushing_commands = true;
        }
        assert!(manager.write_command("tab-queue", "echo segundo"));
        let registry = manager.registry.lock();
        let tab = registry.find("tab-queue").expect("pestaña encolada");
        assert_eq!(tab.pending_commands.len(), 2);
        assert_eq!(
            tab.pending_commands.back().map(|(data, _)| data.as_str()),
            Some("echo segundo\r")
        );
    }

    #[test]
    fn las_filas_del_banner_cuentan_las_continuaciones_por_ancho() {
        let banner = "\x1b[31mCPU\x1b[0m 1234567890\r\nGPU";
        assert_eq!(banner_visual_rows(banner, 20), 2);
        assert_eq!(banner_visual_rows(banner, 8), 3);
    }

    #[test]
    fn un_ancho_desconocido_usa_el_mismo_respaldo_que_el_banner() {
        let banner = "CPU 1234567890\r\nGPU";
        assert_eq!(
            banner_visual_rows(banner, 0),
            banner_visual_rows(banner, 80)
        );
    }

    /// La pestaña de la cola de instalaciones: ni lo tecleado ni las órdenes de
    /// los paneles se cuelan entre un instalador y el siguiente.
    #[test]
    fn en_una_pestana_reservada_solo_entra_ctrl_c_y_lo_que_contesta_xterm() {
        for typed in [
            "a",
            "s\r",
            "\r",
            "\x1b",
            "\x1b[A",
            "\x1bOA",
            "\x1b[200~dir\r\x1b[201~",
            "\x03\x03",
            "ver\x03",
        ] {
            assert!(!is_terminal_reply(typed), "{typed:?}");
        }
        for reply in [
            "\x1b[12;40R",
            "\x1b[?61;4;6c",
            "\x1b[>0;10;1c",
            "\x1b[0n",
            "\x1b[?2026;2$y",
            "\x1b[8;30;120t",
            "\x1b[I",
            "\x1b[O",
            "\x1b]11;rgb:00/00/00\x07",
        ] {
            assert!(is_terminal_reply(reply), "{reply:?}");
        }
    }

    #[test]
    fn el_resumen_solo_expone_lo_que_ve_el_frontend() {
        let tab = Tab {
            title: None,
            id: "tab-3".into(),
            label: "Windows PowerShell".into(),
            env_id: Some("powershell".into()),
            env: None,
            cwd: Some(PathBuf::from("/tmp")),
            generation: 2,
            startup_started_at: None,
            session: None,
            ready: true,
            pending: VecDeque::new(),
            last_clear_marker: None,
            output_buffer: String::new(),
            cwd_buffer: String::new(),
            cwd_before_elevated: None,
            last_missing_command: None,
            semantic_zones: SemanticZoneSplitter::new(),
            banner_rows: 0,
            banner_text: String::new(),
            viewport: Viewport::default(),
            pane_count: 1,
            initializing: false,
            startup_output: String::new(),
            startup_cursor_query_pending: false,
            startup_attributes_query_pending: false,
            startup_cursor_row: Some(1),
            startup_probes_open: true,
            startup_probes_opened_at: Instant::now(),
            pending_init_command: None,
            init_command_in_flight: false,
            viewport_confirmed: false,
            exact_width: false,
            initial_banner_pending: false,
            here_scripts_dir: None,
            here_manual: false,
            explorer_dir: None,
            awaiting_pause: false,
            pending_commands: VecDeque::new(),
            flushing_commands: false,
            reserved: false,
            running: false,
        };
        let value = serde_json::to_value(tab.summary()).unwrap();
        assert_eq!(value["id"], serde_json::json!("tab-3"));
        assert_eq!(value["envId"], serde_json::json!("powershell"));
        assert!(value.get("cwd").is_none());
        assert!(value.get("generation").is_none());
    }
}
