//! Los comandos del panel de entorno y dependencias adicionales.
//!
//! Port de los canales `install:*` de `electron/main.js`. El catálogo en sí
//! está en `install_actions`; aquí se decide qué parte de ese catálogo tiene
//! sentido en ESTE sistema, se traduce en la frontera con el frontend y se
//! escribe el comando elegido en la terminal visible.
//!
//! Ninguna acción se ejecuta por detrás: lo que hace `install_run` es escribir
//! el comando en el pty de una pestaña, exactamente igual que si lo hubiera
//! tecleado el usuario, que lo ve entero antes de que pase nada y puede
//! cancelarlo con Ctrl+C.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::environments::{Environment, ShellKind, Transport};
use crate::i18n::Translator;
use crate::install_actions::{self, DetectionStatus, InstallAction, InstallContext};
use crate::platform::traits::HostPlatform;
use crate::state::AppState;

/// Arch no empaqueta PowerShell: está en el AUR, al que se llega con un
/// asistente externo. Cuál hay instalado decide qué acciones tienen sentido
/// ofrecer (ver `power_shell_actions` en `install_actions`).
fn detect_aur_helper() -> Option<String> {
    if crate::platform::host().is_windows() {
        return None;
    }
    ["paru", "yay"]
        .into_iter()
        .find(|helper| crate::path_env::is_tool_installed(helper))
        .map(str::to_string)
}

/// CrossOver Linux evita añadir su carpeta `bin` al PATH porque contiene sus
/// propias variantes de Wine. Las instalaciones oficiales pueden vivir en
/// `~/cxoffice` o `/opt/cxoffice`, así que la detección debe mirar esos lugares
/// además de los posibles enlaces `crossover`/`cxoffice` del PATH.
fn crossover_is_installed() -> bool {
    if ["crossover", "cxoffice", "cxsetup"]
        .into_iter()
        .any(crate::path_env::is_tool_installed)
    {
        return true;
    }
    let mut candidates = vec![
        Path::new("/opt/cxoffice/bin/crossover").to_path_buf(),
        Path::new("/opt/cxoffice/bin/cxoffice").to_path_buf(),
        Path::new("/opt/cxoffice/bin/cxsetup").to_path_buf(),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        let root = Path::new(&home).join("cxoffice").join("bin");
        candidates.extend([
            root.join("crossover"),
            root.join("cxoffice"),
            root.join("cxsetup"),
        ]);
    }
    candidates.into_iter().any(|path| path.is_file())
}

/// En qué fase está la detección completa del catálogo. La primera vez, con
/// varias distros de WSL, puede tardar minutos, y el panel solo enseñaba un
/// contador: ahora dice qué está comprobando (`install_detection_stage`).
/// Es la clave de traducción de la fase; `None` fuera de una detección.
static DETECTION_STAGE: parking_lot::Mutex<Option<&'static str>> = parking_lot::Mutex::new(None);

fn set_detection_stage(stage: Option<&'static str>) {
    *DETECTION_STAGE.lock() = stage;
}

/// Cambia de fase solo dentro de una detección completa: las mismas sondas
/// sirven también para comprobar una sola herramienta al abrirla.
fn advance_detection_stage(stage: &'static str) {
    let mut current = DETECTION_STAGE.lock();
    if current.is_some() {
        *current = Some(stage);
    }
}

/// La fase de la detección en curso, como clave de traducción.
#[tauri::command]
pub fn install_detection_stage() -> Option<String> {
    DETECTION_STAGE.lock().map(str::to_string)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum DetectionDepth {
    /// Solo información ya disponible y comprobaciones del PATH. No entra en
    /// WSL ni ejecuta gestores de paquetes o cmdlets.
    Fast,
    /// Solo construye la estructura navegable del catálogo. No consulta
    /// comandos ni gestores: el estado se comprueba al abrir cada herramienta.
    Catalog,
    /// Inventario exacto: puede arrancar WSL y ejecutar sondas con timeout.
    Full,
}

/// Contexto del sistema que necesita el catálogo para no ofrecer nada
/// imposible. La primera pintura no vuelve a entrar en WSL: la detección de
/// arranque puede tener su caché bloqueada mientras sondea una distro y
/// `install_list` debe poder responder durante ese trabajo.
fn install_context(pkg_manager: Option<String>, depth: DetectionDepth) -> InstallContext {
    let platform = crate::platform::host().platform_id().to_string();
    // Permisos y raíz de solo lectura: solo lee archivos, no lanza procesos.
    let linux = if platform == "linux" {
        crate::packages::system_profile::detect_local(crate::path_env::is_tool_installed)
    } else {
        Default::default()
    };
    InstallContext {
        privilege: linux.privilege,
        read_only: linux.read_only,
        has_brew: platform == "linux" && crate::path_env::is_tool_installed("brew"),
        wsl: (platform == "windows"
            && depth != DetectionDepth::Fast
            && depth != DetectionDepth::Catalog)
            .then(|| {
                // El catálogo inicial solo construye la navegación. No debe entrar
                // en el mutex global de WSL mientras la precarga completa de fondo
                // sondea una distro fría: ese bloqueo podía dejar el panel sin
                // pintar hasta agotar el timeout del WebDriver. La detección exacta
                // sigue ocurriendo en `install_check`/`install_refresh`.
                crate::wsl_env::get_wsl_context(crate::wsl_env::ContextOptions {
                    online: depth == DetectionDepth::Full,
                    // La pasada completa alimenta acciones de WSL, Docker y
                    // virtualización. Necesita la lista de comandos y el
                    // gestor de cada distro confirmados, no solo sus nombres.
                    details: depth == DetectionDepth::Full,
                    probe: depth == DetectionDepth::Full,
                })
            }),
        has_snap: platform == "linux" && crate::path_env::is_tool_installed("snap"),
        has_flatpak: platform == "linux" && crate::path_env::is_tool_installed("flatpak"),
        aur_helper: detect_aur_helper(),
        projects_folder: crate::github::projects_folder(),
        pkg_manager,
        platform,
    }
}

/// Deja fuera lo que no tiene sentido en este sistema y rellena `installed`.
///
/// Una acción que sobrevive al filtro lleva el estado de su herramienta. Si la
/// sonda no concluye por timeout o error, se conserva como `Unknown` y el panel
/// la deja visible pero bloqueada, sin convertirla en una falsa ausencia.
pub(super) fn check_actions(
    actions: Vec<InstallAction>,
    depth: DetectionDepth,
) -> Vec<InstallAction> {
    if depth == DetectionDepth::Catalog {
        return actions
            .into_iter()
            .map(|mut action| {
                if action.check_cmd.is_some() || action.requires_cmd.is_some() {
                    action.installed = None;
                    action.detection_status = Some(DetectionStatus::Unknown);
                    // La tarjeta de instalación de un ecosistema sigue siendo
                    // válida aunque falte su runtime (por ejemplo, Busted
                    // antes de instalar LuaRocks). El catálogo estructural no
                    // puede confirmar el paquete, pero sí puede confirmar que
                    // no existe el ejecutable requisito con una consulta PATH
                    // barata. Dejar también esa acción en `Unknown` hacía que
                    // todos los frameworks mostraran «Comprobar» y ocultaba
                    // la única operación útil para preparar el sistema.
                    if is_install_action(&action) {
                        if let Some(requirement) = action.requires_cmd.as_deref() {
                            if !requirement.contains(':')
                                && crate::path_env::which(requirement).is_none()
                            {
                                action.installed = Some(false);
                                action.detection_status = None;
                            }
                        }
                    }
                }
                action
            })
            .collect();
    }
    // Varias acciones preguntan por el mismo comando: se resuelve una vez.
    let mut checked: HashMap<String, DetectionState> = HashMap::new();
    // WinGet y los gestores de ecosistemas no comparten estado. Arrancar sus
    // inventarios a la vez evita sumar el timeout de WinGet al de pip/npm/
    // Cargo cuando una fuente está lenta, sin alterar el filtrado posterior.
    // Una comprobación de familia trae pocas acciones; la pasada completa,
    // cientos. Solo la primera puede reutilizar inventarios recientes.
    let targeted = actions.len() <= 16;
    let (mut winget_inventory, mut ecosystem_inventory) = if depth == DetectionDepth::Full {
        std::thread::scope(|scope| {
            let winget = scope.spawn(|| {
                let mut inventory = WingetInventory::default();
                prefetch_winget_inventory(&actions, &mut inventory);
                inventory
            });
            let ecosystem = scope.spawn(|| {
                let mut inventory = HashMap::new();
                prefetch_ecosystem_inventory(&actions, &mut inventory, targeted);
                inventory
            });
            (
                winget.join().unwrap_or_default(),
                ecosystem.join().unwrap_or_default(),
            )
        })
    } else {
        (WingetInventory::default(), HashMap::new())
    };
    let powershell_batch = if depth == DetectionDepth::Full && !targeted {
        batch_powershell_probes(&actions)
    } else {
        HashMap::new()
    };
    let mut installed = |cmd: &str| -> DetectionState {
        *checked.entry(cmd.to_string()).or_insert_with(|| {
            // La lista inicial tiene que ser inmediata. Estas capacidades solo
            // se conocen ejecutando procesos con timeouts de varios segundos;
            // se consideran ausentes provisionalmente y `install_refresh`
            // sustituye la lista por el resultado exacto en segundo plano.
            if depth == DetectionDepth::Fast
                && (cmd.starts_with("module:")
                    || cmd.starts_with("ecosystem:")
                    || cmd.starts_with("powershell:")
                    || cmd.starts_with("flatpak:")
                    || (cmd.starts_with("winget:") && !cmd.ends_with("|__package__"))
                    || cmd.starts_with("windowscapability:")
                    || cmd == "elixir:public_key")
            {
                return DetectionState::Missing;
            }
            // Un modelo local de Ollama está descargado si existe su
            // manifiesto: se comprueba en disco, sin arrancar `ollama list`
            // (necesita el servidor) ni un proceso por modelo.
            // ble.sh y los plugins de zsh no son ejecutables: se detectan por
            // la tabla de rutas de `shell_assist`, la misma con la que la
            // pestaña los carga (y cuyo marcador imprime la sonda de WSL).
            if let Some(plugin) = crate::terminal::shell_assist::plugin_by_marker(cmd) {
                return if crate::terminal::shell_assist::plugin_installed_locally(plugin) {
                    DetectionState::Installed
                } else {
                    DetectionState::Missing
                };
            }
            if let Some(model) = cmd.strip_prefix("ollama-model:") {
                let models = crate::environments::ai::ollama_models_dir();
                return if crate::environments::ai::ollama_model_installed(&models, model) {
                    DetectionState::Installed
                } else {
                    DetectionState::Missing
                };
            }
            // Algunas dependencias no son ejecutables independientes. Python
            // puede estar instalado y, aun así, no traer pip (por ejemplo en
            // instalaciones mínimas de Debian/Arch o entornos gestionados).
            // El catálogo usa este formato para no ofrecer frameworks que
            // fallarán con "No module named pip".
            if let Some(capability) = cmd.strip_prefix("module:") {
                let Some((program, module)) = capability.split_once(':') else {
                    return DetectionState::Missing;
                };
                // `prefetch_ecosystem_inventory` ya comprobó el runtime y
                // lanzó `-m <módulo> --version` en paralelo con los demás
                // inventarios (y la copia reciente lo comparte entre
                // familias). Solo se sondea aquí si no llegó a calcularse.
                match ecosystem_inventory.get(&format!("__program|{program}")) {
                    Some(crate::process::ProbeOutput::NotFound) => return DetectionState::Missing,
                    Some(_) => {}
                    None if !crate::path_env::is_tool_installed(program) => {
                        return DetectionState::Missing;
                    }
                    None => {}
                }
                let probe = ecosystem_inventory
                    .entry(module_inventory_key(program, module))
                    .or_insert_with(|| {
                        crate::process::output_text_probe(
                            program,
                            &["-m", module, "--version"],
                            ECOSYSTEM_PROBE_TIMEOUT,
                        )
                    })
                    .clone();
                return match probe {
                    crate::process::ProbeOutput::Success(_) => DetectionState::Installed,
                    crate::process::ProbeOutput::TimedOut => DetectionState::Unknown,
                    crate::process::ProbeOutput::Failed | crate::process::ProbeOutput::NotFound => {
                        DetectionState::Missing
                    }
                };
            }
            // Los frameworks no son ejecutables uniformes: Django vive en
            // pip, Vite en npm, cargo-watch en Cargo, etc. El catálogo usa
            // una sonda declarativa para comprobar el gestor correcto y no
            // volver a enseñar como "faltante" algo que ya se instaló.
            if let Some(spec) = cmd.strip_prefix("ecosystem:") {
                return ecosystem_capability_installed(spec, &mut ecosystem_inventory);
            }
            // Algunas capacidades de Windows no exponen un ejecutable: Hyper-V,
            // Virtual Machine Platform y Windows Sandbox se consultan con una
            // expresión PowerShell. Mantener la sonda dentro del mismo filtro
            // evita que el panel marque como ausente una característica ya
            // habilitada o la ofrezca como desinstalable sin comprobarla.
            if let Some(script) = cmd.strip_prefix("powershell:") {
                if let Some(state) = powershell_batch.get(script) {
                    return *state;
                }
                let program = if crate::path_env::is_tool_installed("powershell") {
                    "powershell"
                } else {
                    "pwsh"
                };
                return match probe_allowing_retry(
                    !targeted,
                    program,
                    &["-NoProfile", "-NonInteractive", "-Command", script],
                    std::time::Duration::from_secs(5),
                ) {
                    crate::process::ProbeOutput::Success(_) => DetectionState::Installed,
                    crate::process::ProbeOutput::TimedOut => DetectionState::Unknown,
                    crate::process::ProbeOutput::Failed | crate::process::ProbeOutput::NotFound => {
                        DetectionState::Missing
                    }
                };
            }
            if cmd == "elixir:public_key" {
                return match probe_allowing_retry(
                    !targeted,
                    "elixir",
                    &[
                        "-e",
                        "case Application.ensure_all_started(:public_key) do {:ok, _} -> :ok; _ -> System.halt(1) end",
                    ],
                    // Arrancar la VM de Erlang tardó 4,1 s en la VM (22-11):
                    // con 4 s salía «falta public_key» estando bien y se
                    // ofrecía reinstalar Erlang sin motivo.
                    std::time::Duration::from_secs(15),
                ) {
                    crate::process::ProbeOutput::Success(_) => DetectionState::Installed,
                    crate::process::ProbeOutput::TimedOut => DetectionState::Unknown,
                    crate::process::ProbeOutput::Failed | crate::process::ProbeOutput::NotFound => {
                        DetectionState::Missing
                    }
                };
            }
            // Chocolatey puede dejar paquetes portables bajo `lib\\<paquete>
            // \\tools\\bin` sin crear un shim en `chocolatey\\bin`. En ese
            // caso `choco list` dice que está instalado, pero una sonda solo
            // basada en PATH lo marca como ausente y vuelve a ofrecer
            // «Instalar». Añadimos las carpetas reales al PATH del proceso y
            // comprobamos el ejecutable que el paquete declara.
            if let Some(spec) = cmd.strip_prefix("chocolatey:") {
                return chocolatey_capability_installed(spec);
            }
            // WinGet puede registrar una aplicación correctamente aunque su
            // instalador no haya añadido el ejecutable al PATH heredado por
            // WTerminal (instalaciones por usuario, enlaces de WindowsApps o
            // aplicaciones que solo exponen una GUI). Primero se conserva la
            // detección real del comando y, si falla, se consulta el registro
            // de paquetes de WinGet para no volver a ofrecer «Instalar».
            if let Some(spec) = cmd.strip_prefix("winget:") {
                return winget_capability_installed(spec, &mut winget_inventory);
            }
            if let Some(spec) = cmd.strip_prefix("windowscapability:") {
                let mut fields = spec.splitn(2, '|');
                let capability = fields.next().unwrap_or_default().trim();
                let command = fields.next().unwrap_or_default().trim();
                if capability.is_empty() {
                    return DetectionState::Missing;
                }
                // Sin orden (`windowscapability:<nombre>`) solo cuenta la
                // capacidad de Windows. Lo usa «Desinstalar», que solo sabe
                // quitar eso: con el OpenSSH de WinGet en el PATH se ofrecía
                // quitar una capacidad que no estaba, daba ✔ y ssh seguía ahí
                // (05-12, al pasar de verdad las acciones de administrador).
                if !command.is_empty() && crate::path_env::is_tool_installed(command) {
                    return DetectionState::Installed;
                }
                // 23-12 (build 14, admin-actions): Get-WindowsCapability pide
                // administrador («La operación solicitada requiere
                // elevación») y WTerminal corre sin elevar, así que con la
                // capacidad instalada «Desinstalar cliente SSH» no salía
                // nunca. Si no contesta con un estado, se lee el registro de
                // servicio de Windows (Component Based Servicing), que se
                // puede leer sin elevar.
                let answer = match probe_allowing_retry(
                    !targeted,
                    "powershell",
                    &[
                        "-NoProfile",
                        "-NonInteractive",
                        "-Command",
                        &format!(
                            "(Get-WindowsCapability -Online -Name '{}' -ErrorAction SilentlyContinue).State",
                            capability
                        ),
                    ],
                    std::time::Duration::from_secs(5),
                ) {
                    crate::process::ProbeOutput::Success(output) => {
                        capability_state_from_output(&output)
                    }
                    crate::process::ProbeOutput::TimedOut => return DetectionState::Unknown,
                    crate::process::ProbeOutput::Failed
                    | crate::process::ProbeOutput::NotFound => None,
                };
                return match answer.or_else(|| windows_capability_from_servicing(capability)) {
                    Some(true) => DetectionState::Installed,
                    _ => DetectionState::Missing,
                };
            }
            // WinSlim incorpora NSudo fuera del PATH. La misma sonda que
            // alimenta Ajustes y los alias debe decidir también si el
            // catálogo ofrece instalarlo; de otro modo las dos pantallas
            // podían contradecirse.
            if let Some(app_id) = cmd.strip_prefix("flatpak:") {
                if !crate::path_env::is_tool_installed("flatpak") {
                    DetectionState::Missing
                } else {
                    match (
                        probe_allowing_retry(
                            !targeted,
                            "flatpak",
                            &["info", "--user", app_id],
                            std::time::Duration::from_secs(3),
                        ),
                        probe_allowing_retry(
                            !targeted,
                            "flatpak",
                            &["info", app_id],
                            std::time::Duration::from_secs(3),
                        ),
                    ) {
                        (crate::process::ProbeOutput::Success(_), _)
                        | (_, crate::process::ProbeOutput::Success(_)) => DetectionState::Installed,
                        (crate::process::ProbeOutput::TimedOut, _)
                        | (_, crate::process::ProbeOutput::TimedOut) => DetectionState::Unknown,
                        _ => DetectionState::Missing,
                    }
                }
            } else if cmd == "crossover:installed" {
                if crossover_is_installed() { DetectionState::Installed } else { DetectionState::Missing }
            } else if cmd.eq_ignore_ascii_case("NSudoLC") {
                if crate::platform::nsudo_path().is_some() { DetectionState::Installed } else { DetectionState::Missing }
            } else if depth == DetectionDepth::Fast {
                // `is_tool_installed` valida los alias falsos de Python
                // ejecutando `--version`. La primera pintura solo consulta el
                // PATH; el refresco confirmará después si el binario responde.
                if crate::path_env::which(cmd).is_some() { DetectionState::Installed } else { DetectionState::Missing }
            } else {
                if crate::path_env::is_tool_installed(cmd) { DetectionState::Installed } else { DetectionState::Missing }
            }
        })
    };
    actions
        .into_iter()
        .filter_map(|mut action| {
            if let Some(cmd) = action.check_cmd.clone() {
                match installed(&cmd) {
                    DetectionState::Installed => return None,
                    DetectionState::Unknown => {
                        // Si el runtime requerido sí está disponible, una
                        // sonda de paquete que agotó su tiempo no debe
                        // bloquear la acción base de instalación. El usuario
                        // puede instalarla y volver a comprobar después; las
                        // acciones de actualización/desinstalación conservan
                        // el estado desconocido hasta confirmarlo.
                        if is_install_action(&action)
                            && action.requires_cmd.as_deref().is_some_and(|requirement| {
                                requirement.contains(':')
                                    || crate::path_env::which(requirement).is_some()
                            })
                        {
                            action.installed = Some(false);
                            action.detection_status = None;
                        } else {
                            action.installed = None;
                            action.detection_status = Some(DetectionStatus::Unknown);
                        }
                    }
                    DetectionState::Missing => {}
                }
            }
            if let Some(cmd) = action.requires_cmd.clone() {
                match installed(&cmd) {
                    DetectionState::Installed => {}
                    DetectionState::Missing => {
                        // Una acción de instalación sigue siendo útil aunque
                        // todavía falte el runtime sobre el que trabaja (por
                        // ejemplo, `luarocks install busted` cuando LuaRocks
                        // aún no está instalado). El catálogo ya muestra en
                        // `hint` qué dependencia hay que preparar primero;
                        // ocultar la acción dejaba toda la familia en
                        // «Comprobar» y no permitía al usuario llegar a ella.
                        // Las acciones de actualizar/desinstalar sí requieren
                        // que exista la capacidad y se mantienen ocultas. Y
                        // «Ver versión» también (06-12): sin la herramienta solo
                        // daba «no se reconoce»; los demás diagnósticos
                        // («Comprobar Hyper-V») explican por qué falta algo y se
                        // quedan.
                        if !is_install_action(&action)
                            && (!is_diagnostic_action(&action) || is_version_action(&action))
                        {
                            return None;
                        }
                        action.installed = Some(false);
                    }
                    DetectionState::Unknown => {
                        action.installed = None;
                        action.detection_status = Some(DetectionStatus::Unknown);
                    }
                }
            }
            if action.installed.is_none() && action.detection_status.is_none() {
                // Manda la sonda propia: si sigue visible, lo que instala
                // falta, aunque su runtime exista (Django sin instalar con pip
                // presente salía en verde, con «Instalar» y fuera de
                // «Faltantes»). Solo las acciones sin sonda propia, como
                // actualizar o desinstalar, se dan por instaladas con su requisito.
                action.installed = if action.check_cmd.is_some() {
                    Some(false)
                } else if action.requires_cmd.is_some() {
                    Some(true)
                } else {
                    None
                };
            }
            Some(action)
        })
        .collect()
}

/// Las acciones sin verbo son las instalaciones base del catálogo. Algunas
/// entradas históricas declaran explícitamente «Instalar» o «Install», por lo
/// que se aceptan ambas formas al decidir si se puede ofrecer una instalación
/// aunque falte su runtime previo.
pub(crate) fn is_install_action(action: &InstallAction) -> bool {
    action.verb.as_deref().is_none()
        || matches!(action.verb.as_deref(), Some("Instalar" | "Install"))
}

/// Acciones de lectura que deben seguir visibles aunque falte el requisito
/// que describen. Por ejemplo, «Comprobar Hyper-V» sirve precisamente para
/// explicar por qué la activación no está disponible; ocultarla dejaba la
/// familia con una única tarjeta de instalación y hacía imposible revisar el
/// estado desde el panel.
fn is_diagnostic_action(action: &InstallAction) -> bool {
    matches!(
        action.verb.as_deref(),
        Some(
            "Comprobar"
                | "Check"
                | "Ver"
                | "Mostrar"
                | "View"
                | "Listar"
                | "List"
                | "Reiniciar"
                | "Restart"
        )
    ) || action.id.ends_with("-check")
        || action.id.ends_with("-version")
        || action.id.ends_with("-list")
        || action.id.ends_with("-devices")
        || action.id.ends_with("-restart")
}

/// «Ver versión» de una herramienta: solo sirve con la herramienta puesta.
fn is_version_action(action: &InstallAction) -> bool {
    action.id.ends_with("-version")
        || matches!(
            action.verb.as_deref(),
            Some("Versión" | "Version" | "Ver versión")
        )
}

/// Ejecuta una vez por gestor el inventario que comparten sus acciones. Las
/// sondas siguen siendo de solo lectura y tienen el mismo timeout que la ruta
/// secuencial; la concurrencia reduce el tiempo total al gestor más lento.
fn prefetch_ecosystem_inventory(
    actions: &[InstallAction],
    inventory: &mut HashMap<String, crate::process::ProbeOutput>,
    targeted: bool,
) {
    if !targeted {
        advance_detection_stage("deps.stage.ecosystems");
    }
    let generation = DETECTION_GENERATION.load(std::sync::atomic::Ordering::SeqCst);
    if targeted {
        inventory.extend(reusable_ecosystem_entries(
            &ECOSYSTEM_INVENTORY_CACHE,
            generation,
            std::time::Instant::now(),
        ));
    }
    let mut jobs: HashMap<String, (String, Vec<String>)> = HashMap::new();
    // El mismo intérprete aparece en muchas familias (Python, Node, LuaRocks,
    // etc.). Guardar su disponibilidad una sola vez evita iniciar una sonda
    // de 10 segundos por cada paquete cuando el runtime ni siquiera existe.
    // El marcador también permite que `ecosystem_capability_installed` devuelva
    // Missing sin volver a crear el proceso ausente.
    let mut checked_programs = std::collections::HashSet::<String>::new();
    for spec in actions.iter().filter_map(|action| {
        action
            .check_cmd
            .as_deref()
            .or(action.requires_cmd.as_deref())
            .and_then(|command| command.strip_prefix("ecosystem:"))
    }) {
        let mut fields = spec.splitn(3, '|');
        let manager = fields.next().unwrap_or_default();
        let program = fields.next().unwrap_or_default();
        let package = fields.next().unwrap_or_default();
        if program.is_empty() {
            continue;
        }
        let program_key = format!("__program|{program}");
        if checked_programs.insert(program.to_string()) && !inventory.contains_key(&program_key) {
            let available = crate::path_env::is_tool_installed(program);
            inventory.insert(
                program_key,
                if available {
                    crate::process::ProbeOutput::Success(String::new())
                } else {
                    crate::process::ProbeOutput::NotFound
                },
            );
        }
        if matches!(
            inventory.get(&format!("__program|{program}")),
            Some(crate::process::ProbeOutput::NotFound)
        ) {
            continue;
        }
        let add = |key: String, program: &str, args: &[&str], jobs: &mut HashMap<_, _>| {
            jobs.entry(key).or_insert_with(|| {
                (
                    program.to_string(),
                    args.iter().map(|arg| (*arg).to_string()).collect(),
                )
            });
        };
        match manager {
            "pip" => add(
                format!("pip|{program}"),
                program,
                &["-m", "pip", "list", "--format=freeze"],
                &mut jobs,
            ),
            "npm" => add(
                format!("npm|{program}"),
                program,
                // `npm list --global` recorre todos los metadatos y puede
                // tardar más de diez segundos. La raíz global es suficiente:
                // cada paquete instalado deja allí su carpeta (incluidos los
                // nombres con scope), y la comprobación posterior valida esas
                // rutas sin ejecutar scripts de npm.
                &["root", "-g"],
                &mut jobs,
            ),
            "cargo" => add(
                "cargo|cargo".to_string(),
                "cargo",
                &["install", "--list"],
                &mut jobs,
            ),
            "composer" if composer_has_global_packages() => add(
                "composer|composer".to_string(),
                "composer",
                &["global", "show", "--no-interaction", "--name-only"],
                &mut jobs,
            ),
            "gem" => add(
                "gem|gem".to_string(),
                "gem",
                &["list", "--local"],
                &mut jobs,
            ),
            "dotnet" => add(
                "dotnet|dotnet".to_string(),
                "dotnet",
                &["tool", "list", "--global"],
                &mut jobs,
            ),
            "mix" => {
                add(
                    "mix-archive|mix".to_string(),
                    "mix",
                    &["archive"],
                    &mut jobs,
                );
                add(
                    "mix-escripts|mix".to_string(),
                    "mix",
                    &["escript"],
                    &mut jobs,
                );
            }
            "dart" => add(
                "dart|dart".to_string(),
                "dart",
                &["pub", "global", "list"],
                &mut jobs,
            ),
            "luarocks" => add(
                "luarocks|luarocks".to_string(),
                "luarocks",
                &["list", "--porcelain"],
                &mut jobs,
            ),
            "cabal" if !package.is_empty() => add(
                format!("cabal|{package}"),
                "cabal",
                &["list", "--installed", package],
                &mut jobs,
            ),
            _ => {}
        }
    }

    // `module:<programa>:<módulo>` (por ejemplo pip sobre Python) era una sonda
    // aparte con 3 s de plazo: al arrancar agotaba el tiempo y dejaba sin
    // confirmar las 72 acciones de frameworks de Python. Ahora entra en el
    // mismo inventario paralelo, con su plazo, reintento y copia compartida.
    for capability in actions
        .iter()
        .flat_map(|action| [action.check_cmd.as_deref(), action.requires_cmd.as_deref()])
        .flatten()
        .filter_map(|command| command.strip_prefix("module:"))
    {
        let Some((program, module)) = capability.split_once(':') else {
            continue;
        };
        let program_key = format!("__program|{program}");
        if checked_programs.insert(program.to_string()) && !inventory.contains_key(&program_key) {
            let available = crate::path_env::is_tool_installed(program);
            inventory.insert(
                program_key.clone(),
                if available {
                    crate::process::ProbeOutput::Success(String::new())
                } else {
                    crate::process::ProbeOutput::NotFound
                },
            );
        }
        if matches!(
            inventory.get(&program_key),
            Some(crate::process::ProbeOutput::NotFound)
        ) {
            continue;
        }
        jobs.entry(module_inventory_key(program, module))
            .or_insert_with(|| {
                (
                    program.to_string(),
                    vec![
                        "-m".to_string(),
                        module.to_string(),
                        "--version".to_string(),
                    ],
                )
            });
    }
    // Lo ya confirmado por la copia reciente no se vuelve a consultar.
    jobs.retain(|key, _| {
        !matches!(
            inventory.get(key),
            Some(crate::process::ProbeOutput::Success(_))
        )
    });
    if jobs.is_empty() {
        remember_ecosystem_entries(&ECOSYSTEM_INVENTORY_CACHE, generation, inventory, targeted);
        return;
    }
    let jobs: Vec<(String, String, Vec<String>)> = jobs
        .into_iter()
        .map(|(key, (program, args))| (key, program, args))
        .collect();
    let results: Vec<_> = if crate::preferences::current().low_power_mode {
        jobs.iter()
            .map(|(key, program, args)| {
                let args_ref: Vec<&str> = args.iter().map(String::as_str).collect();
                let started = std::time::Instant::now();
                let output =
                    crate::process::output_text_probe(program, &args_ref, ECOSYSTEM_PROBE_TIMEOUT);
                (key.clone(), output, started.elapsed())
            })
            .collect()
    } else {
        std::thread::scope(|scope| {
            let handles: Vec<_> = jobs
                .iter()
                .map(|(key, program, args)| {
                    scope.spawn(move || {
                        let args_ref: Vec<&str> = args.iter().map(String::as_str).collect();
                        let started = std::time::Instant::now();
                        let output = crate::process::output_text_probe(
                            program,
                            &args_ref,
                            ECOSYSTEM_PROBE_TIMEOUT,
                        );
                        (key.clone(), output, started.elapsed())
                    })
                })
                .collect();
            handles
                .into_iter()
                .filter_map(|handle| handle.join().ok())
                .collect::<Vec<_>>()
        })
    };
    let mut summary = std::collections::BTreeMap::new();
    let mut retried = Vec::new();
    let mut failed = Vec::new();
    for (key, output, elapsed) in results {
        // Al arrancar, la precarga compite con WebView2, las sondas de shells
        // y las JVM: `pip list` (1 s en reposo) llegaba a agotar sus 10 s y
        // dejaba sin confirmar todos los frameworks de Python. En la pasada
        // completa se repite una vez, ya sin esa carga.
        let (output, elapsed) =
            if !targeted && matches!(output, crate::process::ProbeOutput::TimedOut) {
                retried.push(key.clone());
                let (_, program, args) = jobs
                    .iter()
                    .find(|(job_key, _, _)| *job_key == key)
                    .expect("cada resultado procede de un trabajo");
                let args_ref: Vec<&str> = args.iter().map(String::as_str).collect();
                let started = std::time::Instant::now();
                let output =
                    crate::process::output_text_probe(program, &args_ref, ECOSYSTEM_PROBE_TIMEOUT);
                (output, started.elapsed())
            } else {
                (output, elapsed)
            };
        let kind = match &output {
            crate::process::ProbeOutput::Success(_) => "ok",
            crate::process::ProbeOutput::Failed => "error",
            crate::process::ProbeOutput::NotFound => "ausente",
            crate::process::ProbeOutput::TimedOut => "timeout",
        };
        // Un módulo de Python que falta también termina con error.
        if matches!(kind, "error" | "timeout") && !key.starts_with("module|") {
            failed.push(format!("{key}: {kind}"));
        }
        summary.insert(key.clone(), format!("{kind} {}ms", elapsed.as_millis()));
        inventory.insert(key, output);
    }
    if !failed.is_empty() {
        log_warn!(
            "Un gestor de paquetes no respondió al inventario",
            serde_json::json!({ "failed": failed })
        );
    }
    if !targeted {
        log_info!(
            "Inventario de ecosistemas",
            serde_json::json!({ "jobs": summary, "retried": retried })
        );
    }
    remember_ecosystem_entries(&ECOSYSTEM_INVENTORY_CACHE, generation, inventory, targeted);
}

/// Plazo de cada inventario de ecosistema y de las sondas de módulo.
const ECOSYSTEM_PROBE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Sonda de solo lectura con un segundo intento, con el doble de plazo, si la
/// primera lo agota. La pasada completa corre en segundo plano y compite con
/// el arranque de la app (WebView2, shells, JVM): un timeout ahí dejaba la
/// familia sin confirmar y el panel tenía que comprobarla después, una a una.
fn probe_allowing_retry(
    retry: bool,
    program: &str,
    args: &[&str],
    timeout: std::time::Duration,
) -> crate::process::ProbeOutput {
    let first = crate::process::output_text_probe(program, args, timeout);
    if retry && matches!(first, crate::process::ProbeOutput::TimedOut) {
        return crate::process::output_text_probe(program, args, timeout * 2);
    }
    first
}

/// Plazo del proceso único que resuelve todas las sondas `powershell:`.
const POWERSHELL_BATCH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(20);

/// Marca con la que el proceso único anuncia el resultado de cada sonda.
const POWERSHELL_BATCH_MARKER: &str = "__wterminal_probe_";

/// Las sondas `powershell:` de la pasada completa (AutoHotkey, MSYS2, GHCup,
/// Clink, PSReadLine, QEMU, VirtualBox, Hyper-V, Sandbox…) arrancaban un
/// `powershell.exe` cada una: era el mayor gasto de CPU de la detección al
/// arrancar. Ahora van todas en un solo proceso. Lo que no se pueda agrupar,
/// o si el proceso falla o agota el plazo, sigue por la sonda individual.
fn batch_powershell_probes(actions: &[InstallAction]) -> HashMap<String, DetectionState> {
    advance_detection_stage("deps.stage.powershell");
    let mut scripts: Vec<&str> = actions
        .iter()
        .flat_map(|action| [action.check_cmd.as_deref(), action.requires_cmd.as_deref()])
        .flatten()
        .filter_map(|command| command.strip_prefix("powershell:"))
        .filter(|script| powershell_batchable(script))
        .collect();
    scripts.sort_unstable();
    scripts.dedup();
    if scripts.len() < 2 {
        return HashMap::new();
    }
    let program = if crate::path_env::is_tool_installed("powershell") {
        "powershell"
    } else {
        "pwsh"
    };
    let script = powershell_batch_script(&scripts);
    let started = std::time::Instant::now();
    let output = crate::process::output_text_probe(
        program,
        &["-NoProfile", "-NonInteractive", "-Command", &script],
        POWERSHELL_BATCH_TIMEOUT,
    );
    let results = match &output {
        crate::process::ProbeOutput::Success(stdout) => parse_powershell_batch(stdout, &scripts),
        _ => HashMap::new(),
    };
    log_info!(
        "Sondas de PowerShell agrupadas",
        serde_json::json!({
            "scripts": scripts.len(),
            "resueltas": results.len(),
            "ms": started.elapsed().as_millis() as u64,
            "ok": matches!(output, crate::process::ProbeOutput::Success(_)),
        })
    );
    results
}

/// Solo se agrupan sondas cuyo único `exit` es `exit 0` o `exit 1` en su
/// nivel superior: dentro del bloque común se convierten en `return`. Un
/// `exit` dentro de un `ForEach-Object { }` solo saldría de ese bloque, así
/// que las sondas con llaves anidadas que contengan `exit` se quedan fuera.
pub(crate) fn powershell_batchable(script: &str) -> bool {
    let mut depth = 0usize;
    let mut has_exit = false;
    let bytes = script.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if script[index..].starts_with("exit") {
            let before = index.checked_sub(1).map(|i| bytes[i]).map_or(true, |c| {
                !c.is_ascii_alphanumeric() && c != b'_' && c != b'-'
            });
            if before {
                let rest = &script[index + 4..];
                let code = rest.trim_start();
                if !(code.starts_with("0") || code.starts_with("1"))
                    || code[1..].starts_with(|c: char| c.is_ascii_alphanumeric())
                {
                    return false;
                }
                // `if (...) { exit 0 }` está a profundidad 1 dentro del `if`;
                // más llaves serían un bloque de canalización.
                if depth > 1 {
                    return false;
                }
                has_exit = true;
            }
        }
        index += 1;
    }
    has_exit
}

/// Un único script que ejecuta cada sonda en su propio bloque y escribe
/// `__wterminal_probe_<n>=<código>`. Un error dentro de una sonda cuenta como
/// `1`, igual que el código de salida de `powershell -Command` ante un fallo.
fn powershell_batch_script(scripts: &[&str]) -> String {
    let mut batch = String::from("$ErrorActionPreference = 'Continue'; ");
    for (index, script) in scripts.iter().enumerate() {
        let body = script
            .replace("exit 0", "return 0")
            .replace("exit 1", "return 1");
        batch.push_str(&format!(
            "try {{ $wtCode = & {{ {body} }} | Select-Object -Last 1 }} catch {{ $wtCode = 1 }}; if ($wtCode -ne 0) {{ $wtCode = 1 }}; Write-Output \"{POWERSHELL_BATCH_MARKER}{index}=$wtCode\"; "
        ));
    }
    batch.push_str("exit 0");
    batch
}

/// Lee las marcas del proceso único. Una sonda sin marca no se resuelve aquí.
fn parse_powershell_batch(stdout: &str, scripts: &[&str]) -> HashMap<String, DetectionState> {
    let mut results = HashMap::new();
    for line in stdout.lines() {
        let Some(rest) = line.trim().strip_prefix(POWERSHELL_BATCH_MARKER) else {
            continue;
        };
        let Some((index, code)) = rest.split_once('=') else {
            continue;
        };
        let Some(script) = index
            .parse::<usize>()
            .ok()
            .and_then(|index| scripts.get(index))
        else {
            continue;
        };
        let state = if code.trim() == "0" {
            DetectionState::Installed
        } else {
            DetectionState::Missing
        };
        results.insert((*script).to_string(), state);
    }
    results
}

/// Clave de inventario para `module:<programa>:<módulo>`.
fn module_inventory_key(program: &str, module: &str) -> String {
    format!("module|{program}|{module}")
}

/// Inventarios de ecosistemas (pip, npm, gem…) reutilizables por las
/// comprobaciones de familia, igual que las listas de WinGet: sin esta copia
/// cada framework de Python relanzaba `pip list` y 70 familias sumaban
/// minutos. Solo se guardan respuestas válidas; un timeout se reintenta.
#[derive(Debug, Clone)]
struct CachedEcosystemInventory {
    at: std::time::Instant,
    generation: u64,
    entries: HashMap<String, crate::process::ProbeOutput>,
}

static ECOSYSTEM_INVENTORY_CACHE: std::sync::Mutex<Option<CachedEcosystemInventory>> =
    std::sync::Mutex::new(None);

fn reusable_ecosystem_entries(
    cache: &std::sync::Mutex<Option<CachedEcosystemInventory>>,
    generation: u64,
    now: std::time::Instant,
) -> HashMap<String, crate::process::ProbeOutput> {
    let cache = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    cache
        .as_ref()
        .filter(|cached| {
            cached.generation == generation
                && now.saturating_duration_since(cached.at) < WINGET_LISTS_TTL
        })
        .map(|cached| cached.entries.clone())
        .unwrap_or_default()
}

/// Guarda las respuestas válidas. La pasada completa sustituye la copia; una
/// comprobación de familia solo la amplía mientras siga vigente.
fn remember_ecosystem_entries(
    cache: &std::sync::Mutex<Option<CachedEcosystemInventory>>,
    generation: u64,
    inventory: &HashMap<String, crate::process::ProbeOutput>,
    targeted: bool,
) {
    let valid = inventory.iter().filter(|(key, output)| match output {
        crate::process::ProbeOutput::Success(_) => true,
        // Que el runtime no exista también es una respuesta válida.
        crate::process::ProbeOutput::NotFound => key.starts_with("__program|"),
        // `python -m pip --version` con error: el módulo no está instalado.
        crate::process::ProbeOutput::Failed => key.starts_with("module|"),
        _ => false,
    });
    let mut cache = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let now = std::time::Instant::now();
    let extend = targeted
        && cache.as_ref().is_some_and(|cached| {
            cached.generation == generation
                && now.saturating_duration_since(cached.at) < WINGET_LISTS_TTL
        });
    if extend {
        if let Some(cached) = cache.as_mut() {
            cached
                .entries
                .extend(valid.map(|(key, output)| (key.clone(), output.clone())));
        }
        return;
    }
    *cache = Some(CachedEcosystemInventory {
        at: now,
        generation,
        entries: valid
            .map(|(key, output)| (key.clone(), output.clone()))
            .collect(),
    });
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DetectionState {
    Installed,
    Missing,
    Unknown,
}

/// WinGet tarda mucho más en arrancar que en imprimir una fila. Consultarlo
/// una vez y cruzar sus identificadores contra el catálogo evita cientos de
/// procesos consecutivos al abrir o repetir Dependencias. Si el inventario no
/// está disponible se deja el mapa vacío y `winget_capability_installed`
/// conserva su ruta de consulta individual como respaldo.
#[derive(Debug, Default)]
struct WingetInventory {
    packages: HashMap<String, bool>,
    complete: bool,
    /// Inventario de Chocolatey consultado una sola vez. WinGet puede no
    /// cubrir una instalación hecha desde Chocolatey, pero repetir `choco
    /// list --exact` para cada acción convierte una detección en cientos de
    /// procesos con timeout.
    chocolatey_packages: HashMap<String, bool>,
    chocolatey_checked: bool,
    /// Una comprobación de una familia concreta puede resolver su paquete con
    /// `winget list --id` aunque una de las listas globales haya fallado. Solo
    /// se activa para catálogos pequeños (una herramienta abierta), nunca para
    /// la pasada completa de cientos de acciones.
    targeted_allowed: bool,
    targeted_packages: HashMap<String, DetectionState>,
}

fn prefetch_winget_inventory(actions: &[InstallAction], inventory: &mut WingetInventory) {
    advance_detection_stage("deps.stage.winget");
    let mut expected = HashMap::<String, ()>::new();
    for command in actions.iter().filter_map(|action| {
        action
            .check_cmd
            .as_deref()
            .or(action.requires_cmd.as_deref())
    }) {
        let Some(spec) = command.strip_prefix("winget:") else {
            continue;
        };
        let Some((package, _)) = spec.split_once('|') else {
            continue;
        };
        let package = package.trim();
        if !package.is_empty() {
            expected.insert(package.to_ascii_lowercase(), ());
        }
    }
    if expected.is_empty() {
        return;
    }
    // Una comprobación de familia (pocas acciones) puede reutilizar las listas
    // de la pasada anterior; la pasada completa siempre consulta de nuevo.
    let targeted = expected.len() <= 8;
    let started = std::time::Instant::now();
    let lists = winget_lists_for(
        targeted,
        &WINGET_LISTS_CACHE,
        DETECTION_GENERATION.load(std::sync::atomic::Ordering::SeqCst),
        std::time::Instant::now,
        |extra, timeout| {
            let mut args = vec![
                "list",
                "--accept-source-agreements",
                "--disable-interactivity",
            ];
            args.extend_from_slice(extra);
            match crate::process::winget_probe(&args, timeout) {
                crate::process::ProbeOutput::Success(output) => Some(output),
                _ => None,
            }
        },
    );
    for output in [&lists.all, &lists.winget, &lists.store]
        .into_iter()
        .flatten()
    {
        merge_winget_inventory(output, &expected, &mut inventory.packages);
    }
    if !targeted {
        log_info!(
            "Inventario de WinGet",
            serde_json::json!({
                "complete": lists.complete(),
                "all": lists.all.is_some(),
                "winget": lists.winget.is_some(),
                "msstore": lists.store.is_some(),
                "durationMs": started.elapsed().as_millis() as u64,
            })
        );
    }
    // Chocolatey no siempre responde a `list` cuando otro proceso mantiene
    // su almacén ocupado. Leer sus carpetas de paquetes es instantáneo y usa
    // la misma fuente local que la sonda individual, sin dejar un proceso
    // hijo retenido durante toda la detección.
    inventory.chocolatey_checked = true;
    inventory.chocolatey_packages = chocolatey_package_inventory(&expected);
    inventory.targeted_allowed = targeted;
    // Solo fijamos «Missing» cuando al menos una lista cubre todos los
    // orígenes. Si únicamente respondió una fuente, las acciones ausentes
    // conservan la ruta de consulta individual y no generan falsos negativos
    // (por ejemplo OpenVPN/GUI instalados desde Store o con alcance de usuario).
    inventory.complete = lists.complete();
}

/// Salidas de `winget list`. `all` (sin `--source`) es la fuente de verdad;
/// las listas por origen son el respaldo para versiones de WinGet que omiten
/// registros en el listado agregado o fallan con un índice bloqueado.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct WingetLists {
    all: Option<String>,
    winget: Option<String>,
    store: Option<String>,
}

impl WingetLists {
    fn complete(&self) -> bool {
        self.all.is_some() || (self.winget.is_some() && self.store.is_some())
    }
}

/// Copia breve de unas listas completas. Al abrir Dependencias, cada familia
/// que quedó sin confirmar se comprueba por separado; sin esta copia cada una
/// relanzaba `winget list` (2–5 s) y decenas de familias sumaban minutos.
#[derive(Debug, Clone)]
struct CachedWingetLists {
    at: std::time::Instant,
    generation: u64,
    lists: WingetLists,
}

static WINGET_LISTS_CACHE: std::sync::Mutex<Option<CachedWingetLists>> =
    std::sync::Mutex::new(None);
/// Cambia al instalar desde el panel o al repetir la detección: las copias de
/// WinGet y de los ecosistemas dejan de servir aunque no hayan caducado.
static DETECTION_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
const WINGET_LISTS_TTL: std::time::Duration = std::time::Duration::from_secs(60);

pub(super) fn invalidate_detection_caches() {
    DETECTION_GENERATION.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    // Las carpetas `bin` de la carpeta propia que acaban de aparecer (la
    // `PythonXY\Scripts` del primer `pip --user`, 21-12) entran ya en lo
    // que se lance después, sin reiniciar la app.
    crate::config::toolchain_store::refresh_bin_dirs();
    // Las carpetas de los programas que su instalador deja fuera del PATH
    // (MariaDB, PostgreSQL, R…): lo que se acaba de instalar entra y lo que se
    // acaba de quitar sale (`program_paths`, 06-12).
    crate::packages::program_paths::refresh();
    // El PATH del proceso, al día con el persistente: lo que un desinstalador
    // acaba de quitar sale y lo que un instalador acaba de poner entra.
    crate::path_env::refresh_system_path();
    // Las búsquedas del PATH también: lo que se instale o se quite ahora
    // cambia lo que encuentra `which` (ver `install_check`).
    crate::path_env::clear_which_cache();
}

/// Con qué entorno empezó la precarga del arranque (`detection_environment`).
static PREFETCH_ENVIRONMENT: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Lo que cambia lo que ven las sondas aparte de su PATH heredado: las
/// variables y las carpetas `bin` de la carpeta propia
/// (`config::toolchain_store`), que cambian al guardar Ajustes.
fn detection_environment() -> String {
    let mut parts: Vec<String> = crate::process::extra_environment()
        .into_iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect();
    parts.extend(crate::process::extra_path());
    parts.extend(crate::process::extra_path_tail());
    parts.join("\n")
}

/// La lista de la precarga solo sirve si su entorno sigue siendo el de ahora.
/// Sin dato de inicio (precarga de antes de este cambio) se da por buena.
fn prefetch_environment_still_valid(started: Option<&str>, current: &str) -> bool {
    match started {
        Some(started) => started == current,
        None => true,
    }
}

/// Consulta en serie: primero el listado global y, solo si falla, los dos
/// orígenes. Lanzarlos a la vez provocaba que WinGet rechazara alguno.
fn query_winget_lists(
    mut list: impl FnMut(&[&str], std::time::Duration) -> Option<String>,
) -> WingetLists {
    let all = list(&[], std::time::Duration::from_secs(12));
    if all.is_some() {
        return WingetLists {
            all,
            ..WingetLists::default()
        };
    }
    WingetLists {
        all: None,
        winget: list(&["--source", "winget"], std::time::Duration::from_secs(12)),
        store: list(&["--source", "msstore"], std::time::Duration::from_secs(4)),
    }
}

/// Listas para una detección. Una comprobación de familia reutiliza la copia
/// vigente; la pasada completa siempre consulta y renueva la copia. El
/// cerrojo de la copia se mantiene durante la consulta para que las
/// comprobaciones que esperan detrás aprovechen el resultado.
fn winget_lists_for(
    targeted: bool,
    cache: &std::sync::Mutex<Option<CachedWingetLists>>,
    generation: u64,
    now: impl Fn() -> std::time::Instant,
    list: impl FnMut(&[&str], std::time::Duration) -> Option<String>,
) -> WingetLists {
    let mut cache = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if targeted {
        if let Some(cached) = cache.as_ref() {
            if cached.generation == generation
                && now().saturating_duration_since(cached.at) < WINGET_LISTS_TTL
            {
                return cached.lists.clone();
            }
        }
    }
    let lists = query_winget_lists(list);
    if lists.complete() {
        *cache = Some(CachedWingetLists {
            at: now(),
            generation,
            lists: lists.clone(),
        });
    }
    lists
}

fn chocolatey_package_inventory(expected: &HashMap<String, ()>) -> HashMap<String, bool> {
    let root = std::env::var_os("ChocolateyInstall")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\ProgramData\chocolatey"));
    let installed = std::fs::read_dir(root.join("lib"))
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let entry = entry.ok()?;
            entry
                .file_type()
                .ok()?
                .is_dir()
                .then(|| entry.file_name().to_string_lossy().to_ascii_lowercase())
        })
        .collect::<std::collections::HashSet<_>>();
    expected
        .keys()
        .map(|package| (package.clone(), installed.contains(package)))
        .collect()
}

/// Suma una salida de `winget list` al inventario. Se llama una vez por lista
/// (la global o, si falla, la de `winget` y la de `msstore`): lo que una lista
/// ya marcó como instalado no se borra al mezclar la siguiente. Antes cada
/// mezcla ponía todo a «no instalado» y la lista de la Store borraba lo que
/// había encontrado la de WinGet (Octave, MySQL, R… salían como «Instalar»).
fn merge_winget_inventory(
    output: &str,
    expected: &HashMap<String, ()>,
    inventory: &mut HashMap<String, bool>,
) {
    for package in expected.keys() {
        inventory.entry(package.clone()).or_insert(false);
    }
    for line in output.lines() {
        for field in split_inventory_fields(line) {
            let id = normalize_inventory_field(field);
            if expected.contains_key(&id) {
                inventory.insert(id, true);
            }
        }
    }
}

/// WinGet puede adornar la tabla con secuencias ANSI y devuelve `\r` cuando
/// la salida viene de una consola Windows. Normalizar antes de comparar evita
/// que un identificador válido se convierta en un falso «no instalado».
fn split_inventory_fields(line: &str) -> impl Iterator<Item = &str> {
    line.split(|character: char| character.is_whitespace() || character == '|')
        .filter(|field| !field.is_empty())
}

fn normalize_inventory_field(field: &str) -> String {
    strip_terminal_control_sequences(field)
        .trim_matches(|character: char| {
            character == '"'
                || character == '\''
                || character == '`'
                || character == '\r'
                || character == '\u{feff}'
        })
        .to_ascii_lowercase()
}

fn strip_terminal_control_sequences(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(character) = chars.next() {
        if character != '\u{1b}' {
            if !character.is_control() || character == '\t' {
                output.push(character);
            }
            continue;
        }
        match chars.next() {
            Some('[') => {
                // CSI: termina en un byte final de @ a ~.
                for next in chars.by_ref() {
                    if ('@'..='~').contains(&next) {
                        break;
                    }
                }
            }
            Some(']') => {
                // OSC: termina con BEL o con ESC \\.
                let mut escaped = false;
                for next in chars.by_ref() {
                    if next == '\u{7}' || (escaped && next == '\\') {
                        break;
                    }
                    escaped = next == '\u{1b}';
                }
            }
            Some(_) | None => {}
        }
    }
    output
}

/// Detecta una herramienta instalada por Chocolatey aunque el paquete no haya
/// creado un shim global. Algunos paquetes de lenguajes (por ejemplo Elixir)
/// son portables y solo traen sus `.bat` dentro de `lib\\<id>\\tools\\bin`.
///
/// La ruta se añade únicamente al PATH del proceso de WTerminal. Así las
/// pestañas nuevas funcionan sin tocar el registro y cada arranque vuelve a
/// descubrir el paquete de forma determinista.
fn chocolatey_capability_installed(spec: &str) -> DetectionState {
    let mut fields = spec.splitn(2, '|');
    let package = fields.next().unwrap_or_default().trim();
    let command = fields.next().unwrap_or_default().trim();
    if package.is_empty() || command.is_empty() {
        return DetectionState::Missing;
    }

    if command != "__package__" && crate::path_env::is_tool_installed(command) {
        return DetectionState::Installed;
    }
    // NSudo suele venir con WinSlim (`C:\WSCore\Components\Hooks\NSudo`), fuera
    // del PATH y de Chocolatey: la misma búsqueda que usa «Permisos de
    // administrador» evita ofrecer instalarlo otra vez.
    if command.eq_ignore_ascii_case("NSudoLC") && crate::platform::nsudo_path().is_some() {
        return DetectionState::Installed;
    }

    let root = std::env::var_os("ChocolateyInstall")
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_dir())
        // Instalado por WTerminal con «Programas» en la carpeta propia: la
        // variable de máquina aún no ha llegado a este proceso. Esa carpeta
        // la publica la app para lo que lanza (`extra_environment`), no en su
        // propio entorno: sin mirarla, «chocolatey:<paquete>|__package__» no
        // encontraba ningún paquete de la carpeta propia (06-12, suite
        // destructiva: Dart instalado y el panel sin «Desinstalar»).
        .or_else(|| {
            std::env::var_os("WTERMINAL_PROGRAMS")
                .map(std::path::PathBuf::from)
                .or_else(|| {
                    crate::process::extra_environment()
                        .into_iter()
                        .find(|(name, _)| name == "WTERMINAL_PROGRAMS")
                        .map(|(_, value)| std::path::PathBuf::from(value))
                })
                .map(|dir| dir.join("chocolatey"))
                .filter(|path| path.join("lib").is_dir())
        })
        // El `choco.exe` que encuentra el PATH: `<raíz>\bin\choco.exe`.
        .or_else(|| {
            crate::path_env::which("choco")
                .and_then(|exe| exe.parent()?.parent().map(std::path::Path::to_path_buf))
                .filter(|path| path.join("lib").is_dir())
        })
        .or_else(|| {
            crate::platform::host()
                .is_windows()
                .then(|| std::path::PathBuf::from(r"C:\ProgramData\chocolatey"))
        });
    let Some(root) = root else {
        return DetectionState::Missing;
    };
    let lib = root.join("lib");
    let package_dir = lib.join(package);
    let package_dir = if package_dir.is_dir() {
        package_dir
    } else {
        let Ok(entries) = std::fs::read_dir(&lib) else {
            return DetectionState::Missing;
        };
        let Some(found) = entries.flatten().find(|entry| {
            entry.file_type().is_ok_and(|kind| kind.is_dir())
                && entry
                    .file_name()
                    .to_string_lossy()
                    .eq_ignore_ascii_case(package)
        }) else {
            return DetectionState::Missing;
        };
        found.path()
    };

    if command == "__package__" {
        return DetectionState::Installed;
    }

    let tools = package_dir.join("tools");
    if !tools.is_dir() {
        // Un paquete que ya tiene su carpeta de Chocolatey está instalado aun
        // cuando sea una app gráfica o portable sin un ejecutable conocido.
        return DetectionState::Installed;
    }
    let mut candidates = vec![tools.clone(), tools.join("bin")];
    candidates.retain(|path| path.is_dir());
    for directory in &candidates {
        let value = directory.to_string_lossy();
        crate::path_env::add_to_process_path(&value);
    }
    if crate::path_env::is_tool_installed(command) {
        DetectionState::Installed
    } else {
        // La carpeta del paquete es una fuente de verdad más fiable que el
        // shim: algunos paquetes portables no exponen el binario en PATH,
        // pero sí deben ofrecer actualizar/desinstalar en el panel.
        DetectionState::Installed
    }
}

/// `winget list --id <paquete>` para la comprobación de una herramienta, una
/// vez por paquete y comprobación. Hasta 15 s: justo después de quitar algo,
/// WinGet tardaba más de 5 y el estado se quedaba en «Comprobar» (06-12).
fn winget_targeted_state(package: &str, inventory: &mut WingetInventory) -> DetectionState {
    let key = package.to_ascii_lowercase();
    if let Some(state) = inventory.targeted_packages.get(&key) {
        return *state;
    }
    let state = match crate::process::winget_probe(
        &[
            "list",
            "--id",
            package,
            "-e",
            "--accept-source-agreements",
            "--disable-interactivity",
        ],
        std::time::Duration::from_secs(15),
    ) {
        crate::process::ProbeOutput::Success(output)
            if inventory_has_package_id(&output, package) =>
        {
            DetectionState::Installed
        }
        crate::process::ProbeOutput::Success(_) => DetectionState::Missing,
        crate::process::ProbeOutput::TimedOut => DetectionState::Unknown,
        crate::process::ProbeOutput::Failed | crate::process::ProbeOutput::NotFound => {
            DetectionState::Unknown
        }
    };
    inventory.targeted_packages.insert(key, state);
    state
}

fn winget_capability_installed(spec: &str, inventory: &mut WingetInventory) -> DetectionState {
    let mut fields = spec.splitn(2, '|');
    let package = fields.next().unwrap_or_default().trim();
    let command = fields.next().unwrap_or_default().trim();
    if package.is_empty() || command.is_empty() {
        return DetectionState::Missing;
    }
    if command != "__package__" && crate::path_env::is_tool_installed(command) {
        return DetectionState::Installed;
    }
    if inventory.complete {
        let listed = inventory
            .packages
            .get(&package.to_ascii_lowercase())
            .copied();
        // En la comprobación de una herramienta (pocas acciones), la lista de
        // WinGet puede venir de hace menos de un minuto, sacada mientras la
        // acción aún corría: tras «Desinstalar PostgreSQL», `psql` ya no
        // estaba y la lista guardada lo seguía dando por instalado (06-12,
        // build 114). Si su programa no aparece, se pregunta por ese paquete.
        if listed == Some(true) && inventory.targeted_allowed && command != "__package__" {
            return winget_targeted_state(package, inventory);
        }
        return match listed {
            Some(true) => DetectionState::Installed,
            Some(false) => DetectionState::Missing,
            None => DetectionState::Unknown,
        };
    }
    // La consulta global de Chocolatey ya se ha intentado en paralelo. Solo
    // una coincidencia prueba que el paquete está presente; una ausencia no
    // demuestra que no exista en WinGet, por eso se conserva como Unknown y
    // evita relanzar el mismo proceso para cada acción.
    if inventory.chocolatey_checked {
        if inventory.targeted_allowed {
            return winget_targeted_state(package, inventory);
        }
        if inventory
            .chocolatey_packages
            .get(&package.to_ascii_lowercase())
            .copied()
            .unwrap_or(false)
        {
            return DetectionState::Installed;
        }
        return DetectionState::Unknown;
    }
    // No fijar `--source winget`: instalaciones registradas por otro
    // origen (o por una versión anterior del catálogo) siguen siendo
    // instalaciones válidas y deben ocultar «Instalar». La consulta
    // con fuente se conserva como respaldo para versiones antiguas de
    // WinGet que exigen ese filtro al usar `-e`.
    let mut timed_out = false;
    let mut failed = false;
    let all_sources = crate::process::winget_probe(
        &[
            "list",
            "--id",
            package,
            "-e",
            "--accept-source-agreements",
            "--disable-interactivity",
        ],
        std::time::Duration::from_secs(12),
    );
    match all_sources {
        crate::process::ProbeOutput::Success(output)
            if inventory_has_package_id(&output, package) =>
        {
            return DetectionState::Installed;
        }
        crate::process::ProbeOutput::TimedOut => timed_out = true,
        crate::process::ProbeOutput::Failed => failed = true,
        _ => {}
    }
    let from_winget = crate::process::winget_probe(
        &[
            "list",
            "--id",
            package,
            "-e",
            "--source",
            "winget",
            "--accept-source-agreements",
            "--disable-interactivity",
        ],
        std::time::Duration::from_secs(12),
    );
    match from_winget {
        crate::process::ProbeOutput::Success(output)
            if inventory_has_package_id(&output, package) =>
        {
            return DetectionState::Installed;
        }
        crate::process::ProbeOutput::TimedOut => timed_out = true,
        crate::process::ProbeOutput::Failed => failed = true,
        _ => {}
    }
    // Algunos instaladores corporativos aparecen en Chocolatey pero
    // no en WinGet. Su inventario local es una fuente de verdad igual
    // de válida para el catálogo de aplicaciones de escritorio.
    let result = match crate::process::output_text_probe(
        "choco",
        &["list", "--local-only", "--exact", package, "--limit-output"],
        std::time::Duration::from_secs(12),
    ) {
        crate::process::ProbeOutput::Success(output)
            if inventory_has_package_id(&output, package) =>
        {
            DetectionState::Installed
        }
        crate::process::ProbeOutput::TimedOut => DetectionState::Unknown,
        crate::process::ProbeOutput::Success(_)
        | crate::process::ProbeOutput::Failed
        | crate::process::ProbeOutput::NotFound => DetectionState::Missing,
    };
    let result = if (timed_out || failed) && result == DetectionState::Missing {
        DetectionState::Unknown
    } else {
        result
    };
    if result == DetectionState::Installed {
        inventory
            .packages
            .insert(package.to_ascii_lowercase(), true);
    }
    result
}

fn filter_available_actions(actions: Vec<InstallAction>) -> Vec<InstallAction> {
    check_actions(actions, DetectionDepth::Full)
}

/// Las acciones del catálogo cuyo id, nombre o grupo casan con todas las
/// palabras de `query` (sin tildes ni mayúsculas): id y nombre, hasta `limit`.
/// Para `wterminal --ctl acciones <texto>` (14-11): la lista que enseñó el
/// panel si la hay; si no, el catálogo sin sondear (no ejecuta nada).
pub fn search_actions(state: &AppState, query: &str, limit: usize) -> Vec<(String, String)> {
    let t = Translator::new(&crate::i18n::active_language());
    let actions = current_install_actions(state).unwrap_or_else(|| {
        let context = install_context(state.inventory().pkg_manager, DetectionDepth::Catalog);
        install_actions::get_install_actions(&context, &t)
    });
    matching_actions(&actions, query, limit)
}

fn matching_actions(actions: &[InstallAction], query: &str, limit: usize) -> Vec<(String, String)> {
    let fold = |text: &str| -> String {
        text.to_lowercase()
            .chars()
            .map(|c| match c {
                'á' | 'à' | 'ä' | 'â' => 'a',
                'é' | 'è' | 'ë' | 'ê' => 'e',
                'í' | 'ì' | 'ï' | 'î' => 'i',
                'ó' | 'ò' | 'ö' | 'ô' => 'o',
                'ú' | 'ù' | 'ü' | 'û' => 'u',
                'ñ' => 'n',
                other => other,
            })
            .collect()
    };
    let words: Vec<String> = query.split_whitespace().map(fold).collect();
    actions
        .iter()
        .filter(|action| {
            let haystack = fold(&format!("{} {} {}", action.id, action.label, action.group));
            words.iter().all(|word| haystack.contains(word.as_str()))
        })
        .take(limit)
        .map(|action| (action.id.clone(), action.label.clone()))
        .collect()
}

/// Ids de todas las acciones «Instalar» con sonda propia del catálogo de este
/// sistema, sin filtrar ni sondear (barato: no ejecuta nada ni entra en WSL).
/// `store_adopt` las compara con la lista completa guardada: una que falta en
/// ella es una que su sonda dio por instalada, porque el filtro la quita
/// (`DetectionState::Installed => return None`). Con el contexto de catálogo
/// faltan las acciones de WSL: nunca se exportan, y nada sale como instalado
/// sin estarlo.
/// El catálogo con su texto y sus órdenes, sin mirar qué hay instalado.
pub(super) fn structural_catalog(t: &Translator) -> Vec<InstallAction> {
    let context = install_context(
        crate::environments::detect_pkg_manager(),
        DetectionDepth::Catalog,
    );
    install_actions::get_install_actions(&context, t)
}

pub fn probed_install_ids(pkg_manager: Option<String>) -> Vec<String> {
    let t = Translator::new(&crate::i18n::active_language());
    let context = install_context(pkg_manager, DetectionDepth::Catalog);
    let mut ids: Vec<String> = install_actions::get_install_actions(&context, &t)
        .into_iter()
        .filter(|action| is_install_action(action) && action.check_cmd.is_some())
        .map(|action| action.id)
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

/// Las acciones de desinstalar del catálogo, sin sondear nada: las que usa el
/// desinstalador (`first_run`), sin la app abierta.
pub fn uninstallers() -> Vec<InstallAction> {
    let t = Translator::new(&crate::i18n::active_language());
    let context = install_context(
        crate::environments::detect_pkg_manager(),
        DetectionDepth::Catalog,
    );
    install_actions::get_install_actions(&context, &t)
        .into_iter()
        .filter(|action| action.id.ends_with("-uninstall"))
        .collect()
}

/// Hace una acción fuera de una pestaña, sin ventana, y espera. Devuelve su
/// código de salida (1 si no arranca) y deja en el registro lo que dijo.
pub fn run_to_end(action: &InstallAction) -> i32 {
    let line = encoded_powershell_command(&cmd_powershell_script(&powershell_step(action)));
    let mut words = line.split(' ');
    let output = crate::process::hidden_command(words.next().unwrap_or_default())
        .args(words)
        .output();
    match output {
        Ok(output) => {
            let code = output.status.code().unwrap_or(1);
            log_info!(
                "Desinstalación: programa quitado con su acción",
                serde_json::json!({
                    "action": action.id,
                    "code": code,
                    "output": String::from_utf8_lossy(&output.stdout).trim(),
                })
            );
            code
        }
        Err(error) => {
            log_warn!(
                "Desinstalación: no se pudo lanzar la acción",
                serde_json::json!({ "action": action.id, "error": error.to_string() })
            );
            1
        }
    }
}

/// Comprueba un paquete de ecosistema sin instalar ni modificar nada.
///
/// Formato: `ecosystem:<gestor>|<programa>|<paquetes>`. Los nombres vienen del
/// catálogo estático, no de entrada del usuario, por lo que se pueden pasar
/// como argumentos separados al proceso. Cada gestor tiene su propia fuente de
/// verdad; mirar solo el PATH no sirve para paquetes Python, npm o Composer.
fn ecosystem_capability_installed(
    spec: &str,
    inventory: &mut HashMap<String, crate::process::ProbeOutput>,
) -> DetectionState {
    let mut fields = spec.splitn(3, '|');
    let manager = fields.next().unwrap_or_default();
    let program = fields.next().unwrap_or_default();
    let packages = fields.next().unwrap_or_default();
    let timeout = std::time::Duration::from_secs(10);

    // `prefetch_ecosystem_inventory` comprueba una vez el runtime que alimenta
    // cada gestor. Si no existe, no debemos volver a lanzar `python -m pip`,
    // `luarocks show`, etc.: algunos alias de Windows permanecen abiertos y
    // convierten todas las acciones de la familia en «Comprobar» por timeout.
    if !program.is_empty()
        && matches!(
            inventory.get(&format!("__program|{program}")),
            Some(crate::process::ProbeOutput::NotFound)
        )
    {
        return DetectionState::Missing;
    }

    let cached = |key: String,
                  program: &str,
                  args: &[&str],
                  inventory: &mut HashMap<String, crate::process::ProbeOutput>|
     -> crate::process::ProbeOutput {
        inventory
            .entry(key)
            .or_insert_with(|| crate::process::output_text_probe(program, args, timeout))
            .clone()
    };

    let matches = |probe: crate::process::ProbeOutput, predicate: &dyn Fn(&str) -> bool| match probe
    {
        crate::process::ProbeOutput::Success(output) => {
            if predicate(&output) {
                DetectionState::Installed
            } else {
                DetectionState::Missing
            }
        }
        crate::process::ProbeOutput::TimedOut => DetectionState::Unknown,
        // El gestor respondió y terminó con error: no hay inventario válido
        // que confirme el paquete. Solo un timeout conserva «desconocido»;
        // de lo contrario las acciones de ciclo de vida se quedarían para
        // siempre en «Comprobar» aunque el gestor sí esté disponible.
        crate::process::ProbeOutput::Failed => DetectionState::Missing,
        crate::process::ProbeOutput::NotFound => DetectionState::Missing,
    };

    match manager {
        "pip" => matches(
            cached(
                format!("pip|{program}"),
                program,
                &["-m", "pip", "list", "--format=freeze"],
                inventory,
            ),
            &|output| {
                packages.split_whitespace().all(|package| {
                    let base = package.split('[').next().unwrap_or(package);
                    output.lines().any(|line| {
                        line.split(['=', '<', '>', '!'])
                            .next()
                            .unwrap_or_default()
                            .replace('_', "-")
                            .eq_ignore_ascii_case(&base.replace('_', "-"))
                    })
                })
            },
        ),
        "npm" => matches(
            cached(
                format!("npm|{program}"),
                program,
                &["root", "-g"],
                inventory,
            ),
            &|output| npm_global_root_has_packages(output, packages),
        ),
        "cargo" => matches(
            cached(
                "cargo|cargo".to_string(),
                "cargo",
                &["install", "--list"],
                inventory,
            ),
            &|output| {
                output
                    .lines()
                    .any(|line| line.split_whitespace().next() == Some(packages))
            },
        ),
        "path" => {
            if crate::path_env::is_tool_installed(packages) {
                DetectionState::Installed
            } else {
                DetectionState::Missing
            }
        }
        "composer" if !composer_has_global_packages() => DetectionState::Missing,
        "composer" => matches(
            cached(
                "composer|composer".to_string(),
                "composer",
                &["global", "show", "--no-interaction", "--name-only"],
                inventory,
            ),
            &|output| output.lines().any(|line| line.trim() == packages),
        ),
        "gem" => {
            let listed = cached(
                "gem|gem".to_string(),
                "gem",
                &["list", "--local"],
                inventory,
            );
            let detected = matches(listed, &|output| {
                output.lines().any(|line| {
                    line.trim()
                        .split(|character: char| character.is_whitespace() || character == '(')
                        .next()
                        .is_some_and(|name| name.eq_ignore_ascii_case(packages))
                })
            });
            if detected != DetectionState::Missing {
                detected
            } else {
                // RubyGems puede imprimir una lista distinta cuando la app
                // hereda un GEM_HOME de usuario. La API de Ruby consulta las
                // mismas rutas efectivas y evita volver a ofrecer una gema
                // que ya existe aunque el formato de `gem list` cambie.
                match crate::process::output_text_probe(
                    "ruby",
                    &[
                        "-rrubygems",
                        "-e",
                        "exit(Gem::Specification.find_all_by_name(ARGV.fetch(0)).empty? ? 1 : 0)",
                        packages,
                    ],
                    std::time::Duration::from_secs(5),
                ) {
                    crate::process::ProbeOutput::Success(_) => DetectionState::Installed,
                    crate::process::ProbeOutput::TimedOut => DetectionState::Unknown,
                    crate::process::ProbeOutput::Failed | crate::process::ProbeOutput::NotFound => {
                        detected
                    }
                }
            }
        }
        "dotnet" => matches(
            cached(
                "dotnet|dotnet".to_string(),
                "dotnet",
                &["tool", "list", "--global"],
                inventory,
            ),
            &|output| inventory_has_package(output, packages),
        ),
        "mix" => {
            let archive = matches(
                cached(
                    "mix-archive|mix".to_string(),
                    "mix",
                    &["archive"],
                    inventory,
                ),
                &|output| output.contains(packages),
            );
            if archive == DetectionState::Installed || mix_archive_on_disk(packages) {
                DetectionState::Installed
            } else {
                let script = matches(
                    cached(
                        "mix-escripts|mix".to_string(),
                        "mix",
                        &["escript"],
                        inventory,
                    ),
                    &|output| output.contains(packages),
                );
                match (archive, script) {
                    (DetectionState::Installed, _) | (_, DetectionState::Installed) => {
                        DetectionState::Installed
                    }
                    (DetectionState::Unknown, _) | (_, DetectionState::Unknown) => {
                        DetectionState::Unknown
                    }
                    _ => DetectionState::Missing,
                }
            }
        }
        "dart" => matches(
            cached(
                "dart|dart".to_string(),
                "dart",
                &["pub", "global", "list"],
                inventory,
            ),
            &|output| output.lines().any(|line| line.starts_with(packages)),
        ),
        "luarocks" => matches(
            cached(
                "luarocks|luarocks".to_string(),
                "luarocks",
                &["list", "--porcelain"],
                inventory,
            ),
            &|output| inventory_has_package(output, packages),
        ),
        // `cabal list --installed` solo ve la base de paquetes de GHC: lo que
        // deja `cabal install` (v2) en su `installdir` no aparece y HLint,
        // Ormolu o Fourmolu nunca se veían instalados (29-11, VM nueva). Se
        // mira antes el ejecutable, en el PATH o en ese `installdir`.
        "cabal" if cabal_executable_installed(packages) => DetectionState::Installed,
        "cabal" => matches(
            cached(
                format!("cabal|{packages}"),
                "cabal",
                &["list", "--installed", packages],
                inventory,
            ),
            &|output| output.contains(packages),
        ),
        _ => DetectionState::Missing,
    }
}

/// Una variable como la ve una sonda: la del proceso o, si no, la de la
/// carpeta propia que `hidden_command` le añade.
fn probe_env(name: &str) -> Option<std::path::PathBuf> {
    std::env::var_os(name)
        .map(std::path::PathBuf::from)
        .or_else(|| {
            crate::process::extra_environment()
                .into_iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| std::path::PathBuf::from(value))
        })
        .filter(|path| !path.as_os_str().is_empty())
}

/// `composer global show` termina con error si nunca se ha instalado nada
/// global: no hay `composer.json` en su carpeta.
fn composer_has_global_packages() -> bool {
    let config = |name: &str| std::env::var_os(name).map(std::path::PathBuf::from);
    let homes = match probe_env("COMPOSER_HOME") {
        Some(home) => vec![home],
        None if cfg!(windows) => config("APPDATA")
            .map(|dir| dir.join("Composer"))
            .into_iter()
            .collect(),
        None => vec![
            config("XDG_CONFIG_HOME")
                .unwrap_or_else(|| crate::paths::home_dir().join(".config"))
                .join("composer"),
            crate::paths::home_dir().join(".composer"),
        ],
    };
    homes
        .iter()
        .any(|home| home.join("composer.json").is_file())
}

/// Un archivo de Mix en su carpeta (`MIX_ARCHIVES`, `MIX_HOME\archives` o
/// `~\.mix\archives`): `<paquete>-<versión>`. `mix archive` de Elixir 1.20 no
/// listaba los que ya estaban ahí y Phoenix y Nerves nunca se veían
/// instalados (29-11, VM nueva).
fn mix_archive_on_disk(package: &str) -> bool {
    let dir = probe_env("MIX_ARCHIVES").unwrap_or_else(|| {
        probe_env("MIX_HOME")
            .unwrap_or_else(|| crate::paths::home_dir().join(".mix"))
            .join("archives")
    });
    mix_archive_in(&dir, package)
}

fn mix_archive_in(dir: &Path, package: &str) -> bool {
    let prefix = format!("{package}-");
    std::fs::read_dir(dir)
        .map(|entries| {
            entries.filter_map(Result::ok).any(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name == package || name.starts_with(&prefix)
            })
        })
        .unwrap_or(false)
}

/// El ejecutable de un paquete de Cabal: en el PATH, o en el `installdir` de
/// siempre (`CABAL_DIR\bin`, o `%APPDATA%\cabal\bin` / `~/.cabal/bin`).
fn cabal_executable_installed(package: &str) -> bool {
    if crate::path_env::is_tool_installed(package) {
        return true;
    }
    let dir = probe_env("CABAL_DIR")
        .map(|dir| dir.join("bin"))
        .or_else(|| {
            if cfg!(windows) {
                std::env::var_os("APPDATA")
                    .map(|appdata| Path::new(&appdata).join("cabal").join("bin"))
            } else {
                Some(crate::paths::home_dir().join(".cabal").join("bin"))
            }
        });
    dir.is_some_and(|dir| {
        let name = if cfg!(windows) {
            format!("{package}.exe")
        } else {
            package.to_string()
        };
        dir.join(name).is_file()
    })
}

fn inventory_has_package(output: &str, package: &str) -> bool {
    output.lines().any(|line| {
        line.split_whitespace()
            .next()
            .is_some_and(|name| name.eq_ignore_ascii_case(package))
    })
}

/// Comprueba paquetes npm sin pedir a npm que recorra todos sus metadatos.
/// `npm root -g` devuelve una única ruta; resolver cada nombre debajo de ella
/// cubre también paquetes con scope (`@scope/name`) y no ejecuta código del
/// paquete. Se conserva la lectura JSON para aceptar cachés creadas por
/// versiones anteriores de la aplicación.
fn npm_global_root_has_packages(output: &str, packages: &str) -> bool {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(output) {
        if let Some(dependencies) = value
            .get("dependencies")
            .and_then(serde_json::Value::as_object)
        {
            return packages
                .split_whitespace()
                .all(|package| dependencies.contains_key(npm_package_name(package)));
        }
    }
    let Some(root) = output.lines().map(str::trim).find(|line| !line.is_empty()) else {
        return false;
    };
    let root = Path::new(root);
    packages
        .split_whitespace()
        .all(|package| root.join(npm_package_name(package)).exists())
}

/// El nombre de un paquete npm sin su versión: `typescript@5.9.3` deja su
/// carpeta como `typescript`, y `@nestjs/cli@11` como `@nestjs/cli`. Con la
/// versión, «TypeScript + ts-node» buscaba `typescript@5.9.3` en la raíz
/// global y nunca se veía instalado (28-11, VM nueva).
fn npm_package_name(spec: &str) -> &str {
    let scoped = usize::from(spec.starts_with('@'));
    match spec[scoped..].find('@') {
        Some(at) => &spec[..scoped + at],
        None => spec,
    }
}

/// WinGet y Chocolatey imprimen tablas con columnas distintas según la
/// versión, el idioma y el origen del paquete. El identificador puede estar
/// en cualquier columna; exigir una coincidencia exacta evita confundirlo con
/// otro paquete que solo comparte un prefijo.
fn inventory_has_package_id(output: &str, package: &str) -> bool {
    let package = package.to_ascii_lowercase();
    output.lines().any(|line| {
        split_inventory_fields(line).any(|field| normalize_inventory_field(field) == package)
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallList {
    pub actions: Vec<InstallAction>,
    /// `true` solo cuando todas las sondas de la pasada están terminadas.
    /// El frontend no debe presentar un catálogo estructural como si fuera
    /// el inventario confirmado.
    #[serde(default)]
    pub complete: bool,
}

/// Decide qué acciones deben viajar juntas cuando se comprueba una entrada.
/// Las acciones sin `subgroup` son filas independientes aunque compartan el
/// valor nulo; solo una familia declarada explícitamente puede agrupar varias
/// acciones de ciclo de vida.
fn belongs_to_install_family(anchor: &InstallAction, candidate: &InstallAction) -> bool {
    if anchor.subgroup.is_none() {
        return candidate.id == anchor.id;
    }
    candidate.subgroup == anchor.subgroup
        && (anchor.subgroup_item.is_none() || candidate.subgroup_item == anchor.subgroup_item)
}

fn install_status_cache_path() -> std::path::PathBuf {
    crate::paths::user_data_dir().join("install-actions-cache.json")
}

fn install_snapshot_cache_path() -> std::path::PathBuf {
    crate::paths::user_data_dir().join("install-actions-snapshot.json")
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct CachedInstallStatus {
    id: String,
    installed: Option<bool>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct CachedInstallSnapshot {
    schema: u8,
    /// Los ajustes con los que se escribió ([`action_inputs`]).
    #[serde(default)]
    inputs: String,
    /// Qué programa lo escribió ([`install_snapshot_build`]).
    #[serde(default)]
    build: String,
    actions: Vec<InstallAction>,
}

/// La instantánea guarda las acciones ENTERAS, órdenes incluidas. Sin saber
/// qué programa la escribió, una build nueva seguía ejecutando las órdenes de
/// la anterior: la 82 instaló VirtualBox con la orden del 21-11 por la mañana
/// (con `--location`, que su instalador rechaza), aunque el arreglo ya iba en
/// el programa (Romen, 22-11). Cada build distinta la descarta y la rehace.
const INSTALL_SNAPSHOT_SCHEMA: u8 = 3;

/// Los ajustes que van escritos dentro de las acciones: el idioma de sus
/// textos, lo que se salta «Actualizar todo» y la carpeta de proyectos.
fn action_inputs() -> String {
    [
        crate::i18n::active_language(),
        crate::preferences::current().package_update_all_skip,
        crate::preferences::current().update_reinstall.to_string(),
        crate::github::projects_folder(),
    ]
    .join("\u{1f}")
}

/// Las acciones escritas de nuevo con el estado que ya se había detectado.
fn with_known_status(fresh: Vec<InstallAction>, known: Vec<InstallAction>) -> Vec<InstallAction> {
    let mut fresh: std::collections::HashMap<String, InstallAction> = fresh
        .into_iter()
        .map(|action| (action.id.clone(), action))
        .collect();
    known
        .into_iter()
        .map(|old| match fresh.remove(&old.id) {
            Some(action) => InstallAction {
                installed: old.installed,
                detection_status: old.detection_status,
                ..action
            },
            None => old,
        })
        .collect()
}

/// Lo que enseñó el panel, con los ajustes de ahora. Hasta el 27-12, cambiar
/// de idioma o quitar un origen de «Actualizar todo» no se notaba hasta
/// repetir la detección: se seguían enseñando y ejecutando las guardadas.
pub fn current_install_actions(state: &AppState) -> Option<Vec<InstallAction>> {
    let known = state.install_actions()?;
    let inputs = action_inputs();
    if state.install_actions_inputs() == inputs {
        return Some(known);
    }
    let complete = state.install_actions_complete();
    let t = Translator::new(&crate::i18n::active_language());
    let context = install_context(state.inventory().pkg_manager, DetectionDepth::Full);
    let fresh = install_actions::get_install_actions(&context, &t)
        .into_iter()
        .map(|action| action.translated(&t.language))
        .collect();
    let actions = with_known_status(fresh, known);
    state.remember_install_actions(&actions, complete, &inputs);
    if complete {
        write_install_snapshot(&actions, &inputs);
    }
    Some(actions)
}

/// Sello del programa en marcha: tamaño y fecha del ejecutable. Cambia con
/// cada compilación; el número de versión (1.0.0) no.
fn install_snapshot_build() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|exe| std::fs::metadata(exe).ok())
        .map(|meta| {
            let modified = meta
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|age| age.as_secs())
                .unwrap_or_default();
            format!("{}-{}-{modified}", env!("CARGO_PKG_VERSION"), meta.len())
        })
        .unwrap_or_default()
}

/// ¿Vale esta instantánea para el programa de ahora?
fn install_snapshot_usable(snapshot: &CachedInstallSnapshot, build: &str) -> bool {
    snapshot.schema == INSTALL_SNAPSHOT_SCHEMA && !build.is_empty() && snapshot.build == build
}

fn read_install_snapshot() -> Option<CachedInstallSnapshot> {
    let text = std::fs::read_to_string(install_snapshot_cache_path()).ok()?;
    let snapshot = serde_json::from_str::<CachedInstallSnapshot>(&text).ok()?;
    if !install_snapshot_usable(&snapshot, &install_snapshot_build()) {
        crate::log_info!(
            "Catálogo guardado de otra build: se rehace",
            serde_json::json!({ "build": snapshot.build, "schema": snapshot.schema })
        );
        let _ = std::fs::remove_file(install_snapshot_cache_path());
        return None;
    }
    (!snapshot.actions.is_empty()).then_some(snapshot)
}

fn write_install_snapshot(actions: &[InstallAction], inputs: &str) {
    if actions.is_empty()
        || actions
            .iter()
            .any(|action| action.detection_status.is_some())
    {
        return;
    }
    let path = install_snapshot_cache_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let snapshot = CachedInstallSnapshot {
        schema: INSTALL_SNAPSHOT_SCHEMA,
        inputs: inputs.to_string(),
        build: install_snapshot_build(),
        actions: actions.to_vec(),
    };
    if let Ok(text) = serde_json::to_string(&snapshot) {
        let _ = std::fs::write(path, text);
    }
}

fn read_install_status_cache() -> Vec<CachedInstallStatus> {
    std::fs::read_to_string(install_status_cache_path())
        .ok()
        .and_then(|text| serde_json::from_str::<Vec<CachedInstallStatus>>(&text).ok())
        .unwrap_or_default()
}

fn write_install_status_cache(actions: &[InstallAction]) {
    let path = install_status_cache_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let statuses: Vec<CachedInstallStatus> = actions
        .iter()
        .filter(|action| action.detection_status.is_none())
        .map(|action| CachedInstallStatus {
            id: action.id.clone(),
            installed: action.installed,
        })
        .collect();
    write_cached_install_statuses(&statuses);
}

fn write_cached_install_statuses(statuses: &[CachedInstallStatus]) {
    let path = install_status_cache_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string(statuses) {
        let _ = std::fs::write(path, text);
    }
}

fn install_family_key(action: &InstallAction) -> Option<String> {
    action.subgroup.as_ref().map(|subgroup| {
        format!(
            "{}\u{1f}{}\u{1f}{}",
            action.group,
            subgroup,
            action.subgroup_item.as_deref().unwrap_or_default()
        )
    })
}

fn overlay_cached_statuses_with_cache(
    mut list: InstallList,
    cache: Vec<CachedInstallStatus>,
) -> InstallList {
    let cached = cache
        .into_iter()
        .map(|action| (action.id.clone(), action))
        .collect::<std::collections::HashMap<_, _>>();
    // El estado persistente debe ser coherente por familia. Una caché antigua
    // podía conservar «Actualizar»/«Desinstalar» como instaladas mientras la
    // acción base seguía en «Comprobar», una combinación imposible.
    let mut family_state = std::collections::HashMap::<String, Option<bool>>::new();
    for action in &list.actions {
        if !is_install_action(action) {
            continue;
        }
        let Some(key) = install_family_key(action) else {
            continue;
        };
        let Some(previous) = cached.get(&action.id) else {
            family_state.entry(key).or_insert(None);
            continue;
        };
        let Some(installed) = previous.installed else {
            family_state.entry(key).or_insert(None);
            continue;
        };
        family_state
            .entry(key)
            .and_modify(|state| {
                if state.is_some() && *state != Some(installed) {
                    *state = None;
                }
            })
            .or_insert(Some(installed));
    }

    let mut normalized = Vec::with_capacity(list.actions.len());
    for mut action in list.actions {
        let family = install_family_key(&action)
            .and_then(|key| family_state.get(&key).copied().map(|state| (key, state)));
        if let Some((_key, state)) = family {
            match state {
                // La base falta: solo se ofrece instalar; las operaciones que
                // requieren una instalación confirmada no son aplicables.
                Some(false) if !is_install_action(&action) => continue,
                // La base existe: el botón «Instalar» ya no debe sobrevivir a
                // una caché confirmada como instalada.
                Some(true) if is_install_action(&action) => continue,
                // Sin confirmación coherente, se descarta la caché de la
                // familia completa y el usuario puede comprobarla al abrirla.
                None => {
                    action.installed = None;
                    action.detection_status = Some(DetectionStatus::Unknown);
                    normalized.push(action);
                    continue;
                }
                Some(_) => {}
            }
        }
        if let Some(previous) = cached.get(&action.id) {
            action.installed = previous.installed;
            action.detection_status = None;
        }
        normalized.push(action);
    }
    list.actions = normalized;
    list
}

/// Catálogo navegable sin sondas. Se puede pintar inmediatamente; los
/// estados desconocidos se resuelven cuando se abre una herramienta concreta.
#[tauri::command(async)]
pub fn install_catalog(state: State<'_, Arc<AppState>>) -> InstallList {
    if let Some(snapshot) = read_install_snapshot() {
        state.remember_install_actions(&snapshot.actions, true, &snapshot.inputs);
        let actions = current_install_actions(&state).unwrap_or(snapshot.actions);
        log_catalog_delivery("snapshot", &actions);
        return InstallList {
            actions,
            complete: true,
        };
    }
    // En el primer arranque la precarga puede seguir sondeando WSL, Docker y
    // los gestores de paquetes. Esperar aquí evita presentar un catálogo
    // estructural (sin WSL ni sus distribuciones) y que la misma ventana
    // cambie al pulsar «Repetir detección». Los arranques posteriores usan el
    // snapshot anterior y no pasan por esta espera.
    if let Some(actions) = state
        .wait_for_install_prefetch_start(std::time::Duration::from_secs(10))
        .and_then(|_| current_install_actions(&state))
    {
        log_catalog_delivery("precarga", &actions);
        return InstallList {
            actions,
            complete: true,
        };
    }
    let inventory = state.inventory();
    // El archivo persistente es la base entre arranques. La precarga completa
    // puede estar disponible en memoria, pero no debe hacer que el primer
    // pintado dependa de que las sondas lentas hayan terminado justo en ese
    // instante. Las comprobaciones frescas quedan para la entrada concreta o
    // para «Repetir detección».
    let catalog = build_list(&state, inventory, DetectionDepth::Catalog);
    let cached = read_install_status_cache();
    if !cached.is_empty() {
        let mut result = overlay_cached_statuses_with_cache(catalog, cached);
        result.complete = false;
        log_catalog_delivery("estructura+cache", &result.actions);
        return result;
    }
    catalog
}

/// Comprueba solamente la herramienta que acaba de abrirse. Las acciones de
/// una misma familia se devuelven juntas para que instalar/actualizar/
/// desinstalar cambien de estado de forma coherente, sin escanear el resto.
#[tauri::command(async)]
pub fn install_check(state: State<'_, Arc<AppState>>, action_id: String) -> InstallList {
    let started = std::time::Instant::now();
    // Comprobar una herramienta es pedir su estado de ahora. Las búsquedas
    // del PATH se guardan un minuto (`path_env::which`), y la acción que la
    // quita o la pone acaba después de que `install_run` limpie lo guardado:
    // al abrir su apartado justo antes de pulsar «Desinstalar Ant», la
    // comprobación de después seguía viendo `ant` y volvía a ofrecer quitarlo
    // (05-12, acciones de administrador de verdad). Son pocas búsquedas.
    // Y el PATH y las carpetas de programas, al día: la acción acaba después
    // de que `install_run` los refrescara al empezar, y tras «Desinstalar
    // Nim» la app seguía encontrando `nim` (06-12).
    crate::path_env::refresh_system_path();
    crate::packages::program_paths::refresh();
    crate::path_env::clear_which_cache();
    let inventory = state.inventory();
    let context = install_context(inventory.pkg_manager.clone(), DetectionDepth::Catalog);
    let t = Translator::new(&crate::i18n::active_language());
    let catalog = install_actions::get_install_actions(&context, &t);
    let Some(anchor) = catalog
        .iter()
        .find(|action| action.id == action_id)
        .cloned()
    else {
        return InstallList {
            actions: Vec::new(),
            complete: true,
        };
    };
    let related: Vec<InstallAction> = catalog
        .into_iter()
        .filter(|action| belongs_to_install_family(&anchor, action))
        .collect();
    let checked: Vec<InstallAction> = check_actions(related, DetectionDepth::Full)
        .into_iter()
        .map(|action| action.translated(&t.language))
        .collect();
    let mut cache = read_install_status_cache();
    cache.retain(|cached| {
        !checked
            .iter()
            .any(|action: &InstallAction| action.id == cached.id)
    });
    cache.extend(
        checked
            .iter()
            .filter(|action| action.detection_status.is_none())
            .map(|action| CachedInstallStatus {
                id: action.id.clone(),
                installed: action.installed,
            }),
    );
    write_cached_install_statuses(&cache);
    let unknown_after = checked
        .iter()
        .filter(|action| action.detection_status.is_some())
        .count();
    let elapsed = started.elapsed();
    if elapsed >= std::time::Duration::from_secs(1) || unknown_after > 0 {
        log_info!(
            "Familia de Dependencias comprobada",
            serde_json::json!({
                "actionId": action_id,
                "source": detection_source(&anchor),
                "actions": checked.len(),
                "unknownAfter": unknown_after,
                "durationMs": elapsed.as_millis() as u64,
            })
        );
    }
    InstallList {
        actions: checked,
        complete: true,
    }
}

/// `install:list`: compatibilidad histórica para el frontend. Devuelve solo
/// la estructura del catálogo; las sondas viven en `install_check`.
#[tauri::command(async)]
pub fn install_list(app: AppHandle, state: State<'_, Arc<AppState>>) -> InstallList {
    // Abrir el panel solo construye las tarjetas y sus acciones. Las sondas
    // costosas se reservan para `install_check`, al desplegar una herramienta.
    let _ = app;
    let inventory = state.inventory();
    build_list(&state, inventory, DetectionDepth::Catalog)
}

/// Construye el catálogo una sola vez desde el hilo de precarga del arranque.
/// La función es pública solo para coordinar los módulos internos de Tauri;
/// no se expone como comando al frontend.
pub fn prefetch_install_catalog(state: &AppState, inventory: crate::environments::Inventory) {
    *PREFETCH_ENVIRONMENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(detection_environment());
    let started = std::time::Instant::now();
    let list = build_list(state, inventory, DetectionDepth::Full);
    // La primera detección completa también debe dejar una base reutilizable
    // para el siguiente arranque; de lo contrario el caché solo nacía después
    // de pulsar manualmente el botón de recarga.
    write_install_status_cache(&list.actions);
    write_install_snapshot(&list.actions, &state.install_actions_inputs());
    state.finish_install_prefetch();
    log_info!(
        "Catálogo de dependencias precargado",
        serde_json::json!({ "durationMs": started.elapsed().as_millis() as u64 })
    );
}

/// `install:refresh`: vuelve a detectarlo todo y devuelve la lista al día.
///
/// Lo que se instaló desde este mismo panel dejó su carpeta en el PATH
/// persistente, pero no en el que la app heredó al arrancar. Re-sincronizar el
/// PATH y volver a detectar es lo que hace que el botón "Instalar X"
/// desaparezca en cuanto X existe, sin reiniciar la app; y la herramienta nueva
/// puede aportar entornos propios (dispositivos ADB, contenedores, distros).
#[tauri::command(async)]
pub fn install_refresh(app: AppHandle, state: State<'_, Arc<AppState>>) -> InstallList {
    invalidate_detection_caches();
    let inventory = state.refresh_environments();
    let _ = app.emit("envs-updated", inventory.clone());
    // Si la precarga del arranque sigue trabajando, unirse a ella evita dos
    // pasadas completas simultáneas. Una precarga ya terminada no se
    // reutiliza: devolvía su lista (con los timeouts del arranque) y «Repetir
    // detección» no detectaba nada nuevo, ni siquiera tras instalar algo.
    let current = detection_environment();
    let started = PREFETCH_ENVIRONMENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    if let Some(actions) = state
        .wait_for_running_install_prefetch(std::time::Duration::from_secs(600))
        .and_then(|_| current_install_actions(&state))
    {
        if prefetch_environment_still_valid(started.as_deref(), &current) {
            let list = InstallList {
                actions,
                complete: true,
            };
            write_install_status_cache(&list.actions);
            write_install_snapshot(&list.actions, &state.install_actions_inputs());
            return list;
        }
        // Se guardó otra carpeta propia mientras corría la precarga: sus
        // sondas vieron las variables de antes (`PYTHONUSERBASE`, los `bin`)
        // y no encontraban lo instalado en la nueva. Ya terminada, se detecta
        // de nuevo con el entorno de ahora (28-11, VM nueva: la instalación
        // real del catálogo volvía a instalar 150 paquetes ya instalados).
        log_info!(
            "Precarga descartada: la carpeta propia cambió mientras corría",
            serde_json::json!({})
        );
    }
    let list = build_list(&state, inventory, DetectionDepth::Full);
    write_install_status_cache(&list.actions);
    write_install_snapshot(&list.actions, &state.install_actions_inputs());
    list
}

/// Origen de la sonda que decide el estado de una acción: el prefijo de su
/// comprobación (`winget`, `ecosystem:pip`, `module`…) o `path` si es un
/// ejecutable. Solo se usa en los registros de diagnóstico.
fn detection_source(action: &InstallAction) -> String {
    let source = |command: &str| match command.split_once(':') {
        Some(("ecosystem", rest)) => {
            format!("ecosystem:{}", rest.split('|').next().unwrap_or_default())
        }
        Some(("module", rest)) => format!("module:{}", rest.replace(':', ".")),
        Some((prefix, _)) => prefix.to_string(),
        None => "path".to_string(),
    };
    match (action.check_cmd.as_deref(), action.requires_cmd.as_deref()) {
        (Some(check), Some(requires)) => format!("{} + {}", source(check), source(requires)),
        (Some(command), None) | (None, Some(command)) => source(command),
        (None, None) => "sin-sonda".to_string(),
    }
}

/// Resumen de las acciones sin confirmar para los registros: total, recuento
/// por origen de sonda y algunos identificadores de ejemplo.
fn unknown_summary(
    actions: &[InstallAction],
) -> (
    usize,
    std::collections::BTreeMap<String, usize>,
    Vec<String>,
) {
    let mut by_source = std::collections::BTreeMap::new();
    let mut sample = Vec::new();
    let mut total = 0;
    for action in actions
        .iter()
        .filter(|action| action.detection_status.is_some())
    {
        total += 1;
        *by_source.entry(detection_source(action)).or_insert(0) += 1;
        if sample.len() < 8 {
            sample.push(action.id.clone());
        }
    }
    (total, by_source, sample)
}

fn log_catalog_delivery(source: &str, actions: &[InstallAction]) {
    let (unknown, unknown_by_source, unknown_sample) = unknown_summary(actions);
    log_info!(
        "Catálogo de Dependencias entregado",
        serde_json::json!({
            "source": source,
            "actions": actions.len(),
            "unknown": unknown,
            "unknownBySource": unknown_by_source,
            "unknownSample": unknown_sample,
        })
    );
}

fn build_list(
    state: &AppState,
    inventory: crate::environments::Inventory,
    depth: DetectionDepth,
) -> InstallList {
    let started = std::time::Instant::now();
    let depth_name = match depth {
        DetectionDepth::Fast => "fast",
        DetectionDepth::Full => "full",
        DetectionDepth::Catalog => "catalog",
    };
    let inputs = action_inputs();
    let t = Translator::new(&crate::i18n::active_language());
    if depth == DetectionDepth::Full {
        set_detection_stage(Some("deps.stage.wsl"));
    }
    let context = install_context(inventory.pkg_manager.clone(), depth);
    let actions = check_actions(install_actions::get_install_actions(&context, &t), depth);
    if depth == DetectionDepth::Full {
        set_detection_stage(None);
    }

    // El catálogo se genera en español y se traduce aquí, en la frontera con el
    // frontend: las acciones conservan su id, su comando y su orden, que es lo
    // que el resto del sistema usa para identificarlas.
    let actions: Vec<InstallAction> = actions
        .into_iter()
        // Con el daemon en marcha, arrancarlo ya no es una acción útil.
        .filter(|action| !(inventory.docker_daemon_ready && action.id.starts_with("docker-start-")))
        .map(|action| action.translated(&t.language))
        .collect();

    let (unknown, unknown_by_source, unknown_sample) = unknown_summary(&actions);
    log_info!(
        "Catalogo de acciones preparado",
        serde_json::json!({
            "depth": depth_name,
            "actions": actions.len(),
            "unknown": unknown,
            "unknownBySource": unknown_by_source,
            "unknownSample": unknown_sample,
            "durationMs": started.elapsed().as_millis() as u64,
        })
    );
    state.remember_install_actions(&actions, depth == DetectionDepth::Full, &inputs);
    InstallList {
        actions,
        complete: depth == DetectionDepth::Full,
    }
}

/// Algunas acciones son scripts de PowerShell (cmdlets como
/// `Add-WindowsCapability`, o descargas con `Invoke-WebRequest`). Hay que
/// adaptarlos a la shell activa, y sobre todo evitar que ESA shell expanda las
/// variables (`$dest`, `$env:...`) antes de pasárselas a PowerShell: en
/// PowerShell y en bash, `"$var"` dentro de comillas dobles se interpola, lo que
/// dejaría el script roto. Por eso cada familia usa su propio entrecomillado.
fn wrap_powershell_command(ps_command: &str, kind: ShellKind, transport: Transport) -> String {
    // La barra de progreso de PowerShell (`Add-WindowsCapability`,
    // `Invoke-WebRequest`, `Install-Module`…) se dibuja arriba de la ventana,
    // encima del banner, y al borrarse descolocaba la cabecera, la salida y
    // el prompt de la acción (21-11, «Instalar cliente SSH»). En TODAS las
    // acciones de PowerShell se apaga: el marco ya dice qué se está haciendo.
    let ps_command = format!(
        "{}$ProgressPreference = 'SilentlyContinue'; {ps_command}",
        current_path_prefix()
    );
    let ps_command = ps_command.as_str();
    match kind {
        // Ya estamos en PowerShell. Capturamos errores terminantes para que un
        // `throw` de una acción no cierre la sesión interactiva ni impida que
        // `console_ui::decorate` pinte el resultado de la operación. La
        // preferencia de progreso del usuario se le devuelve al acabar.
        ShellKind::Powershell => format!(
            "$wtProgress = $ProgressPreference; try {{ {ps_command} }} catch {{ Write-Error $_ }} finally {{ $ProgressPreference = $wtProgress }}"
        ),
        // cmd no sabe escapar comillas dentro de comillas: cada `"` del script
        // le cambia el estado y un `|` o un `>` que queda «fuera» parte la
        // línea. La plantilla de WinGet lleva muchas, y «Instalar GitHub CLI»
        // desde una pestaña cmd acababa en «"Out-Null" no se reconoce». El
        // script viaja en un archivo de la carpeta de sesión.
        ShellKind::Cmd => cmd_powershell_command(ps_command, cmd_script_dir().as_deref()),
        // Shells unix sobre Windows (Git Bash, WSL, zsh...): comillas simples,
        // que no interpolan. WSL necesita el sufijo .exe para distinguir el
        // binario de Windows de un comando de Linux.
        _ => {
            let exe = if transport == Transport::Wsl {
                "powershell.exe"
            } else {
                "powershell"
            };
            let quoted = if kind == ShellKind::Fish {
                format!(
                    "'{}'",
                    ps_command.replace('\\', "\\\\").replace('\'', "\\'")
                )
            } else {
                format!("'{}'", ps_command.replace('\'', "'\\''"))
            };
            format!("{exe} -NoProfile -ExecutionPolicy Bypass -Command {quoted}")
        }
    }
}

/// La carpeta de sesión, la misma que cmd conoce como `%WSTERM_UI%`. Las
/// pruebas de unidad no escriben en la real.
/// Las carpetas que la app ve ahora (el PATH persistente al día, las de la
/// carpeta propia y las de los programas que su instalador deja fuera del
/// PATH), en `path.txt` de la carpeta de sesión, y la línea de PowerShell que
/// añade al final del PATH de la acción las que le falten. Una pestaña guarda
/// el PATH con el que arrancó: tras instalar PostgreSQL, su «Ver versión» en la
/// misma pestaña daba «psql no se reconoce» aunque la app ya lo encontraba
/// (06-12, build 113). Al final, para no tapar nada de lo que la pestaña ya
/// encuentra. Sin carpeta de sesión (pruebas), nada.
fn current_path_prefix() -> String {
    let Some(dir) = cmd_script_dir() else {
        return String::new();
    };
    let path = crate::process::path_with_extra(&std::env::var("PATH").unwrap_or_default());
    let file = dir.join("path.txt");
    let lines: Vec<&str> = path
        .split(crate::path_env::path_separator())
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .collect();
    if std::fs::write(&file, lines.join("\r\n")).is_err() {
        return String::new();
    }
    path_refresh_snippet(&file.to_string_lossy())
}

/// La línea de PowerShell que añade al PATH de la acción las carpetas de
/// `file` que le falten.
fn path_refresh_snippet(file: &str) -> String {
    format!(
        "$wtPathFile = '{}'; if (Test-Path -LiteralPath $wtPathFile) {{ $wtHave = $env:Path -split ';'; foreach ($wtDir in Get-Content -LiteralPath $wtPathFile) {{ if ($wtDir -and $wtHave -notcontains $wtDir) {{ $env:Path = $env:Path.TrimEnd(';') + ';' + $wtDir }} }} }}; ",
        file.replace('\'', "''")
    )
}

fn cmd_script_dir() -> Option<std::path::PathBuf> {
    if cfg!(test) {
        None
    } else {
        crate::session_files::dir()
    }
}

static CMD_PS_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// El script tal cual, con el mismo veredicto que en una pestaña PowerShell
/// (`console_ui`: éxito si `$?` y `$LASTEXITCODE` es 0). cmd solo mira
/// `if errorlevel 1`, que no ve los códigos negativos de WinGet: un fallo sale
/// siempre con un código positivo.
fn cmd_powershell_script(ps_command: &str) -> String {
    format!(
        "$global:LASTEXITCODE = 0\r\n{ps_command}\r\n$wstermOk = $? -and ($LASTEXITCODE -eq 0)\r\nif ($wstermOk) {{ exit 0 }}\r\nif ([int]$LASTEXITCODE -gt 0) {{ exit ([int]$LASTEXITCODE) }}\r\nexit 1\r\n"
    )
}

/// La línea que se teclea en cmd: `-File` con el script escrito en `dir`
/// (UTF-8 con BOM, o Windows PowerShell lo leería en ANSI y rompería las
/// tildes). Sin carpeta, el script va en `-EncodedCommand`, que tampoco
/// pasa por el análisis de cmd.
fn cmd_powershell_command(ps_command: &str, dir: Option<&Path>) -> String {
    let script = cmd_powershell_script(ps_command);
    if let Some((name, _)) = dir.and_then(|dir| write_session_script(&script, dir)) {
        return format!(
            "powershell -NoProfile -ExecutionPolicy Bypass -File \"%{}%\\{name}\"",
            crate::console_ui::CMD_FRAME_DIR_VAR
        );
    }
    encoded_powershell_command(&script)
}

/// El script en la carpeta de sesión (UTF-8 con BOM): su nombre y su ruta.
fn write_session_script(script: &str, dir: &Path) -> Option<(String, std::path::PathBuf)> {
    let seq = CMD_PS_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let name = format!("ps-{seq}.ps1");
    let path = dir.join(&name);
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(script.as_bytes());
    std::fs::write(&path, bytes).ok().map(|()| (name, path))
}

/// La sesión elevada lanza el script por su ruta completa, que vale desde
/// cualquier shell (`%WSTERM_UI%` solo lo expande cmd). Con `-EncodedCommand`,
/// el script de Chocolatey con la plantilla de la carpeta propia pasaba de los
/// 8191 caracteres de una línea de cmd: «La línea escrita es demasiado larga»
/// y la acción de administrador ni empezaba (28-11, VM nueva).
fn elevated_powershell_command(ps_command: &str, dir: Option<&Path>) -> String {
    let script = cmd_powershell_script(ps_command);
    if let Some((_, path)) = dir.and_then(|dir| write_session_script(&script, dir)) {
        return format!(
            "powershell -NoProfile -ExecutionPolicy Bypass -File \"{}\"",
            path.display()
        );
    }
    encoded_powershell_command(&script)
}

fn encoded_powershell_command(script: &str) -> String {
    use base64::Engine as _;
    let utf16: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    format!(
        "powershell -NoProfile -ExecutionPolicy Bypass -EncodedCommand {}",
        base64::engine::general_purpose::STANDARD.encode(utf16)
    )
}

/// Las acciones del panel informan por pantalla (versiones, listados, salida
/// del instalador) y muchas terminan devolviendo el prompt al instante. La
/// pausa da tiempo a leer el resultado antes de volver a la terminal.
///
/// Qué se enseña alrededor del comando lo decide `console_ui`; aquí solo se
/// dice qué se está haciendo y sobre qué.
fn notice_for(action: &InstallAction, command: &str, t: &Translator) -> crate::console_ui::Notice {
    let verb = action
        .verb
        .clone()
        .unwrap_or_else(|| t.t("verb.install", "Instalar"));
    // El asunto es la herramienta, que es lo que el usuario reconoce; dentro de
    // un plegable la etiqueta corta ya no la nombra ("Actualizar a la última
    // versión"), así que ahí manda el subgrupo. Si la acción es de un
    // elemento concreto del subgrupo (un framework dentro de «JavaScript /
    // TypeScript · herramientas y frameworks»), manda su nombre: con el
    // subgrupo, todas las cabeceras de los frameworks salían iguales (Romen,
    // 22-11: «que la cabecera sea igual en todos es algo confuso»).
    let subject = action
        .subgroup_item
        .clone()
        .or_else(|| action.subgroup.clone())
        .unwrap_or_else(|| action.label.clone());
    let notice = crate::console_ui::Notice::new(verb, subject, &command_preview(command))
        .note(action.hint.clone());
    match action.done.clone() {
        Some(done) => notice.done(done),
        None => notice,
    }
}

/// La orden que enseña la cabecera. Las instalaciones de WinGet y Chocolatey
/// van envueltas en un guion largo (carpeta propia, descargas, mover a la
/// carpeta propia): en la cabecera salía entero, decenas de líneas en cmd
/// (21-11, VirtualBox). Se enseña solo la orden que instala; el guion entero
/// sigue ejecutándose igual. Un guion que empieza por un comentario de bloque
/// (`<# orden #>`, «Actualizar todo con winget») enseña esa orden.
fn command_preview(command: &str) -> String {
    const START: &str = "try { ";
    const END: &str = "; $wtCode = $LASTEXITCODE";
    if let Some(rest) = command.strip_prefix("<# ") {
        if let Some(end) = rest.find(" #>") {
            return rest[..end].trim().to_string();
        }
    }
    if command.contains("$wtTarget = $null; $wtBefore") {
        if let Some(start) = command.find(START) {
            let rest = &command[start + START.len()..];
            if let Some(end) = rest.find(END) {
                return rest[..end].replace(" @wtLocation", "").trim().to_string();
            }
        }
    }
    command.to_string()
}

/// Las familias de shell que pueden ejecutar una acción del panel, por orden de
/// preferencia. Un REPL no sirve: el comando iría al intérprete del lenguaje,
/// no al sistema.
const SHELL_KINDS: &[ShellKind] = &[
    ShellKind::Cmd,
    ShellKind::Powershell,
    ShellKind::Bash,
    ShellKind::Zsh,
    ShellKind::Sh,
    ShellKind::Fish,
];

/// La pestaña donde escribir la acción: la actual si es una shell de verdad, y
/// si no, otra que ya lo sea o una nueva.
pub(crate) fn shell_tab(
    app: &AppHandle,
    state: &AppState,
    tab_id: &str,
) -> Option<(String, Environment, bool)> {
    let current = state.tabs.environment_of(tab_id)?;
    if !current.repl && !state.tabs.is_reserved(tab_id) {
        return Some((tab_id.to_string(), current, false));
    }
    let list = state.tabs.list();
    for kind in SHELL_KINDS {
        for summary in &list.tabs {
            if let Some(env) = state.tabs.environment_of(&summary.id) {
                if env.kind == *kind
                    && !env.repl
                    && !env.no_auto_select
                    && !state.tabs.is_reserved(&summary.id)
                {
                    return Some((summary.id.clone(), env, false));
                }
            }
        }
    }
    let envs = state.environments();
    let shell_env = SHELL_KINDS.iter().find_map(|kind| {
        envs.iter()
            .find(|env| env.kind == *kind && env.available && !env.no_auto_select && !env.repl)
            .cloned()
    })?;
    let created = state.tabs.create_tab(app, &shell_env, None);
    Some((created.id, shell_env, true))
}

/// La pestaña de la cola de instalaciones, nueva. PowerShell antes que cmd: sus
/// marcas dicen si la orden falló.
pub(super) fn queue_tab(app: &AppHandle, state: &AppState) -> Option<(String, Environment, bool)> {
    let envs = state.environments();
    let kinds = [ShellKind::Powershell];
    let env = kinds.iter().chain(SHELL_KINDS).find_map(|kind| {
        envs.iter()
            .find(|env| env.kind == *kind && env.available && !env.no_auto_select && !env.repl)
            .cloned()
    })?;
    let created = state.tabs.create_queue_tab(app, &env);
    Some((created.id, env, true))
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallRunResult {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tab_id: Option<String>,
    /// La pestaña se acaba de abrir para esta acción: el frontend tiene que
    /// montarle su xterm y activarla.
    pub created: bool,
    /// Necesita administrador y no hay con qué pedirlo (21-11).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub needs_admin: bool,
    /// Se lanzó elevada con gsudo o el sudo de Windows.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub elevated: bool,
    /// De la cola (`install_queue`): ya estaba instalado, o hasta reiniciar
    /// Windows no se puede.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub already: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub needs_restart: bool,
}

impl InstallRunResult {
    pub(super) fn failed(error: String) -> InstallRunResult {
        InstallRunResult {
            ok: false,
            error: Some(error),
            ..Default::default()
        }
    }
}

/// `install:run`
#[tauri::command(async)]
pub fn install_run(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    tab_id: String,
    action_id: String,
) -> InstallRunResult {
    let t = Translator::new(&crate::i18n::active_language());
    if !state.tabs.has_session(&tab_id) {
        return InstallRunResult::failed(t.t("error.tabGone", "La pestaña ya no está disponible."));
    }
    // Lo que se instale o desinstale ahora cambia lo que WinGet lista: la
    // siguiente comprobación de familia no debe reutilizar la copia anterior.
    invalidate_detection_caches();

    // Lo que el panel enseñó es lo que se ejecuta. Si no hay nada guardado
    // (la app acaba de arrancar y el panel no se ha abierto), se regenera el
    // catálogo con el mismo contexto para que la acción sea la misma.
    let actions = current_install_actions(&state).unwrap_or_else(|| {
        let context = install_context(state.inventory().pkg_manager, DetectionDepth::Full);
        filter_available_actions(install_actions::get_install_actions(&context, &t))
    });
    // El catálogo completo, sin filtrar: de ahí salen la acción que instala
    // un requisito que falta y la de gsudo.
    let catalog = || {
        let context = install_context(state.inventory().pkg_manager, DetectionDepth::Catalog);
        install_actions::get_install_actions(&context, &t)
    };
    // Una comprobación posterior puede haber sacado la acción de la lista
    // guardada (por ejemplo, la sonda ya da PSReadLine por instalado) aunque
    // la tarjeta siga mostrando su botón. Si sigue en el catálogo, se ejecuta
    // lo que el usuario pidió en vez de responder que «ya no existe».
    let Some(action) = action_to_run(&action_id, &actions, catalog) else {
        return InstallRunResult::failed(t.t(
            "error.actionGone",
            "La acción ya no está disponible; refresca el panel.",
        ));
    };
    let Some(target) = shell_tab(&app, &state, &tab_id) else {
        return InstallRunResult::failed(t.t(
            "error.noShell",
            "No hay una shell disponible para ejecutar esta acción.",
        ));
    };
    launch(&state, action, &actions, &catalog, target, false, &t)
}

/// Escribe la acción en la pestaña, con sus requisitos delante y elevada si le
/// hace falta. `unattended` es para la cola: no pregunta ni espera un Intro.
pub(super) fn launch(
    state: &AppState,
    action: InstallAction,
    actions: &[InstallAction],
    catalog: &dyn Fn() -> Vec<InstallAction>,
    (target_tab, env, created): (String, Environment, bool),
    unattended: bool,
    t: &Translator,
) -> InstallRunResult {
    // Si a una instalación le falta el comando sobre el que trabaja (Composer
    // para los frameworks de PHP, Ruby para sus gemas…) y el catálogo tiene la
    // acción que lo instala, va primero, en la misma orden (29-11, Romen:
    // «trata de que todo sea automático, esto le puede pasar al usuario final»).
    let action = if action.requires_cmd.is_some() {
        let mut full = actions.to_vec();
        full.extend(catalog());
        resolve_requirements(action, &full, 2, &t.language)
    } else {
        action
    };
    let mut action = with_nuget_source(action, nuget_user_config_lacks_sources());
    action.command = install_actions::command_in(&t.language, &action.command);
    // La cabecera enseña el comando del CATÁLOGO, no el envuelto: el
    // `powershell -NoProfile -Command '...'` de alrededor es fontanería para
    // llegar a la shell correcta, y taparía lo que de verdad se va a ejecutar.
    let notice = notice_for(&action, &action.command, t);
    // La misma nombra la pestaña mientras corre: «winget», no «$wtStart».
    let shown = command_preview(&action.command);
    if unattended && action.shell.as_deref() == Some("powershell") {
        action.command = format!("{}{}", crate::console_ui::PS_NO_QUESTIONS, action.command);
    }

    // Una acción de administrador (21-11): si WTerminal no lo es, se lanza con
    // gsudo o con el sudo de Windows «en línea», que piden permiso (UAC) solo
    // para ella. Sin ninguno de los dos, antes se paraba y ofrecía instalar
    // gsudo; desde el 29-11 se instala gsudo en la misma orden y se sigue
    // (Romen: «si son fallos por permisos, instala y usa gsudo de forma
    // automática»).
    let mut install_gsudo = false;
    let elevation = if action.admin {
        match admin_launcher() {
            AdminLauncher::NotNeeded => None,
            AdminLauncher::Missing => {
                install_gsudo = true;
                None
            }
            AdminLauncher::Use(launcher) => Some(launcher),
        }
    } else {
        None
    };
    let base_command = if install_gsudo {
        let gsudo = actions
            .iter()
            .find(|candidate| candidate.id == GSUDO_ACTION_ID)
            .cloned()
            .or_else(|| {
                catalog()
                    .into_iter()
                    .find(|candidate| candidate.id == GSUDO_ACTION_ID)
            });
        let script = with_gsudo_installed(&action, gsudo.as_ref(), cmd_script_dir().as_deref());
        wrap_powershell_command(
            &install_actions::command_in(&t.language, &script),
            env.kind,
            env.transport,
        )
    } else {
        match elevation.as_deref() {
            Some(launcher) => elevated_command(&action, launcher, env.kind),
            None if action.shell.as_deref() == Some("powershell") => {
                wrap_powershell_command(&action.command, env.kind, env.transport)
            }
            None => action.command.clone(),
        }
    };
    let command = crate::console_ui::decorate(&base_command, &notice, &env, !unattended, t);

    log_info!(
        "Accion de instalacion ejecutada",
        serde_json::json!({
            "tabId": target_tab, "actionId": action.id, "envId": env.id, "command": command
        })
    );
    // El comando se escribe en la terminal visible: el usuario ve exactamente
    // qué se ejecuta y conserva el control (puede cancelar con Ctrl+C, igual
    // que con cualquier otro comando).
    if !state
        .tabs
        .write_command_shown(&target_tab, &command, &shown)
    {
        return InstallRunResult::failed(t.t(
            "error.writeFailed",
            "No se pudo escribir en la terminal activa.",
        ));
    }
    // Esta acción deja la shell esperando un Enter: el próximo comando que
    // escriba un panel tendrá que cerrarlo antes.
    state
        .tabs
        .set_awaiting_pause(&target_tab, !unattended && command != base_command);
    // La lista que autorizó esta acción ya no representa el estado del
    // sistema. Al volver a abrir el panel se reconstruirá y podrá ocultar una
    // instalación que acaba de terminar, en vez de servir la copia cacheada.
    state.forget_install_actions();

    InstallRunResult {
        ok: true,
        action_id: Some(action.id),
        tab_id: Some(target_tab),
        created,
        error: None,
        elevated: elevation.is_some() || install_gsudo,
        ..Default::default()
    }
}

/// La acción del catálogo que instala gsudo.
const GSUDO_ACTION_ID: &str = "winget-gsudo";

/// El origen público de NuGet, el que .NET pone por defecto.
const NUGET_ORG_SOURCE: &str = "https://api.nuget.org/v3/index.json";

/// Si el `NuGet.Config` del usuario existe y no declara ningún origen. Con
/// ese archivo vacío, `dotnet tool install` acaba en «No NuGet sources are
/// defined or enabled» (20-12, instalación real: dotnet-ef, CSharpier, NSwag,
/// Paket y el generador de ASP.NET fallaron así; el archivo lo había dejado
/// otro programa antes de instalar .NET). Sin archivo, .NET crea el suyo con
/// nuget.org y no hace falta nada.
fn nuget_user_config_lacks_sources() -> bool {
    let Some(appdata) = std::env::var_os("APPDATA") else {
        return false;
    };
    let config = std::path::Path::new(&appdata)
        .join("NuGet")
        .join("NuGet.Config");
    std::fs::read_to_string(config)
        .map(|text| nuget_config_lacks_sources(&text))
        .unwrap_or(false)
}

/// El texto de un `NuGet.Config` sin ningún `<add>` dentro de
/// `<packageSources>`: no hay de dónde bajar paquetes.
fn nuget_config_lacks_sources(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let Some(start) = lower.find("<packagesources") else {
        return true;
    };
    let section = &lower[start..];
    let section = section
        .find("</packagesources>")
        .map_or(section, |end| &section[..end]);
    !section.contains("<add ")
}

/// `dotnet tool install/update` con nuget.org como origen de esta orden si el
/// usuario no tiene ninguno. No se toca su `NuGet.Config`: puede estar así
/// a propósito, y `--add-source` solo vale para esta ejecución.
fn with_nuget_source(mut action: InstallAction, lacks_sources: bool) -> InstallAction {
    if !lacks_sources {
        return action;
    }
    for verb in [
        "dotnet tool install --global ",
        "dotnet tool update --global ",
    ] {
        if action.command.contains(verb) {
            action.command = action
                .command
                .replace(verb, &format!("{verb}--add-source {NUGET_ORG_SOURCE} "));
        }
    }
    action
}

/// Lo que una instalación necesita y no está: un comando suelto (`composer`,
/// `gem`…) o una sonda `powershell:` (el DevKit de Ruby). `module:…` y el
/// resto no se resuelven solos. Una sonda que no responde no cuenta como
/// ausente: no se instala nada «por si acaso».
fn missing_requirement(action: &InstallAction) -> Option<String> {
    if !is_install_action(action) {
        return None;
    }
    let requirement = action.requires_cmd.as_deref()?;
    // `module:<intérprete>:<módulo>` (los frameworks de Python piden
    // `module:python:pip`): antes se daba por cumplido sin mirar y, sin
    // Python, cada framework fallaba con «no se encontró Python» (20-12,
    // Romen: «cuando falte Python y trates de instalar una herramienta que lo
    // requiere, que te ofrezca instalarlo»). Lo que falta es el intérprete:
    // su acción del catálogo va delante.
    if let Some((interpreter, module)) = requirement
        .strip_prefix("module:")
        .and_then(|rest| rest.split_once(':'))
    {
        if !crate::path_env::is_tool_installed_fresh(interpreter) {
            return Some(interpreter.to_string());
        }
        let import = format!("import {module}");
        let has_module = !matches!(
            crate::process::output_text_probe(
                interpreter,
                &["-c", &import],
                std::time::Duration::from_secs(20),
            ),
            crate::process::ProbeOutput::Failed | crate::process::ProbeOutput::NotFound
        );
        return (!has_module).then(|| interpreter.to_string());
    }
    let met = if let Some(script) = requirement.strip_prefix("powershell:") {
        let program = if crate::path_env::is_tool_installed("powershell") {
            "powershell"
        } else {
            "pwsh"
        };
        match crate::process::output_text_probe(
            program,
            &["-NoProfile", "-NonInteractive", "-Command", script],
            std::time::Duration::from_secs(20),
        ) {
            crate::process::ProbeOutput::Success(_) => true,
            crate::process::ProbeOutput::Failed | crate::process::ProbeOutput::NotFound => false,
            crate::process::ProbeOutput::TimedOut => true,
        }
    } else if requirement.contains(':') || requirement.contains(' ') {
        true
    } else {
        crate::path_env::is_tool_installed(requirement)
    };
    (!met).then(|| requirement.to_string())
}

/// La acción pedida: la que enseñó el panel o, si ya no está, la del catálogo.
/// «Actualizar todo» lleva escritos los orígenes que el usuario ha quitado en
/// Ajustes, y la lista guardada puede ser de antes (un perfil importado, el
/// catálogo en disco de la sesión anterior): esa sale siempre recién hecha.
fn action_to_run(
    action_id: &str,
    shown: &[InstallAction],
    catalog: impl Fn() -> Vec<InstallAction>,
) -> Option<InstallAction> {
    let from_catalog = || catalog().into_iter().find(|action| action.id == action_id);
    let from_panel = || shown.iter().find(|action| action.id == action_id).cloned();
    if action_id == install_actions::UPGRADE_EVERYTHING_ID {
        from_catalog().or_else(from_panel)
    } else {
        from_panel().or_else(from_catalog)
    }
}

/// La acción con sus requisitos delante, hasta `depth` niveles: a Rails le
/// falta el DevKit y, si también falta Ruby, el DevKit se lo pide a Ruby (cuya
/// instalación ya trae el DevKit).
fn resolve_requirements(
    action: InstallAction,
    catalog: &[InstallAction],
    depth: u8,
    language: &str,
) -> InstallAction {
    if depth == 0 {
        return action;
    }
    let Some(requirement) = missing_requirement(&action) else {
        return action;
    };
    let Some(provider) = requirement_provider(&requirement, catalog).cloned() else {
        return action;
    };
    log_info!(
        "Se instala antes el requisito que falta",
        serde_json::json!({ "actionId": action.id, "requirement": requirement, "provider": provider.id })
    );
    let provider = resolve_requirements(provider, catalog, depth - 1, language);
    with_requirement(&action, &requirement, &provider, language)
}

/// Los comandos que deja instalados la acción que da `requirement`: `gem`
/// llega con Ruby, `npm` con Node.js, `cabal` con GHCup…
fn requirement_aliases(requirement: &str) -> &'static [&'static str] {
    match requirement {
        "gem" | "bundle" => &["ruby"],
        "npm" | "npx" => &["node"],
        "pip" | "pip3" => &["python", "python3"],
        "cabal" | "ghc" | "ghci" => &["ghci", "ghcup"],
        "mix" => &["elixir"],
        "dotnet" => &["dotnet"],
        "cargo" => &["rustc", "rustup"],
        // El Lua de WinGet (DEVCOM.Lua) trae luarocks.exe en su bin.
        "luarocks" => &["lua"],
        _ => &[],
    }
}

/// La acción de instalar del catálogo que deja `requirement` en el sistema:
/// la que lo detecta (`composer`, `winget:Paquete|ruby`…) o, para los que se
/// detectan con una sonda propia (el SDK de .NET, GHCup), la que lo nombra en
/// su comando de versión.
pub(crate) fn requirement_provider<'a>(
    requirement: &str,
    actions: &'a [InstallAction],
) -> Option<&'a InstallAction> {
    let names: Vec<&str> = std::iter::once(requirement)
        .chain(requirement_aliases(requirement).iter().copied())
        .collect();
    let provides = |action: &InstallAction| {
        let check = action.check_cmd.as_deref().unwrap_or_default();
        names.iter().any(|name| {
            check == *name
                || check.ends_with(&format!("|{name}"))
                || check
                    .split_whitespace()
                    .next()
                    .is_some_and(|program| program == *name)
        })
    };
    // Una sonda (el DevKit de Ruby) la da la acción que se detecta con ella;
    // si a esa le falta a su vez su requisito, `resolve_requirements` lo pone
    // delante.
    if requirement.starts_with("powershell:") {
        return actions.iter().find(|action| {
            is_install_action(action)
                && action.installed != Some(true)
                && action.check_cmd.as_deref() == Some(requirement)
        });
    }
    let known_provider = |action: &InstallAction| match requirement {
        "dotnet" => matches!(action.id.as_str(), "winget-dotnet" | "pkg-dotnet-sdk"),
        "cabal" | "ghc" | "ghci" | "ghcup" => action.id == "windows-ghcup",
        _ => false,
    };
    actions
        .iter()
        .filter(|action| is_install_action(action) && action.installed != Some(true))
        .find(|action| provides(action) || known_provider(action))
}

/// Un paso de un script de PowerShell con la orden de una acción: tal cual si
/// es de PowerShell, en su propio bloque (sus variables no se mezclan con las
/// del siguiente paso), y por un `.cmd` temporal si es de cmd: pasarle a cmd
/// una orden con comillas desde PowerShell 5.1 las rompe.
fn powershell_step(action: &InstallAction) -> String {
    if action.shell.as_deref() == Some("powershell") {
        format!("& {{ {} }}", action.command)
    } else {
        let body = action.command.replace('\'', "''");
        format!(
            "$wtCmd = Join-Path $env:TEMP ('wterminal-' + [guid]::NewGuid().ToString() + '.cmd'); [IO.File]::WriteAllText($wtCmd, '@echo off' + [Environment]::NewLine + '{body}' + [Environment]::NewLine); try {{ & cmd.exe /d /c $wtCmd }} finally {{ Remove-Item -LiteralPath $wtCmd -Force -ErrorAction SilentlyContinue }}"
        )
    }
}

/// La acción con su requisito delante: instala `provider`, relee el PATH del
/// registro (lo recién instalado aún no está en esta sesión), comprueba que el
/// comando ya existe y sigue con la acción. Si el requisito necesita
/// administrador, la orden entera se eleva.
fn with_requirement(
    action: &InstallAction,
    requirement: &str,
    provider: &InstallAction,
    language: &str,
) -> InstallAction {
    let quote = |text: &str| text.replace('\'', "''");
    // Un comando se busca en el PATH; una sonda se repite en un PowerShell
    // aparte (su `exit` cerraría este script).
    let (what, check) = match requirement.strip_prefix("powershell:") {
        Some(probe) => {
            use base64::Engine as _;
            let utf16: Vec<u8> = probe.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let encoded = base64::engine::general_purpose::STANDARD.encode(utf16);
            (
                quote(&provider.name(language)),
                format!("& powershell -NoProfile -NonInteractive -EncodedCommand {encoded}; $wtMet = $LASTEXITCODE -eq 0"),
            )
        }
        None => (
            quote(requirement),
            // Sin contar los accesos de la Microsoft Store (`WindowsApps`):
            // `python.exe` ahí solo abre la tienda (20-12).
            format!(
                "$wtMet = @(Get-Command '{}' -All -CommandType Application -ErrorAction SilentlyContinue).Where({{ $_.Source -notmatch 'WindowsApps' }}).Count -gt 0",
                quote(requirement)
            ),
        ),
    };
    let script = format!(
        "Write-Host 'Antes hay que instalar {what} ({provider_label}). Lo necesita: {label}.'; {provider_step}; $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User') + ';' + $env:Path; {check}; if (-not $wtMet) {{ throw 'No se pudo instalar {what}. No puede seguir: {label}.' }}; {action_step}",
        label = quote(&action.translated(language).label),
        provider_label = quote(&provider.translated(language).label),
        provider_step = powershell_step(provider),
        action_step = powershell_step(action),
    );
    let mut combined = action.clone();
    combined.command = script;
    combined.shell = Some("powershell".to_string());
    combined.admin = action.admin || provider.admin;
    combined
}

/// Una acción de administrador sin gsudo ni el sudo de Windows: instala gsudo
/// (la acción del catálogo, o WinGet directamente), lo busca en el PATH
/// releído del registro y lanza la acción elevada con él. Todo en un script de
/// PowerShell, que vale desde cualquier tipo de pestaña.
fn with_gsudo_installed(
    action: &InstallAction,
    gsudo: Option<&InstallAction>,
    dir: Option<&Path>,
) -> String {
    let install = gsudo.map(powershell_step).unwrap_or_else(|| {
        "winget install --id gerardog.gsudo --exact --source winget --accept-source-agreements --accept-package-agreements --disable-interactivity".to_string()
    });
    let elevated = elevated_powershell_command(
        &format!(
            "$ProgressPreference = 'SilentlyContinue'; {}",
            powershell_step(action)
        ),
        dir,
    );
    format!(
        "Write-Host 'Esta acción necesita permisos de administrador y no hay gsudo: se instala (gerardog.gsudo) para pedirlos solo para ella.'; {install}; $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User') + ';' + $env:Path; $wtGsudo = (Get-Command gsudo.exe -ErrorAction SilentlyContinue).Source; if (-not $wtGsudo) {{ throw 'No se pudo instalar gsudo: reinicia WTerminal como administrador para esta acción.' }}; & $wtGsudo {elevated}"
    )
}

/// Cómo conseguir administrador para una acción que lo necesita.
#[cfg_attr(not(windows), allow(dead_code))]
enum AdminLauncher {
    /// WTerminal ya es administrador (o no es Windows).
    NotNeeded,
    /// Ni gsudo ni el sudo de Windows en línea.
    Missing,
    /// El ejecutable que eleva la orden: gsudo o `sudo.exe`.
    Use(String),
}

fn admin_launcher() -> AdminLauncher {
    #[cfg(windows)]
    {
        if crate::platform::is_process_elevated() {
            return AdminLauncher::NotNeeded;
        }
        if let Some(gsudo) = crate::platform::gsudo_path() {
            return AdminLauncher::Use(gsudo.to_string_lossy().into_owned());
        }
        if crate::platform::windows_sudo() == crate::platform::WindowsSudo::Inline {
            return AdminLauncher::Use(
                crate::platform::windows_sudo_path()
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        AdminLauncher::Missing
    }
    #[cfg(not(windows))]
    {
        AdminLauncher::NotNeeded
    }
}

/// Las variables que WTerminal da a lo que lanza (la carpeta propia:
/// `WTERMINAL_PROGRAMS`, `CARGO_HOME`…) no llegan a un proceso elevado con
/// gsudo, que sale con el entorno del usuario. Sin ellas, «Desinstalar Nim»
/// (Chocolatey) buscaba la herramienta en `C:\tools` y no en la carpeta propia,
/// donde la había puesto «Instalar», y Chocolatey dejaba además
/// `ChocolateyToolsLocation=C:\tools` guardada para el usuario (06-12, suite
/// destructiva). Se ponen al principio del guion elevado, solo si el proceso
/// elevado no las tiene ya.
fn elevated_environment_prefix(variables: &[(String, String)]) -> String {
    variables
        .iter()
        .filter(|(name, _)| {
            !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
        .map(|(name, value)| {
            format!(
                "if (-not $env:{name}) {{ $env:{name} = '{}' }}; ",
                value.replace('\'', "''")
            )
        })
        .collect()
}

/// La orden de una acción de administrador, elevada con `launcher` (gsudo o
/// `sudo.exe`). Una acción de PowerShell va en un PowerShell aparte (el
/// script en la carpeta de sesión, con el mismo veredicto de salida que desde
/// cmd): la sesión elevada no puede ser la de la pestaña.
fn elevated_command(action: &InstallAction, launcher: &str, kind: ShellKind) -> String {
    let inner = if action.shell.as_deref() == Some("powershell") {
        let script = format!(
            "{}{}$ProgressPreference = 'SilentlyContinue'; {}",
            elevated_environment_prefix(&crate::process::extra_environment()),
            current_path_prefix(),
            action.command
        );
        elevated_powershell_command(&script, cmd_script_dir().as_deref())
    } else {
        action.command.clone()
    };
    match kind {
        ShellKind::Powershell => format!("& '{}' {inner}", launcher.replace('\'', "''")),
        ShellKind::Cmd => format!("\"{launcher}\" {inner}"),
        // Git Bash, WSL…: el ejecutable de Windows por su nombre, que está en
        // el PATH (WSL añade el de Windows), con el sufijo .exe.
        _ => {
            let name = std::path::Path::new(launcher)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| "gsudo.exe".to_string());
            format!("{name} {inner}")
        }
    }
}

/** Lo que dice `(Get-WindowsCapability …).State`: `Some(true)` instalada (o
 *  pendiente de reinicio), `Some(false)` otro estado conocido y `None` sin
 *  respuesta (sin elevar no contesta nada). */
fn capability_state_from_output(output: &str) -> Option<bool> {
    let mut known = None;
    for line in output.lines().map(str::trim) {
        if line.eq_ignore_ascii_case("Installed") || line.eq_ignore_ascii_case("InstallPending") {
            return Some(true);
        }
        if [
            "NotPresent",
            "Staged",
            "Superseded",
            "PartiallyInstalled",
            "UninstallPending",
            "Removed",
        ]
        .iter()
        .any(|state| line.eq_ignore_ascii_case(state))
        {
            known = Some(false);
        }
    }
    known
}

/** El paquete de servicio de una capacidad: `OpenSSH.Client~~~~0.0.1.0` →
 *  `OpenSSH-Client-Package~` (las claves son
 *  `OpenSSH-Client-Package~31bf3856ad364e35~amd64~~10.0.26100.8655`). */
#[cfg_attr(not(windows), allow(dead_code))]
fn capability_servicing_prefix(capability: &str) -> Option<String> {
    let name = capability.split("~~~~").next()?.trim();
    if name.is_empty() {
        return None;
    }
    Some(format!("{}-Package~", name.replace('.', "-")))
}

/** De las claves del registro de servicio (nombre y `CurrentState`), si la
 *  capacidad está: 0x70 instalada, 0x80 permanente y 0x60 pendiente de
 *  reinicio. `None` si no hay ninguna clave suya. */
#[cfg_attr(not(windows), allow(dead_code))]
fn capability_from_servicing_keys(capability: &str, keys: &[(String, u32)]) -> Option<bool> {
    let prefix = capability_servicing_prefix(capability)?.to_ascii_lowercase();
    let mut found = false;
    for (name, state) in keys {
        if !name.to_ascii_lowercase().starts_with(&prefix) {
            continue;
        }
        found = true;
        if matches!(state, 0x60 | 0x70 | 0x80) {
            return Some(true);
        }
    }
    found.then_some(false)
}

#[cfg(windows)]
fn windows_capability_from_servicing(capability: &str) -> Option<bool> {
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};
    use winreg::RegKey;
    let prefix = capability_servicing_prefix(capability)?.to_ascii_lowercase();
    let packages = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\Packages",
            KEY_READ,
        )
        .ok()?;
    let keys: Vec<(String, u32)> = packages
        .enum_keys()
        .filter_map(Result::ok)
        .filter(|name| name.to_ascii_lowercase().starts_with(&prefix))
        .filter_map(|name| {
            let state = packages
                .open_subkey_with_flags(&name, KEY_READ)
                .ok()?
                .get_value::<u32, _>("CurrentState")
                .ok()?;
            Some((name, state))
        })
        .collect();
    capability_from_servicing_keys(capability, &keys)
}

#[cfg(not(windows))]
fn windows_capability_from_servicing(_capability: &str) -> Option<bool> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 23-12 (build 14): sin elevar, Get-WindowsCapability no contesta y el
    /// estado sale del registro de servicio de Windows.
    #[test]
    fn capacidad_de_windows_sin_elevar_sale_del_registro_de_servicio() {
        assert_eq!(capability_state_from_output("Installed\r\n"), Some(true));
        assert_eq!(capability_state_from_output("InstallPending"), Some(true));
        assert_eq!(capability_state_from_output("NotPresent"), Some(false));
        assert_eq!(capability_state_from_output(""), None);
        assert_eq!(
            capability_servicing_prefix("OpenSSH.Client~~~~0.0.1.0").as_deref(),
            Some("OpenSSH-Client-Package~")
        );
        assert_eq!(capability_servicing_prefix(""), None);
        let keys = vec![
            (
                "OpenSSH-Client-Package-Wrapper~31bf3856ad364e35~amd64~~10.0.26100.8655"
                    .to_string(),
                0x70,
            ),
            (
                "OpenSSH-Client-Package~31bf3856ad364e35~amd64~~10.0.26100.1742".to_string(),
                0x40,
            ),
        ];
        assert_eq!(
            capability_from_servicing_keys("OpenSSH.Client~~~~0.0.1.0", &keys),
            Some(false),
            "el Wrapper no cuenta y la versión vieja está solo preparada (0x40)"
        );
        let mut installed = keys.clone();
        installed.push((
            "OpenSSH-Client-Package~31bf3856ad364e35~amd64~~10.0.26100.8655".to_string(),
            0x70,
        ));
        assert_eq!(
            capability_from_servicing_keys("OpenSSH.Client~~~~0.0.1.0", &installed),
            Some(true)
        );
        assert_eq!(
            capability_from_servicing_keys("OpenSSH.Server~~~~0.0.1.0", &installed),
            None
        );
    }

    /// 21-11 (VirtualBox): la cabecera enseña la orden que instala, no el
    /// guion entero de la carpeta propia.
    /// 22-11: el catálogo guardado por otra build (o sin sello, de antes de
    /// este arreglo) no se usa: llevaba las órdenes viejas.
    #[test]
    fn el_catalogo_guardado_por_otra_build_no_se_usa() {
        let snapshot = |schema: u8, build: &str| CachedInstallSnapshot {
            schema,
            inputs: "es".into(),
            build: build.into(),
            actions: Vec::new(),
        };
        let current = INSTALL_SNAPSHOT_SCHEMA;
        assert!(install_snapshot_usable(&snapshot(current, "b1"), "b1"));
        assert!(!install_snapshot_usable(&snapshot(current, "b1"), "b2"));
        assert!(!install_snapshot_usable(&snapshot(2, "b1"), "b1"));
        // Sin sello (las de antes) o sin poder leer el programa: no se fía.
        assert!(!install_snapshot_usable(&snapshot(current, ""), ""));
        let old: CachedInstallSnapshot =
            serde_json::from_str(r#"{"schema":1,"language":"es","actions":[]}"#).unwrap();
        assert!(old.build.is_empty());
        assert!(!install_snapshot_build().is_empty());
    }

    /// 27-12: al cambiar un ajuste que va escrito en las acciones, la orden y
    /// los textos son los de ahora y lo detectado se conserva.
    #[test]
    fn las_acciones_se_reescriben_sin_perder_lo_detectado() {
        let action = |id: &str, label: &str, installed: Option<bool>| {
            let mut action = InstallAction::new(id, label, format!("orden de {label}"));
            action.installed = installed;
            action
        };
        let known = vec![
            action("a", "Actualizar", Some(true)),
            action("solo-antes", "Actualizar distro", Some(false)),
        ];
        let fresh = vec![action("nueva", "New", None), action("a", "Update", None)];
        let merged: Vec<_> = with_known_status(fresh, known)
            .into_iter()
            .map(|action| (action.id, action.label, action.command, action.installed))
            .collect();
        let row = |id: &str, label: &str, installed| {
            (
                id.to_string(),
                label.to_string(),
                format!("orden de {label}"),
                Some(installed),
            )
        };
        assert_eq!(
            merged,
            [
                row("a", "Update", true),
                row("solo-antes", "Actualizar distro", false)
            ]
        );
    }

    /// 22-11: cada framework con su nombre en la cabecera, no el del grupo.
    #[test]
    fn la_cabecera_de_un_framework_lleva_su_nombre() {
        let t = Translator::default();
        let mut action = InstallAction::new(
            "framework-parcel",
            "Parcel (JavaScript / TypeScript)",
            "npm install --global parcel",
        );
        action.subgroup = Some("JavaScript / TypeScript · herramientas y frameworks".into());
        action.subgroup_item = Some("Parcel".into());
        assert_eq!(
            notice_for(&action, &action.command.clone(), &t).subject,
            "Parcel"
        );
        // Sin elemento concreto sigue mandando el subgrupo.
        action.subgroup_item = None;
        assert_eq!(
            notice_for(&action, &action.command.clone(), &t).subject,
            "JavaScript / TypeScript · herramientas y frameworks"
        );
    }

    #[test]
    fn la_cabecera_de_una_instalacion_ensena_solo_la_orden_que_instala() {
        let actions = install_actions::get_install_actions(
            &InstallContext {
                platform: "windows".into(),
                ..Default::default()
            },
            &Translator::default(),
        );
        let vbox = actions
            .iter()
            .find(|action| action.id == "winget-virtualbox")
            .expect("VirtualBox está en el catálogo de Windows");
        let preview = command_preview(&vbox.command);
        assert!(
            preview.starts_with("winget install --id Oracle.VirtualBox"),
            "{preview}"
        );
        assert!(!preview.contains("$wt"), "{preview}");
        assert!(preview.len() < 200, "{preview}");
        assert_eq!(command_preview("winget --version"), "winget --version");
        // 07-12: «Actualizar todo con winget» es un guion que reintenta
        // elevado lo que pide administrador; la cabecera enseña la orden.
        let upgrade = actions
            .iter()
            .find(|action| action.id == "winget-upgrade")
            .expect("«Actualizar todo con winget» está en el catálogo de Windows");
        assert_eq!(
            command_preview(&upgrade.command),
            "winget upgrade --all --include-unknown --source winget --accept-source-agreements --accept-package-agreements --disable-interactivity"
        );
    }
    use crate::install_actions::InstallAction;

    /// `wterminal --ctl acciones <texto>` (14-11): todas las palabras, sin
    /// tildes ni mayúsculas, en el id, el nombre o el grupo.
    #[test]
    fn buscar_acciones_casa_todas_las_palabras_sin_tildes() {
        let mut python =
            InstallAction::new("winget-python", "Python 3.13", "winget install python");
        python.group = "Intérpretes".to_string();
        let gsudo = InstallAction::new(
            "winget-gsudo",
            "gsudo · administrador en la misma pestaña",
            "x",
        );
        let actions = vec![python, gsudo];
        assert_eq!(
            matching_actions(&actions, "PYTHON interpretes", 10),
            vec![("winget-python".to_string(), "Python 3.13".to_string())]
        );
        assert_eq!(matching_actions(&actions, "pestana", 10).len(), 1);
        assert_eq!(
            matching_actions(&actions, "", 1).len(),
            1,
            "sin texto, las primeras"
        );
        assert!(matching_actions(&actions, "nada", 10).is_empty());
    }

    fn accion(id: &str, check: Option<&str>, requires: Option<&str>) -> InstallAction {
        let mut action = InstallAction::new(id, "Etiqueta", "comando");
        action.check_cmd = check.map(str::to_string);
        action.requires_cmd = requires.map(str::to_string);
        action.installed = check.map(|_| false);
        if check.is_none() && requires.is_some() {
            action.verb = Some("Actualizar".to_string());
        }
        action
    }

    #[test]
    fn solo_se_agrupan_sondas_de_powershell_con_exit_de_primer_nivel() {
        assert!(powershell_batchable(
            "if (Get-Command x -ErrorAction SilentlyContinue) { exit 0 } else { exit 1 }"
        ));
        assert!(powershell_batchable(
            "$b = $r | ForEach-Object { Join-Path $_ 'bin' }; if ($b | Where-Object { Test-Path $_ }) { exit 0 } else { exit 1 }"
        ));
        // Sin exit no hay código que leer; con exit 2 o anidado, tampoco se agrupa.
        assert!(!powershell_batchable("Get-Command x"));
        assert!(!powershell_batchable("if ($true) { exit 2 }"));
        assert!(!powershell_batchable(
            "$r | ForEach-Object { if (Test-Path $_) { exit 0 } }; exit 1"
        ));
        assert!(!powershell_batchable("if ($true) { exit $LASTEXITCODE }"));
        // `exit` dentro de otra palabra no cuenta.
        assert!(!powershell_batchable("Write-Output pre-exit 0"));
    }

    #[test]
    fn el_proceso_unico_de_powershell_escribe_una_marca_por_sonda() {
        let scripts = ["if ($true) { exit 0 } else { exit 1 }", "exit 1"];
        let batch = powershell_batch_script(&scripts);
        assert!(!batch.contains("exit 0 }"));
        assert!(batch.contains("__wterminal_probe_0="));
        assert!(batch.contains("__wterminal_probe_1="));
        assert!(batch.ends_with("exit 0"));
        let parsed = parse_powershell_batch(
            "ruido\r\n__wterminal_probe_0=0\r\n__wterminal_probe_1=1\r\n__wterminal_probe_9=0\r\n",
            &scripts,
        );
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[scripts[0]], DetectionState::Installed);
        assert_eq!(parsed[scripts[1]], DetectionState::Missing);
    }

    #[cfg(windows)]
    #[test]
    fn el_proceso_unico_de_powershell_da_el_mismo_resultado_que_las_sondas_sueltas() {
        let scripts = [
            "if ($true) { exit 0 } else { exit 1 }",
            "if ($false) { exit 0 } else { exit 1 }",
            "if ((Get-Item 'Z:\\no\\existe' -ErrorAction Stop)) { exit 0 } else { exit 1 }",
            "Write-Output 'ruido'; if (Get-Command cmd.exe -ErrorAction SilentlyContinue) { exit 0 } else { exit 1 }",
        ];
        let script = powershell_batch_script(&scripts);
        // Plazo propio y amplio: la prueba compara resultados, no tiempos. Las
        // sondas van con prioridad baja y, entre las 1100 pruebas en paralelo
        // de la build sobre la VM con virtualización anidada, los 20 s de la
        // app se agotaban (build 90, 29-11: «el proceso único falló: TimedOut»).
        let output = crate::process::output_text_probe(
            "powershell",
            &["-NoProfile", "-NonInteractive", "-Command", &script],
            std::time::Duration::from_secs(120),
        );
        let crate::process::ProbeOutput::Success(stdout) = output else {
            panic!("el proceso único falló: {output:?}");
        };
        let parsed = parse_powershell_batch(&stdout, &scripts);
        assert_eq!(parsed[scripts[0]], DetectionState::Installed);
        assert_eq!(parsed[scripts[1]], DetectionState::Missing);
        assert_eq!(parsed[scripts[2]], DetectionState::Missing, "{stdout}");
        assert_eq!(parsed[scripts[3]], DetectionState::Installed, "{stdout}");
    }

    #[test]
    fn una_accion_que_sobrevive_al_filtro_ya_dice_en_que_estado_esta_su_herramienta() {
        // El comando no existe: instalar se queda (y se marca no instalado),
        // actualizar se va.
        let actions = filter_available_actions(vec![
            accion("instalar", Some("no-existe-este-comando-jamas"), None),
            accion("actualizar", None, Some("no-existe-este-comando-jamas")),
        ]);
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].id, "instalar");
        assert_eq!(actions[0].installed, Some(false));
    }

    #[test]
    fn una_instalacion_de_framework_se_ofrece_aunque_falte_su_runtime() {
        // Los frameworks se instalan encima de Lua, Python, Node, etc. Si el
        // runtime falta, la instalación debe seguir visible para que el
        // usuario pueda preparar la dependencia desde el propio catálogo.
        let mut install = accion("framework-busted", None, Some("runtime-ausente"));
        install.verb = None;
        // Un gestor que no existe: el resultado no depende de lo que haya en el
        // equipo ni de lo que tarde LuaRocks en contestar.
        install.check_cmd =
            Some("ecosystem:luarocks|no-existe-este-comando-jamas|busted".to_string());
        let mut update = accion("framework-busted-update", None, Some("runtime-ausente"));
        update.verb = Some("Actualizar".to_string());

        let actions = filter_available_actions(vec![install, update]);
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].id, "framework-busted");
        assert_eq!(actions[0].installed, Some(false));
        assert_eq!(actions[0].detection_status, None);
    }

    /// 06-12, suite destructiva: tras quitar Dart, su «Ver versión» seguía en
    /// la comprobación (marcada como no instalada) y el botón solo daba «no se
    /// reconoce». Sin la herramienta, «Ver versión» se va; «Comprobar» se queda.
    #[test]
    fn sin_la_herramienta_ver_version_se_va_y_comprobar_se_queda() {
        let mut version = accion(
            "choco-falso-version",
            None,
            Some("no-existe-este-comando-jamas"),
        );
        version.verb = Some("Versión".to_string());
        let mut check = accion(
            "windows-falso-check",
            None,
            Some("no-existe-este-comando-jamas"),
        );
        check.verb = Some("Comprobar".to_string());
        let actions = filter_available_actions(vec![version, check]);
        let ids: Vec<&str> = actions.iter().map(|action| action.id.as_str()).collect();
        assert_eq!(ids, vec!["windows-falso-check"]);
        assert_eq!(actions[0].installed, Some(false));
    }

    #[test]
    fn una_accion_sin_condiciones_no_dice_nada_del_estado_y_siempre_se_ofrece() {
        let actions = filter_available_actions(vec![accion("winget-upgrade", None, None)]);
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].installed, None);
    }

    #[test]
    fn las_herramientas_dotnet_se_comparan_sin_distinguir_mayusculas() {
        let output = "Package Id      Version      Commands\nNSwag.ConsoleCore 14.7.1      nswag\n";
        assert!(inventory_has_package(output, "nswag.consolecore"));
        assert!(!inventory_has_package(output, "NSwag.ConsoleCore.Extra"));
    }

    #[test]
    fn winget_consulta_los_origenes_solo_si_falla_el_listado_global() {
        let mut calls = Vec::new();
        let lists = query_winget_lists(|extra, _| {
            calls.push(extra.join(" "));
            Some("Git.Git".to_string())
        });
        assert_eq!(calls, vec![String::new()]);
        assert!(lists.complete());

        let mut calls = Vec::new();
        let lists = query_winget_lists(|extra, _| {
            calls.push(extra.join(" "));
            (!extra.is_empty()).then(|| "Git.Git".to_string())
        });
        assert_eq!(calls, vec!["", "--source winget", "--source msstore"]);
        assert!(lists.complete());

        // Con un solo origen la lista no cubre la Store: no es completa.
        let lists = query_winget_lists(|extra, _| {
            (extra == ["--source", "winget"]).then(|| "Git.Git".to_string())
        });
        assert!(!lists.complete());
    }

    #[test]
    fn la_comprobacion_de_familia_reutiliza_las_listas_vigentes() {
        let cache = std::sync::Mutex::new(None);
        let start = std::time::Instant::now();
        let calls = std::cell::Cell::new(0);
        let list = |_: &[&str], _: std::time::Duration| {
            calls.set(calls.get() + 1);
            Some("Git.Git".to_string())
        };
        // La pasada completa consulta y deja la copia.
        winget_lists_for(false, &cache, 0, || start, list);
        assert_eq!(calls.get(), 1);
        // Una familia dentro del plazo reutiliza la copia.
        let reused = winget_lists_for(
            true,
            &cache,
            0,
            || start + std::time::Duration::from_secs(5),
            list,
        );
        assert_eq!(calls.get(), 1);
        assert_eq!(reused.all.as_deref(), Some("Git.Git"));
        // Caducada, vuelve a consultar.
        winget_lists_for(
            true,
            &cache,
            0,
            || start + std::time::Duration::from_secs(61),
            list,
        );
        assert_eq!(calls.get(), 2);
        // Tras instalar o repetir la detección (otra generación), también.
        winget_lists_for(
            true,
            &cache,
            1,
            || start + std::time::Duration::from_secs(62),
            list,
        );
        assert_eq!(calls.get(), 3);
        // La pasada completa nunca reutiliza.
        winget_lists_for(
            false,
            &cache,
            1,
            || start + std::time::Duration::from_secs(63),
            list,
        );
        assert_eq!(calls.get(), 4);
    }

    #[test]
    fn el_inventario_de_ecosistemas_solo_reutiliza_respuestas_validas_y_vigentes() {
        use crate::process::ProbeOutput;
        let cache = std::sync::Mutex::new(None);
        let inventory: HashMap<String, ProbeOutput> = [
            (
                "pip|python".to_string(),
                ProbeOutput::Success("Django==5.0".to_string()),
            ),
            ("gem|gem".to_string(), ProbeOutput::TimedOut),
            ("npm|node".to_string(), ProbeOutput::Failed),
            ("__program|php".to_string(), ProbeOutput::NotFound),
            (
                "__program|python".to_string(),
                ProbeOutput::Success(String::new()),
            ),
            // Un módulo ausente (error) es una respuesta; su timeout, no.
            ("module|python|pip".to_string(), ProbeOutput::Failed),
            ("module|python|venv".to_string(), ProbeOutput::TimedOut),
        ]
        .into_iter()
        .collect();
        // La pasada completa guarda lo válido; un timeout o un error, no.
        remember_ecosystem_entries(&cache, 0, &inventory, false);
        let now = std::time::Instant::now();
        let reused = reusable_ecosystem_entries(&cache, 0, now);
        assert!(reused.contains_key("pip|python"));
        assert!(reused.contains_key("__program|php"));
        assert!(reused.contains_key("__program|python"));
        assert!(!reused.contains_key("gem|gem"));
        assert!(!reused.contains_key("npm|node"));
        assert!(reused.contains_key("module|python|pip"));
        assert!(!reused.contains_key("module|python|venv"));
        // Otra generación (instalación o «Repetir detección») o el plazo
        // vencido la invalidan.
        assert!(reusable_ecosystem_entries(&cache, 1, now).is_empty());
        assert!(
            reusable_ecosystem_entries(&cache, 0, now + std::time::Duration::from_secs(61))
                .is_empty()
        );
        // Una comprobación de familia amplía la copia vigente sin borrarla.
        let gem: HashMap<String, ProbeOutput> = [(
            "gem|gem".to_string(),
            ProbeOutput::Success("rails".to_string()),
        )]
        .into_iter()
        .collect();
        remember_ecosystem_entries(&cache, 0, &gem, true);
        let reused = reusable_ecosystem_entries(&cache, 0, std::time::Instant::now());
        assert!(reused.contains_key("pip|python") && reused.contains_key("gem|gem"));
    }

    #[test]
    fn repetir_la_deteccion_no_reutiliza_una_precarga_de_otra_carpeta_propia() {
        // 28-11: la precarga del arranque se calculó con la carpeta propia de
        // fábrica, la suite guardó otra en D: y «Repetir detección» se unía a
        // la precarga: `pip list` sin el PYTHONUSERBASE nuevo no veía nada.
        let antes = "PYTHONUSERBASE=C:\\perfil\\entornos\\herramientas\\python";
        let ahora = "PYTHONUSERBASE=D:\\WTerminal\\entornos\\herramientas\\python";
        assert!(!prefetch_environment_still_valid(Some(antes), ahora));
        assert!(prefetch_environment_still_valid(Some(ahora), ahora));
        assert!(prefetch_environment_still_valid(None, ahora));
        // La huella cambia con las variables y con las carpetas bin.
        let huella = detection_environment();
        assert_eq!(huella, detection_environment());
    }

    #[test]
    fn un_modulo_de_un_runtime_ausente_no_lanza_su_sonda() {
        let action = accion(
            "framework-prueba",
            None,
            Some("module:programa-que-no-existe-en-ningun-sistema:pip"),
        );
        let mut inventory = HashMap::new();
        prefetch_ecosystem_inventory(std::slice::from_ref(&action), &mut inventory, true);
        assert_eq!(
            inventory.get("__program|programa-que-no-existe-en-ningun-sistema"),
            Some(&crate::process::ProbeOutput::NotFound)
        );
        assert!(!inventory.contains_key(&module_inventory_key(
            "programa-que-no-existe-en-ningun-sistema",
            "pip"
        )));
        assert_eq!(
            detection_source(&action),
            "module:programa-que-no-existe-en-ningun-sistema.pip"
        );
    }

    #[test]
    fn el_origen_de_diagnostico_incluye_la_sonda_de_requisito() {
        let action = accion(
            "framework-django-update",
            Some("ecosystem:pip|python|django"),
            Some("module:python:pip"),
        );
        assert_eq!(
            detection_source(&action),
            "ecosystem:pip + module:python.pip"
        );
    }

    #[test]
    fn unas_listas_incompletas_no_se_guardan_para_reutilizar() {
        let cache = std::sync::Mutex::new(None);
        let start = std::time::Instant::now();
        let calls = std::cell::Cell::new(0);
        let failing = |_: &[&str], _: std::time::Duration| {
            calls.set(calls.get() + 1);
            None
        };
        let lists = winget_lists_for(false, &cache, 0, || start, failing);
        assert!(!lists.complete());
        assert_eq!(calls.get(), 3);
        winget_lists_for(true, &cache, 0, || start, failing);
        assert_eq!(
            calls.get(),
            6,
            "sin copia completa, la familia vuelve a consultar"
        );
    }

    #[test]
    fn winget_reconoce_el_id_en_cualquier_columna_y_no_un_prefijo() {
        let output = "Name                 Id                 Version\nVLC media player       VideoLAN.VLC       3.0.23\n";
        assert!(inventory_has_package_id(output, "videolan.vlc"));
        assert!(!inventory_has_package_id(output, "VideoLAN.VLC.Extra"));
    }

    #[test]
    fn winget_normaliza_ansi_comillas_y_retorno_de_carro() {
        let output = "Name  Id\n\u{1b}[32mOpenVPN\u{1b}[0m  \"OpenVPNTechnologies.OpenVPN\"\r\n";
        assert!(inventory_has_package_id(
            output,
            "openvpntechnologies.openvpn"
        ));
    }

    #[test]
    fn inventario_masivo_de_winget_marca_instaladas_sin_confundir_nombres() {
        let expected = HashMap::from([
            ("videolan.vlc".to_string(), ()),
            ("docker.dockerdesktop".to_string(), ()),
            ("videolan.vlc.extra".to_string(), ()),
        ]);
        let mut inventory = HashMap::new();
        merge_winget_inventory(
            "Name                 Id                    Version\nVLC media player       VideoLAN.VLC            3.0.23\nDocker Desktop         Docker.DockerDesktop     4.91.0\n",
            &expected,
            &mut inventory,
        );
        assert_eq!(inventory.get("videolan.vlc"), Some(&true));
        assert_eq!(inventory.get("docker.dockerdesktop"), Some(&true));
        assert_eq!(inventory.get("videolan.vlc.extra"), Some(&false));
    }

    #[test]
    fn la_lista_de_la_store_no_borra_lo_que_encontro_la_de_winget() {
        // Si `winget list` falla, se mezclan la lista de `winget` y la de
        // `msstore`; la segunda no puede devolver a «no instalado» lo que la
        // primera encontró (larga 75: Octave, MySQL, R… salían como «Instalar»).
        let expected = HashMap::from([
            ("gnu.octave".to_string(), ()),
            ("9nblggh4nns1".to_string(), ()),
            ("oracle.mysql".to_string(), ()),
        ]);
        let mut inventory = HashMap::new();
        merge_winget_inventory(
            "Name        Id           Version\nGNU Octave  GNU.Octave   10.2.0\n",
            &expected,
            &mut inventory,
        );
        merge_winget_inventory(
            "Name            Id            Version\nApp Installer   9NBLGGH4NNS1  1.26.0\n",
            &expected,
            &mut inventory,
        );
        assert_eq!(inventory.get("gnu.octave"), Some(&true));
        assert_eq!(inventory.get("9nblggh4nns1"), Some(&true));
        assert_eq!(inventory.get("oracle.mysql"), Some(&false));
    }

    #[test]
    fn npm_acepta_la_raiz_global_y_conserva_compatibilidad_json() {
        assert!(npm_global_root_has_packages(
            "{\"dependencies\":{\"vite\":{},\"@scope/tool\":{}}}",
            "vite @scope/tool"
        ));
        assert!(!npm_global_root_has_packages(
            "{\"dependencies\":{\"vite\":{}}}",
            "vite ausente"
        ));
    }

    #[test]
    fn un_runtime_ausente_no_relanza_sondas_de_todas_las_familias() {
        let mut inventory = HashMap::from([(
            "__program|runtime-que-no-existe-en-lterminal".to_string(),
            crate::process::ProbeOutput::NotFound,
        )]);
        assert_eq!(
            ecosystem_capability_installed(
                "pip|runtime-que-no-existe-en-lterminal|django",
                &mut inventory,
            ),
            DetectionState::Missing
        );
    }

    #[test]
    fn un_paquete_confirmado_por_winget_no_vuelve_a_ofrecer_instalarse() {
        let mut inventory = WingetInventory {
            packages: HashMap::from([(String::from("videolan.vlc"), true)]),
            complete: true,
            ..WingetInventory::default()
        };
        assert_eq!(
            winget_capability_installed("VideoLAN.VLC|__package__", &mut inventory),
            DetectionState::Installed
        );
    }

    #[test]
    fn choco_reconoce_el_formato_de_salida_del_inventario_local() {
        let output = "7zip.7zip|24.09\nSumatraPDF.SumatraPDF|3.5.2\n";
        assert!(inventory_has_package_id(output, "7ZIP.7ZIP"));
        assert!(inventory_has_package_id(output, "sumatrapdf.sumatrapdf"));
        assert!(!inventory_has_package_id(output, "7zip.7zip.portable"));
    }

    #[test]
    fn una_capacidad_de_modulo_se_sondea_y_no_se_confunde_con_el_binario() {
        let actions = filter_available_actions(vec![
            accion(
                "pip-ausente",
                Some("module:python3:modulo_que_no_existe_en_lterminal"),
                None,
            ),
            accion(
                "pip-requerido",
                None,
                Some("module:python3:modulo_que_no_existe_en_lterminal"),
            ),
        ]);
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].id, "pip-ausente");
        assert_eq!(actions[0].installed, Some(false));
    }

    /// Las 13 sondas de LuaRocks y las de Composer fallaban en todas las
    /// builds: `show` y `global show` terminan con error si no hay nada.
    #[test]
    fn luarocks_y_composer_dicen_que_falta_y_no_que_no_se_sabe() {
        use crate::process::ProbeOutput;
        let detect = |spec: &str, key: &str, answer: ProbeOutput| {
            let mut inventory = HashMap::from([(key.to_string(), answer)]);
            ecosystem_capability_installed(spec, &mut inventory)
        };
        let luarocks = |package: &str, listed: &str| {
            detect(
                &format!("luarocks|luarocks|{package}"),
                "luarocks|luarocks",
                ProbeOutput::Success(listed.to_string()),
            )
        };
        let listed =
            "busted\t2.2.0-1\tinstalled\tC:/rocks\nluasocket\t3.1.0-1\tinstalled\tC:/rocks\n";
        assert_eq!(luarocks("busted", listed), DetectionState::Installed);
        assert_eq!(luarocks("bust", listed), DetectionState::Missing);
        assert_eq!(luarocks("busted", ""), DetectionState::Missing);
        // Sin `composer.json` global no hay nada que preguntar.
        let expected = if composer_has_global_packages() {
            DetectionState::Unknown
        } else {
            DetectionState::Missing
        };
        assert_eq!(
            detect(
                "composer|composer|laravel/installer",
                "composer|composer",
                ProbeOutput::TimedOut
            ),
            expected
        );
    }

    #[cfg(windows)]
    #[test]
    fn un_timeout_no_se_presenta_como_instalacion_pendiente() {
        let actions = filter_available_actions(vec![accion(
            "sonda-lenta",
            Some("powershell:Start-Sleep -Seconds 8"),
            None,
        )]);
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].installed, None);
        assert_eq!(actions[0].detection_status, Some(DetectionStatus::Unknown));
    }

    #[cfg(windows)]
    #[test]
    fn detecta_un_paquete_chocolatey_portable_sin_shim_global() {
        let package = std::path::Path::new(r"C:\ProgramData\chocolatey\lib\elixir");
        if !package.is_dir() {
            return;
        }
        assert_eq!(
            chocolatey_capability_installed("elixir|elixir"),
            DetectionState::Installed
        );
        assert!(crate::path_env::which("elixir").is_some());
    }

    #[test]
    fn la_lista_rapida_no_ejecuta_sondas_de_capacidades() {
        let actions = check_actions(
            vec![
                accion(
                    "instalar-capacidad",
                    Some("ecosystem:npm|programa-que-no-existe|paquete"),
                    None,
                ),
                accion(
                    "actualizar-capacidad",
                    None,
                    Some("powershell:throw 'esta sonda no debe ejecutarse'"),
                ),
            ],
            DetectionDepth::Fast,
        );
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].id, "instalar-capacidad");
        assert_eq!(actions[0].installed, Some(false));
    }

    #[test]
    fn el_catalogo_navegable_no_sondea_hasta_abrir_la_herramienta() {
        let actions = check_actions(
            vec![accion(
                "python3-lazy",
                Some("powershell:throw 'la sonda no debe ejecutarse al pintar el menú'"),
                None,
            )],
            DetectionDepth::Catalog,
        );
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].installed, None);
        assert_eq!(actions[0].detection_status, Some(DetectionStatus::Unknown));
    }

    #[test]
    fn el_catalogo_marca_instalable_un_framework_cuyo_runtime_no_esta_en_path() {
        let mut install = accion(
            "framework-runtime-ausente",
            Some("ecosystem:fake-manager|fake-manager|package"),
            Some("runtime-que-no-existe-en-el-path"),
        );
        install.verb = None;
        let actions = check_actions(vec![install], DetectionDepth::Catalog);
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].installed, Some(false));
        assert_eq!(actions[0].detection_status, None);
    }

    #[test]
    fn un_framework_ausente_sigue_instalable_aunque_su_runtime_exista() {
        // El catálogo trae `installed` vacío (el `accion` de estas pruebas lo
        // rellena y ocultaba el caso). Con el runtime presente y la sonda del
        // paquete diciendo que falta, la acción salía como instalada.
        let runtime = if cfg!(windows) { "cmd" } else { "sh" };
        let mut install = accion(
            "framework-ausente",
            Some("ecosystem:pip|programa-que-no-existe|paquete"),
            Some(runtime),
        );
        install.installed = None;
        install.verb = None;
        let actions = filter_available_actions(vec![install]);
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].installed, Some(false));
        assert_eq!(actions[0].detection_status, None);
    }

    #[test]
    fn el_estado_que_ya_traia_el_catalogo_no_lo_pisa_el_filtro() {
        // Las distros WSL lo saben por el inventario de la sonda, no por el
        // PATH: ahí no hay comando que comprobar.
        let mut action = accion("wsl-ubuntu-update", None, None);
        action.installed = Some(true);
        let actions = filter_available_actions(vec![action]);
        assert_eq!(actions[0].installed, Some(true));
    }

    #[test]
    fn en_powershell_el_script_se_ejecuta_en_la_sesion_sin_perder_sus_variables() {
        let script = "$dest = 'x'; Write-Host $dest";
        let wrapped = wrap_powershell_command(script, ShellKind::Powershell, Transport::Native);
        assert!(wrapped.starts_with("$wtProgress = $ProgressPreference; try { "));
        assert!(wrapped.contains(script));
        assert!(wrapped.ends_with(
            " } catch { Write-Error $_ } finally { $ProgressPreference = $wtProgress }"
        ));
    }

    #[test]
    fn las_acciones_de_administrador_se_reconocen_por_su_orden() {
        use crate::install_actions::windows_command_needs_admin as admin;
        assert!(admin(
            "Add-WindowsCapability -Online -Name OpenSSH.Client~~~~0.0.1.0"
        ));
        assert!(admin("Remove-WindowsCapability -Online -Name X"));
        assert!(admin(
            "Enable-WindowsOptionalFeature -Online -FeatureName VirtualMachinePlatform"
        ));
        assert!(admin("wsl.exe --install --no-distribution"));
        assert!(admin("wsl.exe --update"));
        assert!(!admin("wsl.exe --install -d Ubuntu"));
        assert!(!admin("winget install --id Git.Git -e"));
        assert!(!admin("ssh -V"));
    }

    fn catalogo_windows() -> Vec<InstallAction> {
        install_actions::get_install_actions(
            &InstallContext {
                platform: "windows".into(),
                ..Default::default()
            },
            &Translator::default(),
        )
    }

    /// 23-12: un perfil importado cambiaba lo que se salta y el botón seguía
    /// con la lista de antes.
    #[test]
    fn actualizar_todo_usa_los_ajustes_de_ahora_y_no_la_lista_guardada() {
        let everything = install_actions::UPGRADE_EVERYTHING_ID;
        let shown = [
            InstallAction::new(everything, "todo", "vieja"),
            InstallAction::new("pip-upgrade-all", "pip", "enseñada"),
        ];
        let catalog = || {
            vec![
                InstallAction::new(everything, "todo", "nueva"),
                InstallAction::new("pip-upgrade-all", "pip", "nueva"),
                InstallAction::new("solo-catalogo", "x", "nueva"),
            ]
        };
        let command = |id: &str| action_to_run(id, &shown, catalog).map(|action| action.command);
        assert_eq!(command(everything).as_deref(), Some("nueva"));
        // El resto sigue ejecutando lo que el panel enseñó.
        assert_eq!(command("pip-upgrade-all").as_deref(), Some("enseñada"));
        assert_eq!(command("solo-catalogo").as_deref(), Some("nueva"));
        assert_eq!(command("no-existe"), None);
        // Y ese id es el que de verdad tiene la acción del catálogo.
        assert!(catalogo_windows()
            .iter()
            .any(|action| action.id == everything));
    }

    /// 29-11, Romen: «trata de que todo sea automático». Cada instalación de
    /// Windows cuyo requisito es un comando suelto tiene en el catálogo la
    /// acción que lo instala, para lanzarla antes si falta.
    #[test]
    fn cada_requisito_de_windows_tiene_quien_lo_instale() {
        let actions = catalogo_windows();
        let mut sin_proveedor = std::collections::BTreeSet::new();
        for action in actions.iter().filter(|action| is_install_action(action)) {
            let Some(requirement) = action.requires_cmd.as_deref() else {
                continue;
            };
            if requirement.contains(':') || requirement.contains(' ') {
                continue;
            }
            if requirement_provider(requirement, &actions).is_none() {
                sin_proveedor.insert(format!("{requirement} ({})", action.id));
            }
        }
        assert!(
            sin_proveedor.is_empty(),
            "sin acción que los instale: {sin_proveedor:?}"
        );
    }

    #[test]
    fn los_requisitos_habituales_se_instalan_con_su_accion() {
        let actions = catalogo_windows();
        let provider = |requirement: &str| {
            requirement_provider(requirement, &actions).map(|action| action.id.as_str())
        };
        assert_eq!(provider("composer"), Some("windows-composer"));
        assert_eq!(provider("gem"), Some("winget-ruby"));
        assert_eq!(provider("dotnet"), Some("winget-dotnet"));
        assert_eq!(provider("cabal"), Some("windows-ghcup"));
        assert_eq!(provider("php"), Some("winget-php"));
        // Los frameworks de Python (`module:python:pip`) piden Python.
        assert_eq!(provider("python"), Some("winget-python"));
    }

    /// 20-12: un `NuGet.Config` sin orígenes rompía todo `dotnet tool`.
    #[test]
    fn sin_origenes_de_nuget_dotnet_tool_usa_nuget_org() {
        let vacio = "<?xml version=\"1.0\"?>\n<configuration>\n  <packageSources>\n  </packageSources>\n</configuration>";
        assert!(nuget_config_lacks_sources(vacio));
        assert!(nuget_config_lacks_sources(
            "<configuration></configuration>"
        ));
        let con = "<configuration><packageSources><add key=\"nuget.org\" value=\"https://api.nuget.org/v3/index.json\" /></packageSources></configuration>";
        assert!(!nuget_config_lacks_sources(con));

        let actions = catalogo_windows();
        let ef = actions
            .iter()
            .find(|action| action.id == "framework-dotnet-ef")
            .cloned()
            .unwrap();
        assert_eq!(with_nuget_source(ef.clone(), false).command, ef.command);
        let arreglada = with_nuget_source(ef, true);
        assert_eq!(
            arreglada.command,
            format!("dotnet tool install --global --add-source {NUGET_ORG_SOURCE} dotnet-ef")
        );
    }

    /// 20-12: `module:python:pip` se daba por cumplido sin mirar. Sin el
    /// intérprete, falta el intérprete (y su acción va delante).
    #[test]
    fn un_modulo_sin_su_interprete_pide_el_interprete() {
        let actions = catalogo_windows();
        let mut django = actions
            .iter()
            .find(|action| action.id == "framework-django")
            .unwrap()
            .clone();
        assert_eq!(django.requires_cmd.as_deref(), Some("module:python:pip"));
        django.requires_cmd = Some("module:interprete-que-no-existe-wt:pip".to_string());
        assert_eq!(
            missing_requirement(&django).as_deref(),
            Some("interprete-que-no-existe-wt")
        );
    }

    #[test]
    fn una_instalacion_lleva_delante_su_requisito_y_comprueba_que_ya_esta() {
        let actions = catalogo_windows();
        let laravel = actions
            .iter()
            .find(|action| action.id == "framework-laravel")
            .unwrap();
        let composer = requirement_provider("composer", &actions).unwrap();
        let combined = with_requirement(laravel, "composer", composer, "es");
        // Con otro idioma, tampoco los nombres quedan en español.
        let english = with_requirement(laravel, "composer", composer, "en");
        let english = install_actions::command_in("en", &english.command);
        assert!(
            english.starts_with("Write-Host 'First, installing composer ("),
            "{english}"
        );
        assert!(!english.contains("Instalar "), "{english}");
        assert_eq!(combined.shell.as_deref(), Some("powershell"));
        assert_eq!(combined.admin, laravel.admin || composer.admin);
        let script = &combined.command;
        // Primero Composer (de PowerShell, en su bloque), luego el PATH
        // releído, la comprobación y la acción de cmd por un .cmd temporal.
        let composer_at = script
            .find(&format!("& {{ {} }}", composer.command))
            .unwrap();
        let check_at = script
            .find("$wtMet = @(Get-Command 'composer' -All -CommandType Application")
            .unwrap();
        assert!(
            script.contains("$_.Source -notmatch 'WindowsApps'"),
            "un acceso de la Store no cuenta"
        );
        let laravel_at = script
            .find("composer global require laravel/installer")
            .unwrap();
        assert!(composer_at < check_at && check_at < laravel_at);
        assert!(script.contains("[Environment]::GetEnvironmentVariable('Path', 'User')"));
        assert!(script.contains("& cmd.exe /d /c $wtCmd"));
    }

    #[test]
    fn a_las_gemas_nativas_les_falta_el_devkit_y_se_instala_antes() {
        // 29-11: Rails, Jekyll, Puma y Sidekiq fallaban sin el DevKit.
        let actions = catalogo_windows();
        let rails = actions
            .iter()
            .find(|action| action.id == "framework-rails")
            .unwrap();
        let devkit_probe = rails.requires_cmd.as_deref().unwrap();
        assert!(devkit_probe.starts_with("powershell:"));
        let devkit = requirement_provider(devkit_probe, &actions).unwrap();
        assert_eq!(devkit.id, "windows-ruby-devkit");
        let combined = with_requirement(rails, devkit_probe, devkit, "es");
        // La sonda se repite en un PowerShell aparte (su exit cerraría este).
        assert!(combined
            .command
            .contains("& powershell -NoProfile -NonInteractive -EncodedCommand "));
        assert!(combined
            .command
            .contains("Antes hay que instalar Ruby · DevKit ("));
        // Las gemas sin extensiones nativas siguen pidiendo solo `gem`.
        let rake = actions
            .iter()
            .find(|action| action.id == "framework-rake")
            .unwrap();
        assert_eq!(rake.requires_cmd.as_deref(), Some("gem"));
    }

    #[test]
    fn sin_gsudo_se_instala_y_se_eleva_con_el() {
        let actions = catalogo_windows();
        let ssh = actions
            .iter()
            .find(|action| action.id == "winget-ssh")
            .unwrap();
        let gsudo = actions.iter().find(|action| action.id == GSUDO_ACTION_ID);
        assert!(gsudo.is_some());
        let script = with_gsudo_installed(ssh, gsudo, None);
        assert!(script.contains("gerardog.gsudo"));
        let found_at = script.find("$wtGsudo = (Get-Command gsudo.exe").unwrap();
        let elevated_at = script
            .find("& $wtGsudo powershell -NoProfile -ExecutionPolicy Bypass -EncodedCommand ")
            .unwrap();
        assert!(found_at < elevated_at);
        // Sin la acción del catálogo, WinGet directamente.
        assert!(
            with_gsudo_installed(ssh, None, None).contains("winget install --id gerardog.gsudo")
        );
    }

    #[cfg(windows)]
    #[test]
    fn los_scripts_de_requisitos_y_gsudo_son_powershell_valido() {
        let actions = catalogo_windows();
        let laravel = actions
            .iter()
            .find(|action| action.id == "framework-laravel")
            .unwrap();
        let composer = requirement_provider("composer", &actions).unwrap();
        let ssh = actions
            .iter()
            .find(|action| action.id == "winget-ssh")
            .unwrap();
        let gsudo = actions.iter().find(|action| action.id == GSUDO_ACTION_ID);
        for script in [
            with_requirement(laravel, "composer", composer, "es").command,
            with_gsudo_installed(ssh, gsudo, None),
        ] {
            let output = std::process::Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    &format!("$null = [ScriptBlock]::Create(@'\n{script}\n'@); 'ok'"),
                ])
                .output()
                .unwrap();
            assert!(
                String::from_utf8_lossy(&output.stdout).contains("ok"),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }

    #[test]
    fn el_catalogo_de_windows_marca_openssh_como_de_administrador() {
        let actions = install_actions::get_install_actions(
            &InstallContext {
                platform: "windows".into(),
                ..Default::default()
            },
            &Translator::default(),
        );
        let find = |id: &str| actions.iter().find(|action| action.id == id);
        assert!(find("winget-ssh").is_some_and(|action| action.admin));
        assert!(find("ssh-check").is_some_and(|action| !action.admin));
    }

    /// 06-12, build 113: tras instalar PostgreSQL, su «Ver versión» en la misma
    /// pestaña no encontraba `psql`. La acción añade al final de su PATH las
    /// carpetas que la app ve ahora y le faltan, sin repetir ni tapar nada.
    #[cfg(windows)]
    #[test]
    fn la_accion_ve_las_carpetas_que_la_app_acaba_de_anadir() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("path.txt");
        std::fs::write(&file, "C:\\Windows\\System32\r\nD:\\nuevo'o\\bin").unwrap();
        let script = format!(
            "$env:Path = 'C:\\Windows\\System32;C:\\otra'; {}Write-Output $env:Path",
            path_refresh_snippet(&file.to_string_lossy())
        );
        let output = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .output()
            .expect("Windows PowerShell");
        let text = String::from_utf8_lossy(&output.stdout);
        assert_eq!(
            text.trim(),
            "C:\\Windows\\System32;C:\\otra;D:\\nuevo'o\\bin",
            "{text}"
        );
    }

    #[test]
    fn el_guion_elevado_lleva_las_variables_de_la_carpeta_propia() {
        let prefix = elevated_environment_prefix(&[
            (
                "WTERMINAL_PROGRAMS".into(),
                r"D:\WTerminal\entornos\programas".into(),
            ),
            ("CARGO_HOME".into(), r"D:\o'brien\cargo".into()),
            ("MAL NOMBRE".into(), "x".into()),
        ]);
        assert_eq!(
            prefix,
            concat!(
                r"if (-not $env:WTERMINAL_PROGRAMS) { $env:WTERMINAL_PROGRAMS = 'D:\WTerminal\entornos\programas' }; ",
                r"if (-not $env:CARGO_HOME) { $env:CARGO_HOME = 'D:\o''brien\cargo' }; ",
            )
        );
        assert!(elevated_environment_prefix(&[]).is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn una_accion_de_administrador_se_eleva_con_gsudo_en_cada_shell() {
        let mut action =
            InstallAction::new("winget-ssh", "SSH", "Add-WindowsCapability -Online -Name X");
        action.shell = Some("powershell".into());
        let gsudo = r"C:\Program Files\gsudo\Current\gsudo.exe";
        let cmd = elevated_command(&action, gsudo, ShellKind::Cmd);
        assert!(
            cmd.starts_with("\"C:\\Program Files\\gsudo\\Current\\gsudo.exe\" powershell -NoProfile -ExecutionPolicy Bypass -EncodedCommand "),
            "{cmd}"
        );
        let ps = elevated_command(&action, gsudo, ShellKind::Powershell);
        assert!(
            ps.starts_with("& 'C:\\Program Files\\gsudo\\Current\\gsudo.exe' powershell "),
            "{ps}"
        );
        let bash = elevated_command(&action, gsudo, ShellKind::Bash);
        assert!(bash.starts_with("gsudo.exe powershell "), "{bash}");
        // Una orden que no es de PowerShell se eleva tal cual.
        let plain = InstallAction::new("wsl-update", "WSL", "wsl.exe --update");
        assert_eq!(
            elevated_command(&plain, r"C:\Windows\System32\sudo.exe", ShellKind::Cmd),
            "\"C:\\Windows\\System32\\sudo.exe\" wsl.exe --update"
        );
    }

    #[test]
    fn un_archivo_de_mix_se_ve_en_su_carpeta() {
        let dir =
            std::env::temp_dir().join(format!("wterminal-mix-archives-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("phx_new-1.8.17")).unwrap();
        assert!(mix_archive_in(&dir, "phx_new"));
        assert!(
            !mix_archive_in(&dir, "phx"),
            "un prefijo no basta: hace falta `<paquete>-`"
        );
        assert!(!mix_archive_in(&dir, "nerves_bootstrap"));
        assert!(!mix_archive_in(&dir.join("no-existe"), "phx_new"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn un_paquete_npm_con_version_se_busca_por_su_nombre() {
        assert_eq!(npm_package_name("typescript@5.9.3"), "typescript");
        assert_eq!(npm_package_name("ts-node"), "ts-node");
        assert_eq!(npm_package_name("@nestjs/cli"), "@nestjs/cli");
        assert_eq!(npm_package_name("@nestjs/cli@11.0.0"), "@nestjs/cli");
        let root = std::env::temp_dir().join(format!("wterminal-npm-root-{}", std::process::id()));
        std::fs::create_dir_all(root.join("typescript")).unwrap();
        std::fs::create_dir_all(root.join("ts-node")).unwrap();
        let output = format!("{}\n", root.display());
        assert!(npm_global_root_has_packages(
            &output,
            "typescript@5.9.3 ts-node@10.9.2"
        ));
        assert!(!npm_global_root_has_packages(
            &output,
            "typescript@5.9.3 vite"
        ));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn una_accion_de_administrador_larga_va_en_un_archivo_y_no_en_la_linea() {
        // 28-11: el script de Chocolatey con la plantilla de la carpeta propia
        // en `-EncodedCommand` pasaba de los 8191 caracteres de cmd («La línea
        // escrita es demasiado larga») y la acción ni empezaba.
        let dir = std::env::temp_dir().join(format!("wterminal-elevated-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = format!("Write-Output '{}'", "x".repeat(9000));
        let command = elevated_powershell_command(&script, Some(&dir));
        assert!(command.len() < 1000, "{command}");
        assert!(command.starts_with("powershell -NoProfile -ExecutionPolicy Bypass -File \""));
        // Ruta completa: vale desde cmd, PowerShell o bash (`%WSTERM_UI%` no).
        assert!(!command.contains('%'), "{command}");
        let path = command
            .trim_start_matches("powershell -NoProfile -ExecutionPolicy Bypass -File \"")
            .trim_end_matches('"');
        let written = std::fs::read(path).unwrap();
        assert!(written.starts_with(&[0xEF, 0xBB, 0xBF]), "UTF-8 con BOM");
        assert!(String::from_utf8_lossy(&written).contains(&"x".repeat(9000)));
        // Sin carpeta de sesión (pruebas), el script sigue codificado.
        assert!(elevated_powershell_command(&script, None).contains(" -EncodedCommand "));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ninguna_accion_de_powershell_pinta_la_barra_de_progreso() {
        // La barra se dibujaba arriba de la ventana y descolocaba el marco de
        // la acción (21-11, OpenSSH desde cmd).
        for (kind, transport) in [
            (ShellKind::Powershell, Transport::Native),
            (ShellKind::Bash, Transport::Msys),
            (ShellKind::Bash, Transport::Wsl),
            (ShellKind::Fish, Transport::Native),
        ] {
            let wrapped =
                wrap_powershell_command("Add-WindowsCapability -Online -Name X", kind, transport);
            // En bash y fish las comillas simples van escapadas a su manera.
            let progress = wrapped.find("$ProgressPreference = ");
            let order = wrapped.find("Add-WindowsCapability");
            assert!(
                wrapped.contains("SilentlyContinue") && progress.is_some() && progress < order,
                "{kind:?}/{transport:?}: {wrapped}"
            );
        }
    }

    #[test]
    fn en_powershell_un_throw_deja_viva_la_terminal_interactiva() {
        let wrapped = wrap_powershell_command(
            "throw 'fallo de prueba'",
            ShellKind::Powershell,
            Transport::Native,
        );
        assert!(wrapped.contains("catch { Write-Error $_ }"));
        assert!(!wrapped.contains("exit"));
    }

    #[test]
    fn desde_cmd_el_script_va_en_un_archivo_y_la_linea_no_lleva_nada_que_cmd_pueda_partir() {
        let dir = tempfile::tempdir().unwrap();
        let script = r#"Write-Host "a | b > c & d"; New-Item -ItemType Directory -Force -Path $env:TEMP | Out-Null"#;
        let line = cmd_powershell_command(script, Some(dir.path()));
        assert!(
            line.starts_with(
                "powershell -NoProfile -ExecutionPolicy Bypass -File \"%WSTERM_UI%\\ps-"
            ),
            "{line}"
        );
        assert!(
            !line.contains('|') && !line.contains('$') && !line.contains('>'),
            "{line}"
        );
        let name = line.rsplit('\\').next().unwrap().trim_end_matches('"');
        let bytes = std::fs::read(dir.path().join(name)).unwrap();
        assert!(
            bytes.starts_with(&[0xEF, 0xBB, 0xBF]),
            "sin BOM, Windows PowerShell lo leería en ANSI"
        );
        assert!(String::from_utf8_lossy(&bytes).contains(script));
    }

    #[test]
    fn sin_carpeta_de_sesion_cmd_recibe_el_script_codificado() {
        use base64::Engine as _;
        let script = r#"Write-Host "x | y""#;
        let line = cmd_powershell_command(script, None);
        let encoded = line
            .strip_prefix("powershell -NoProfile -ExecutionPolicy Bypass -EncodedCommand ")
            .unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .unwrap();
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        assert_eq!(
            String::from_utf16(&units).unwrap(),
            cmd_powershell_script(script)
        );
    }

    /// cmd.exe real: un script con comillas, tuberías y tildes corre entero, y
    /// el código de salida que ve `if errorlevel 1` es el mismo veredicto que
    /// en PowerShell, también con los códigos negativos de WinGet.
    #[cfg(windows)]
    #[test]
    fn desde_cmd_el_script_con_comillas_y_tuberias_corre_entero_con_su_codigo_de_salida() {
        use std::os::windows::process::CommandExt;
        let dir = tempfile::tempdir().unwrap();
        let run = |script: &str| {
            let line = cmd_powershell_command(script, Some(dir.path()));
            let salida = std::process::Command::new("cmd.exe")
                .args(["/d", "/c"])
                .raw_arg(format!(
                    "{line} & if errorlevel 1 (echo VEREDICTO-FALLO) else (echo VEREDICTO-BIEN)"
                ))
                .env(crate::console_ui::CMD_FRAME_DIR_VAR, dir.path())
                .output()
                .unwrap();
            format!(
                "{}{}",
                String::from_utf8_lossy(&salida.stdout),
                String::from_utf8_lossy(&salida.stderr)
            )
        };
        let bien = run(
            r#"$x = "uno | dos"; New-Item -ItemType Directory -Force -Path (Join-Path $env:WSTERM_UI 'sub') | Out-Null; if ('ñ'.Length -eq 1) { Write-Host "eco: $x utf8" }"#,
        );
        assert!(
            bien.contains("eco: uno | dos utf8")
                && bien.contains("VEREDICTO-BIEN")
                && !bien.contains("Out-Null"),
            "{bien}"
        );
        for script in ["cmd /c exit 3", "cmd /c exit -5", "throw 'fallo de prueba'"] {
            let mal = run(script);
            assert!(mal.contains("VEREDICTO-FALLO"), "{script}: {mal}");
        }
    }

    #[test]
    fn desde_una_shell_unix_el_script_va_entre_comillas_simples_para_que_no_se_interpole() {
        // En bash, "$env:Path" dentro de comillas dobles se expandiría antes de
        // llegar a PowerShell y el script llegaría roto.
        let wrapped = wrap_powershell_command("$env:Path", ShellKind::Bash, Transport::Msys);
        assert!(wrapped.starts_with("powershell -NoProfile"));
        // Entre comillas simples, detrás del `$ProgressPreference` (21-11).
        assert!(wrapped.contains(" -Command '$ProgressPreference"));
        assert!(wrapped.ends_with("; $env:Path'"));
    }

    #[test]
    fn desde_wsl_se_invoca_powershell_exe_para_distinguirlo_de_un_comando_de_linux() {
        let wrapped = wrap_powershell_command("ver", ShellKind::Bash, Transport::Wsl);
        assert!(wrapped.starts_with("powershell.exe "));
    }

    #[test]
    fn fish_escapa_las_comillas_con_barra_porque_no_admite_la_forma_de_bash() {
        let wrapped = wrap_powershell_command("Write-Host 'x'", ShellKind::Fish, Transport::Native);
        assert!(wrapped.ends_with("; Write-Host \\'x\\''"));
    }

    #[test]
    fn la_accion_dice_en_la_cabecera_que_hace_y_sobre_que_herramienta() {
        let mut action =
            InstallAction::new("winget-go-update", "Actualizar Go", "winget upgrade Go");
        action.verb = Some("Actualizar".to_string());
        // Dentro de un plegable la etiqueta corta ya no nombra la herramienta:
        // el asunto tiene que salir del subgrupo o la cabecera diria solo
        // "Actualizar a la ultima version" sin decir de que.
        action.subgroup = Some("Go".to_string());
        let notice = notice_for(&action, &action.command, &Translator::default());
        assert_eq!(notice.verb, "Actualizar");
        assert_eq!(notice.subject, "Go");
    }

    #[test]
    fn una_accion_suelta_usa_su_etiqueta_completa_como_asunto() {
        let action = InstallAction::new(
            "winget-upgrade",
            "Actualizar todo con winget",
            "winget upgrade --all",
        );
        let notice = notice_for(&action, &action.command, &Translator::default());
        assert_eq!(notice.subject, "Actualizar todo con winget");
    }

    #[test]
    fn el_aviso_de_la_accion_viaja_a_la_cabecera() {
        let mut action = InstallAction::new("winget-docker", "Docker", "winget install Docker");
        action.hint = Some("Requiere WSL2.".to_string());
        let notice = notice_for(&action, &action.command, &Translator::default());
        assert_eq!(notice.note.as_deref(), Some("Requiere WSL2."));
    }

    #[test]
    fn comprobar_accion_suelta_no_arrastra_otras_acciones_sin_subgrupo() {
        let anchor = InstallAction::new("tool-a", "Herramienta A", "a --version");
        let other = InstallAction::new("tool-b", "Herramienta B", "b --version");
        assert!(belongs_to_install_family(&anchor, &anchor));
        assert!(!belongs_to_install_family(&anchor, &other));
    }

    #[test]
    fn comprobar_familia_conserva_solo_el_mismo_ecosistema() {
        let mut anchor = InstallAction::new("python-install", "Instalar Python", "python");
        anchor.subgroup = Some("Python".to_string());
        let mut sibling = InstallAction::new("python-update", "Actualizar Python", "python");
        sibling.subgroup = Some("Python".to_string());
        let mut other = InstallAction::new("node-install", "Instalar Node", "node");
        other.subgroup = Some("Node.js".to_string());
        assert!(belongs_to_install_family(&anchor, &sibling));
        assert!(!belongs_to_install_family(&anchor, &other));
    }

    #[test]
    fn la_cache_de_una_familia_ausente_no_muestra_actualizar_ni_desinstalar() {
        let mut install = InstallAction::new("adb-install", "Instalar ADB", "install");
        install.group = "Android · ADB".to_string();
        install.subgroup = Some("ADB · Android Platform Tools".to_string());
        let mut update = InstallAction::new("adb-update", "Actualizar ADB", "update");
        update.group = install.group.clone();
        update.subgroup = install.subgroup.clone();
        update.verb = Some("Actualizar".to_string());
        let result = overlay_cached_statuses_with_cache(
            InstallList {
                actions: vec![install, update],
                complete: true,
            },
            vec![CachedInstallStatus {
                id: "adb-install".to_string(),
                installed: Some(false),
            }],
        );
        assert_eq!(result.actions.len(), 1);
        assert_eq!(result.actions[0].id, "adb-install");
        assert_eq!(result.actions[0].installed, Some(false));
    }

    #[test]
    fn una_cache_mezclada_no_activa_el_ciclo_si_la_instalacion_sigue_desconocida() {
        let mut install = InstallAction::new("adb-install", "Instalar ADB", "install");
        install.group = "Android · ADB".to_string();
        install.subgroup = Some("ADB · Android Platform Tools".to_string());
        let mut update = InstallAction::new("adb-update", "Actualizar ADB", "update");
        update.group = install.group.clone();
        update.subgroup = install.subgroup.clone();
        update.verb = Some("Actualizar".to_string());
        let result = overlay_cached_statuses_with_cache(
            InstallList {
                actions: vec![install, update],
                complete: true,
            },
            vec![CachedInstallStatus {
                id: "adb-update".to_string(),
                installed: Some(true),
            }],
        );
        assert_eq!(result.actions.len(), 2);
        assert!(result
            .actions
            .iter()
            .all(|action| action.installed.is_none()
                && action.detection_status == Some(DetectionStatus::Unknown)));
    }
}
