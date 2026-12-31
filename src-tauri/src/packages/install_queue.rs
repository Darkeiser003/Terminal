//! La cola que instala, uno tras otro y a la vista, lo que se marcó en el
//! instalador o lo que falta de un perfil. El orden y los avisos los lleva la
//! ventana (`install-queue.svelte.ts`); aquí se decide qué se lanza.
//!
//! Corre en una pestaña propia y reservada (`TabManager::reserve`): lo que el
//! usuario teclee en las demás no se mezcla con los instaladores, y en la suya
//! solo entra Ctrl+C. Ninguna acción hace preguntas ni espera un Intro.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tauri::{AppHandle, Emitter, State};

use super::commands::{self as install, DetectionDepth, InstallRunResult};
use crate::i18n::Translator;
use crate::install_actions::{self, InstallAction, WSL_BASE_ID, WSL_DISTRO, WSL_TOOL};
use crate::state::AppState;
use crate::store_adopt::MissingAction;
use crate::wsl_env::{ContextOptions, WslContext};

/// Lo elegido, en el orden en que se puede instalar y con su nombre: los
/// lenguajes antes que lo que se instala con ellos y WSL al final (la
/// plataforma, las distribuciones y lo de dentro), porque puede pedir reiniciar
/// Windows. Un programa de WSL va en cada distribución elegida.
pub fn queue_plan(ids: &[String]) -> Vec<MissingAction> {
    let t = Translator::new(&crate::i18n::active_language());
    plan(ids, &install::structural_catalog(&t), &t)
}

fn plan(ids: &[String], catalog: &[InstallAction], t: &Translator) -> Vec<MissingAction> {
    let chosen = |id: &str| ids.iter().any(|other| other == id);
    let item = |id: &str, label: String| MissingAction {
        id: id.to_string(),
        label,
    };
    let mut windows: Vec<&InstallAction> = catalog
        .iter()
        .filter(|action| chosen(&action.id) && !action.id.starts_with("wsl-"))
        .collect();
    windows.sort_by_key(|action| action.requires_cmd.is_some());
    let mut queue: Vec<MissingAction> = windows
        .into_iter()
        .map(|action| item(&action.id, action.name(&t.language)))
        .collect();

    let wsl = install_actions::wsl_installer_actions(t);
    let picked = |prefix: &str| -> Vec<&InstallAction> {
        wsl.iter()
            .filter(|action| action.id.starts_with(prefix) && chosen(&action.id))
            .collect()
    };
    let (distros, tools) = (picked(WSL_DISTRO), picked(WSL_TOOL));
    if chosen(WSL_BASE_ID) || !distros.is_empty() {
        queue.push(item(
            WSL_BASE_ID,
            t.t("action.wsl-install-base.label", "Activar WSL"),
        ));
    }
    let name = |action: &InstallAction| action.subgroup_item.clone().unwrap_or_default();
    for distro in &distros {
        queue.push(item(&distro.id, name(distro)));
    }
    for tool in &tools {
        // Sin distribución elegida va en la que ya hay (`in_default_distro`).
        if distros.is_empty() {
            queue.push(item(&tool.id, format!("{} · WSL", name(tool))));
        }
        for distro in &distros {
            queue.push(item(
                &format!(
                    "wsl-{}-{}",
                    &distro.id[WSL_DISTRO.len()..],
                    &tool.id[WSL_TOOL.len()..]
                ),
                format!("{} · {}", name(tool), name(distro)),
            ));
        }
    }
    // Lo que quedó de una cola anterior: un programa ya con su distribución.
    for id in ids {
        if id.starts_with("wsl-") && !queue.iter().any(|queued| &queued.id == id) {
            if let Some(label) = inside_label(id, &wsl) {
                queue.push(item(id, label));
            }
        }
    }
    queue
}

/// «Git · Debian» de `wsl-debian-git`.
fn inside_label(id: &str, wsl: &[InstallAction]) -> Option<String> {
    let name = |action: &InstallAction| action.subgroup_item.clone().unwrap_or_default();
    wsl.iter()
        .filter_map(|distro| Some((distro, distro.id.strip_prefix(WSL_DISTRO)?)))
        .find_map(|(distro, slug)| {
            let tool = id
                .strip_prefix("wsl-")?
                .strip_prefix(slug)?
                .strip_prefix('-')?;
            let tool = wsl
                .iter()
                .find(|action| action.id.strip_prefix(WSL_TOOL) == Some(tool))?;
            Some(format!("{} · {}", name(tool), name(distro)))
        })
}

/// Qué hacer con un elemento de la cola.
enum Step {
    Run(Box<InstallAction>),
    /// Ya estaba: no se toca.
    Already,
    /// WSL está activado, pero Windows aún no ha reiniciado.
    NeedsRestart,
    Failed(String),
}

fn wsl_step(id: &str, wsl: &WslContext, restart_pending: bool, t: &Translator) -> Step {
    if id == WSL_BASE_ID {
        return match (wsl.available, install_actions::wsl_actions(None, t).pop()) {
            (false, Some(action)) if !restart_pending => Step::Run(Box::new(action)),
            (false, _) => Step::NeedsRestart,
            (true, _) => Step::Already,
        };
    }
    if !wsl.available || (wsl.installed.is_empty() && restart_pending) {
        return Step::NeedsRestart;
    }
    if let Some(slug) = id.strip_prefix(WSL_DISTRO) {
        if wsl
            .installed
            .iter()
            .any(|distro| install_actions::safe_id(&distro.name) == slug)
        {
            return Step::Already;
        }
        return match install_actions::wsl_distro_unattended(slug, &wsl.online, t) {
            Some(action) => Step::Run(Box::new(action)),
            None => Step::Failed(t.t(
                "error.wslDistroGone",
                "Microsoft ya no ofrece esta distribución.",
            )),
        };
    }
    let id = match id.strip_prefix(WSL_TOOL) {
        Some(tool) => match wsl.installed.first() {
            Some(distro) => format!("wsl-{}-{tool}", install_actions::safe_id(&distro.name)),
            None => {
                return Step::Failed(t.t(
                    "error.wslNoDistro",
                    "No hay ninguna distribución de WSL donde instalarlo.",
                ))
            }
        },
        None => id.to_string(),
    };
    let actions = install_actions::wsl_actions(Some(wsl), t);
    if let Some(action) = actions.iter().find(|action| action.id == id) {
        return Step::Run(Box::new(action.clone()));
    }
    let present = ["-version", "-update", "-uninstall"];
    if actions.iter().any(|action| {
        action
            .id
            .strip_prefix(id.as_str())
            .is_some_and(|rest| present.contains(&rest))
    }) {
        return Step::Already;
    }
    Step::Failed(t.t(
        "error.wslToolGone",
        "La distribución no está instalada o no tiene ese paquete en sus repositorios.",
    ))
}

/// Windows tiene componentes a medio activar: hasta reiniciar no están.
fn restart_pending() -> bool {
    #[cfg(windows)]
    {
        winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
            .open_subkey(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending")
            .is_ok()
    }
    #[cfg(not(windows))]
    false
}

/// `install:queue-run`. Lanza un elemento de la cola en `tab_id`, la pestaña
/// que ya usa la cola, o en una nueva.
#[tauri::command(async)]
pub fn install_queue_run(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    tab_id: Option<String>,
    action_id: String,
) -> InstallRunResult {
    let t = Translator::new(&crate::i18n::active_language());
    install::invalidate_detection_caches();
    let catalog = install::structural_catalog(&t);
    let step = if action_id.starts_with("wsl-") {
        // La distribución o el paquete que se acaba de instalar tiene que verse.
        crate::wsl_env::reset_cache();
        let wsl = crate::wsl_env::get_wsl_context(ContextOptions {
            online: action_id.starts_with(WSL_DISTRO),
            details: true,
            probe: true,
        });
        wsl_step(&action_id, &wsl, restart_pending(), &t)
    } else {
        // Solo se mira este programa: la detección entera tarda decenas de
        // segundos y la cola la repetiría antes de cada uno.
        match catalog.iter().find(|action| action.id == action_id) {
            None => Step::Failed(t.t(
                "error.actionGone",
                "La acción ya no está disponible; refresca el panel.",
            )),
            Some(action) => {
                let checked =
                    install::check_actions(vec![action.clone()], DetectionDepth::Full).pop();
                // La comprobación quita de la lista lo que ya está.
                match checked {
                    None => Step::Already,
                    Some(_) => Step::Run(Box::new(action.clone())),
                }
            }
        }
    };
    let action = match step {
        Step::Run(action) => *action,
        Step::Already => {
            return InstallRunResult {
                ok: true,
                already: true,
                ..Default::default()
            }
        }
        Step::NeedsRestart => {
            return InstallRunResult {
                needs_restart: true,
                ..Default::default()
            }
        }
        Step::Failed(error) => return InstallRunResult::failed(error),
    };
    let current = tab_id.and_then(|id| Some((id.clone(), state.tabs.environment_of(&id)?, false)));
    let Some(target) = current.or_else(|| install::queue_tab(&app, &state)) else {
        return InstallRunResult::failed(t.t(
            "error.noShell",
            "No hay una shell disponible para ejecutar esta acción.",
        ));
    };
    // En Linux `sudo` pide la contraseña en la propia pestaña.
    // shortcut: allí lo tecleado sí llega al instalador, reservarla cuando la
    // contraseña se pida fuera.
    state.tabs.reserve(&target.0, cfg!(windows));
    install::launch(
        &state,
        action,
        &catalog,
        &|| catalog.clone(),
        target,
        true,
        &t,
    )
}

/// `install:queue-release`. La cola ha acabado con su pestaña.
#[tauri::command]
pub fn install_queue_release(state: State<'_, Arc<AppState>>, tab_id: String) {
    state.tabs.reserve(&tab_id, false);
    CLOSE_ASKED.store(false, Ordering::SeqCst);
}

/// `install:queue-cut`. Ctrl+C no ha bastado para saltar el que se instala.
#[tauri::command(async)]
pub fn install_queue_cut(state: State<'_, Arc<AppState>>, tab_id: String) {
    state.tabs.kill_running(&tab_id);
}

/// Ya se ha preguntado si cerrar con la cola en marcha: la segunda vez, cierra.
static CLOSE_ASKED: AtomicBool = AtomicBool::new(false);

/// Cerrar la ventana corta lo que se está instalando: antes se pregunta.
pub fn confirm_close(window: &tauri::Window, api: &tauri::CloseRequestApi) {
    use tauri::Manager;
    let Some(state) = window.app_handle().try_state::<Arc<AppState>>() else {
        return;
    };
    let question = if state.tabs.any_reserved() {
        "install-queue-close"
    } else if crate::preferences::current().close_warning && state.tabs.any_running() {
        "running-commands-close"
    } else {
        return;
    };
    if !CLOSE_ASKED.swap(true, Ordering::SeqCst) {
        api.prevent_close();
        let _ = window.emit(question, ());
    }
}

/// `install:queue-keep-open`. El usuario prefiere no cerrar.
#[tauri::command]
pub fn install_queue_keep_open() {
    CLOSE_ASKED.store(false, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wsl_env::{InstalledDistro, OnlineDistro};

    fn t() -> Translator {
        Translator::new("es")
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|id| id.to_string()).collect()
    }

    fn queued(list: &[&str]) -> Vec<String> {
        plan(&ids(list), &install::structural_catalog(&t()), &t())
            .into_iter()
            .map(|item| item.id)
            .collect()
    }

    fn distro(name: &str, manager: &str, tools: &[&str]) -> InstalledDistro {
        InstalledDistro {
            name: name.into(),
            shell: "bash".into(),
            package_manager: Some(manager.into()),
            shells: ids(&["bash", "sh"]),
            tools: ids(tools),
            detailed: true,
            probe_error: false,
            listing_error: false,
            previous_inventory: false,
            unrunnable: Vec::new(),
            host_files_hidden: false,
        }
    }

    fn wsl(installed: Vec<InstalledDistro>) -> WslContext {
        WslContext {
            available: true,
            installed,
            online: vec![OnlineDistro {
                name: "Debian".into(),
                friendly_name: "Debian GNU/Linux".into(),
            }],
        }
    }

    fn kind(step: Step) -> String {
        match step {
            Step::Run(action) => action.id.clone(),
            Step::Already => "ya".into(),
            Step::NeedsRestart => "reiniciar".into(),
            Step::Failed(_) => "fallo".into(),
        }
    }

    #[test]
    fn lo_de_wsl_va_al_final_y_en_cada_distribucion_elegida() {
        let queue = queued(&[
            "wsl-tool-git",
            "wsl-distro-ubuntu",
            "wsl-tool-node",
            "wsl-distro-debian",
        ]);
        assert_eq!(
            queue,
            [
                "wsl-install-base",
                "wsl-distro-ubuntu",
                "wsl-distro-debian",
                "wsl-ubuntu-git",
                "wsl-debian-git",
                "wsl-ubuntu-node",
                "wsl-debian-node",
            ]
        );
        // Sin elegir distribución, en la que ya haya; y no se activa nada más.
        assert_eq!(queued(&["wsl-tool-git"]), ["wsl-tool-git"]);
        assert_eq!(queued(&["wsl-install-base"]), ["wsl-install-base"]);
        assert!(queued(&["no-existe", "wsl-nada"]).is_empty());
    }

    /// Lo que se guarda a medias vuelve entero y con el mismo nombre.
    #[test]
    fn una_cola_a_medias_sigue_por_donde_iba() {
        let catalog = install::structural_catalog(&t());
        let first = plan(&ids(&["wsl-distro-debian", "wsl-tool-git"]), &catalog, &t());
        let left: Vec<String> = first[2..].iter().map(|item| item.id.clone()).collect();
        let again = plan(&left, &catalog, &t());
        assert_eq!(again.len(), 1);
        assert_eq!(
            (&again[0].id, &again[0].label),
            (&first[2].id, &first[2].label)
        );
        assert_eq!(again[0].label, "Git · Debian GNU/Linux");
    }

    #[cfg(windows)]
    #[test]
    fn los_lenguajes_van_antes_que_lo_que_se_instala_con_ellos() {
        let queue = queued(&["framework-django", "winget-go", "winget-jq"]);
        assert_eq!(queue.last().map(String::as_str), Some("framework-django"));
        assert_eq!(queue.len(), 3);
        // «Instalando Go», no «Instalando Instalar Go (winget)».
        for item in plan(
            &ids(&[
                "winget-go",
                "winget-git",
                "windows-composer",
                "ahk2exe-install",
                "adb-install",
            ]),
            &install::structural_catalog(&t()),
            &t(),
        ) {
            assert!(
                !item.label.starts_with("Instalar") && !item.label.contains("(winget)"),
                "{}",
                item.label
            );
        }
    }

    #[test]
    fn wsl_se_activa_y_espera_al_reinicio_sin_volver_a_pedirlo() {
        let off = WslContext::default();
        assert_eq!(
            kind(wsl_step("wsl-install-base", &off, false, &t())),
            "wsl-install-base"
        );
        // Activado y sin reiniciar: ni se repite ni se da por fallido.
        for id in ["wsl-install-base", "wsl-distro-debian", "wsl-debian-git"] {
            assert_eq!(kind(wsl_step(id, &off, true, &t())), "reiniciar", "{id}");
        }
        assert_eq!(
            kind(wsl_step("wsl-distro-debian", &wsl(vec![]), true, &t())),
            "reiniciar"
        );
        // Con una distribución que ya funciona, un reinicio pendiente es de otra cosa.
        let working = wsl(vec![distro("Ubuntu", "apt", &[])]);
        assert_eq!(
            kind(wsl_step("wsl-distro-debian", &working, true, &t())),
            "wsl-distro-debian"
        );
        assert_eq!(
            kind(wsl_step("wsl-install-base", &working, true, &t())),
            "ya"
        );
    }

    #[test]
    fn la_distribucion_se_instala_sin_abrirla_ni_preguntar_el_usuario() {
        let Step::Run(action) = wsl_step("wsl-distro-debian", &wsl(vec![]), false, &t()) else {
            panic!("no se lanza");
        };
        assert!(
            !action.command.contains("--install -d"),
            "{}",
            action.command
        );
        assert_eq!(
            action
                .command
                .matches("--install --no-launch -d 'Debian'")
                .count(),
            2
        );
        // Aunque la lista de Microsoft no responda.
        let mut offline = wsl(vec![]);
        offline.online.clear();
        assert_eq!(
            kind(wsl_step("wsl-distro-kali-linux", &offline, false, &t())),
            "wsl-distro-kali-linux"
        );
        let there = wsl(vec![distro("Debian", "apt", &[])]);
        assert_eq!(
            kind(wsl_step("wsl-distro-debian", &there, false, &t())),
            "ya"
        );
        assert_eq!(
            kind(wsl_step("wsl-distro-inventada", &there, false, &t())),
            "fallo"
        );
    }

    #[test]
    fn los_programas_de_wsl_van_en_su_distribucion_y_dicen_si_no_pueden() {
        let there = wsl(vec![
            distro("Ubuntu", "apt", &["git"]),
            distro("Debian", "apt", &[]),
        ]);
        let run = |id: &str| kind(wsl_step(id, &there, false, &t()));
        assert_eq!(run("wsl-debian-git"), "wsl-debian-git");
        assert_eq!(run("wsl-ubuntu-git"), "ya");
        assert_eq!(
            run("wsl-tool-jq"),
            "wsl-ubuntu-jq",
            "sin elegir, en la predeterminada"
        );
        assert_eq!(run("wsl-debian-deno"), "fallo", "apt no tiene Deno");
        assert_eq!(
            kind(wsl_step("wsl-tool-git", &wsl(vec![]), false, &t())),
            "fallo"
        );
    }
}
