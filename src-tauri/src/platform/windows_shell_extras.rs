//! Lo que completa la integración con Windows: el acceso «WTerminal» del
//! buscador, qué terminal predeterminada tiene puesta Windows, y lo que se
//! enciende de fábrica, una vez por usuario y por versión.
//!
//! Los menús de las carpetas están en `explorer_menus`; las extensiones, en
//! `script_associations`; lo que escribían las versiones anteriores, en
//! `windows_shell_legacy`. Todo es por usuario, y el estado es lo que hay en el
//! registro: lo que se ve en Ajustes es lo que Windows usa.

use serde::Serialize;

use super::script_associations::ScriptAssociation;

/// El acceso directo que encuentra el buscador: solo el nombre del programa.
pub const SEARCH_SHORTCUT: &str = "WTerminal.lnk";
/// Los nombres que tuvo antes: se borran al ponerlo con el de ahora.
pub const LEGACY_SEARCH_SHORTCUTS: &[&str] = &["Terminal (WTerminal).lnk"];

/// La versión de lo de fábrica. Cada fila de la tabla (`scripts/runners.rs`)
/// dice en cuál llegaron su menú y su doble clic: al subirla, a quien tenía la
/// anterior solo se le enciende lo nuevo. La 7 trae todas las extensiones que
/// sabe ejecutar WTerminal y deja los tipos de archivo de las demás
/// aplicaciones como estaban. La 8 quita «Abrir con WTerminal» de cualquier
/// archivo (ahora tiene su casilla, apagada) y enciende la terminal
/// predeterminada.
pub const DEFAULTS_VERSION: u32 = 8;
/// Hasta esta se cambiaban los tipos de archivo de otras aplicaciones.
#[cfg_attr(not(windows), allow(dead_code))]
const LAST_LEGACY_VERSION: u32 = 6;

/// Los CLSID que se conocen de `HKCU\Console\%%Startup`, comprobados en el
/// código de Windows Terminal (`src/propslib/DelegationConfig.hpp` y su
/// `Package.appxmanifest`). Cualquier otro sale como `other`.
pub const DELEGATION_LET_WINDOWS_DECIDE: &str = "{00000000-0000-0000-0000-000000000000}";
pub const DELEGATION_CONHOST: &str = "{B23D10C0-E52E-411E-9D5B-C09FDF709C7D}";
pub const DELEGATION_WT_CONSOLE: &str = "{2EACA947-7F5F-4CFA-BA87-8F7FBEEFBE69}";
pub const DELEGATION_WT_TERMINAL: &str = "{E12CFF52-A866-4C77-9A90-F570A7AA2C6B}";
/// Los de la build de desarrollo de Windows Terminal (`DelegationConfig.hpp`).
pub const DELEGATION_WT_DEV_CONSOLE: &str = "{1F9F2BF5-5BC3-4F17-B0E6-912413F1F451}";
pub const DELEGATION_WT_DEV_TERMINAL: &str = "{051F34EE-C1FD-4B19-AF75-9BA54648434C}";

/// Donde queda el CLSID del servidor de `ITerminalHandoff` que recibe las
/// consolas en WTerminal (`default_terminal`, o la parte del sistema en
/// WinSlim). Solo si está y está registrado cuenta como terminal
/// predeterminada propia.
pub const HANDOFF_KEY: &str = r"Software\WTerminal\Handoff";
pub const HANDOFF_CLSID_VALUE: &str = "TerminalClsid";

/// Un CLSID con llaves (`{8-4-4-4-12}` hexadecimal), en mayúsculas; si no lo
/// es, `None`. Lo que escribe otro programa nunca se usa sin pasar por aquí.
pub fn normalize_clsid(raw: &str) -> Option<String> {
    let inner = raw.trim().strip_prefix('{')?.strip_suffix('}')?;
    let groups: Vec<&str> = inner.split('-').collect();
    let lengths = [8, 4, 4, 4, 12];
    let valid = groups.len() == lengths.len()
        && groups
            .iter()
            .zip(lengths)
            .all(|(group, len)| group.len() == len && group.chars().all(|c| c.is_ascii_hexdigit()));
    (valid && inner != "00000000-0000-0000-0000-000000000000")
        .then(|| format!("{{{}}}", inner.to_ascii_uppercase()))
}

/// Como `classify_delegation`, y `wterminal` si `DelegationTerminal` es el
/// CLSID del servidor propio.
pub fn classify_delegation_with_own(
    console: &str,
    terminal: &str,
    own: Option<&str>,
) -> &'static str {
    match (own, normalize_clsid(terminal)) {
        (Some(own), Some(terminal)) if own == terminal => "wterminal",
        _ => classify_delegation(console, terminal),
    }
}

/// Lo que hay en `%%Startup`, con nombre.
pub fn classify_delegation(console: &str, terminal: &str) -> &'static str {
    let console = console.trim().to_ascii_uppercase();
    let terminal = terminal.trim().to_ascii_uppercase();
    if console.is_empty() && terminal.is_empty() {
        return "windows";
    }
    match (console.as_str(), terminal.as_str()) {
        (DELEGATION_LET_WINDOWS_DECIDE, _) | ("", DELEGATION_LET_WINDOWS_DECIDE) => "windows",
        (DELEGATION_CONHOST, _) => "conhost",
        (DELEGATION_WT_CONSOLE, _) | (_, DELEGATION_WT_TERMINAL) => "windows-terminal",
        (DELEGATION_WT_DEV_CONSOLE, _) | (_, DELEGATION_WT_DEV_TERMINAL) => "windows-terminal-dev",
        _ => "other",
    }
}

/// La terminal predeterminada de Windows, tal como está.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DefaultTerminalStatus {
    /// `DelegationConsole`, tal cual (o vacío si no está).
    pub console: String,
    /// `DelegationTerminal`, tal cual.
    pub terminal: String,
    /// `windows` (que decida Windows), `conhost`, `windows-terminal`,
    /// `windows-terminal-dev`, `wterminal`, `other` o `unsupported`.
    pub choice: String,
    /// Si hay un servidor de traspaso para WTerminal, registrado de verdad.
    pub wterminal_receives: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ShellExtrasStatus {
    pub admin_menu: bool,
    /// «Abrir con WTerminal» en cualquier archivo.
    pub any_file: bool,
    pub search: bool,
    pub associations: Vec<ScriptAssociation>,
    pub default_terminal: DefaultTerminalStatus,
    /// La tubería de control de esta copia (`app/external_open.rs`).
    pub control_pipe: Option<String>,
}

#[cfg(windows)]
pub use system::*;

#[cfg(not(windows))]
pub fn status() -> ShellExtrasStatus {
    ShellExtrasStatus {
        default_terminal: DefaultTerminalStatus {
            choice: "unsupported".into(),
            ..DefaultTerminalStatus::default()
        },
        ..ShellExtrasStatus::default()
    }
}

#[cfg(windows)]
mod system {
    use super::*;
    use crate::platform::explorer_menus::{Menus, Part};
    use crate::platform::registry_hive::{ours_or_gone, Hive, STATE};
    use crate::platform::script_associations::{self as associations, Scripts};
    use crate::platform::windows_shell_legacy as legacy;
    use crate::scripts::runners::FileRunner;
    use std::path::{Path, PathBuf};
    use windows::core::{Interface, Result as WindowsResult, HSTRING};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED, STGM_READ,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink, SLGP_RAWPATH};

    /// Qué versión de lo de fábrica se aplicó ya a este usuario.
    pub const DEFAULTS: &str = "ExtrasDefaults";

    // ---- «WTerminal» en el buscador ----

    fn start_menu(base: PathBuf) -> PathBuf {
        base.join(r"Microsoft\Windows\Start Menu\Programs")
    }

    fn user_shortcut() -> Option<PathBuf> {
        Some(start_menu(dirs::data_dir()?).join(SEARCH_SHORTCUT))
    }

    /// El que pone el instalador para todos los usuarios.
    fn machine_shortcut() -> Option<PathBuf> {
        let data = std::env::var_os("ProgramData")?;
        Some(start_menu(PathBuf::from(data)).join(SEARCH_SHORTCUT))
    }

    /// Un acceso directo, en un hilo con su propio apartamento COM para no
    /// interferir con el de quien llama.
    fn with_link<T: Send + 'static>(
        work: impl FnOnce(&IShellLinkW, &IPersistFile) -> WindowsResult<T> + Send + 'static,
    ) -> Result<T, String> {
        std::thread::spawn(move || {
            // SAFETY: COM se inicia y se cierra en este mismo hilo, y los
            // objetos se sueltan antes de cerrarlo.
            unsafe {
                let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
                let result = (|| {
                    let link: IShellLinkW =
                        CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                    let file: IPersistFile = link.cast()?;
                    work(&link, &file)
                })();
                if initialized {
                    CoUninitialize();
                }
                result.map_err(|error: windows::core::Error| error.to_string())
            }
        })
        .join()
        .map_err(|_| "El hilo del acceso directo terminó mal".to_string())?
    }

    pub fn create_shortcut(path: &Path, target: &str, description: &str) -> Result<(), String> {
        let path = HSTRING::from(path.as_os_str());
        let target = HSTRING::from(target);
        let description = HSTRING::from(description);
        // SAFETY: las cadenas viven durante cada llamada.
        with_link(move |link, file| unsafe {
            link.SetPath(&target)?;
            link.SetDescription(&description)?;
            link.SetIconLocation(&target, 0)?;
            file.Save(&path, true)
        })
    }

    /// El ejecutable al que lleva un acceso directo, exista o no.
    fn shortcut_target(path: &Path) -> Option<String> {
        let path = HSTRING::from(path.as_os_str());
        // SAFETY: búfer propio; las cadenas viven durante cada llamada.
        with_link(move |link, file| unsafe {
            file.Load(&path, STGM_READ)?;
            let mut buffer = [0u16; 1024];
            link.GetPath(&mut buffer, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
            let end = buffer.iter().position(|unit| *unit == 0).unwrap_or(0);
            Ok(String::from_utf16_lossy(&buffer[..end]))
        })
        .ok()
        .filter(|target| !target.is_empty())
    }

    pub fn search_registered(menus: &Menus) -> bool {
        [user_shortcut(), machine_shortcut()]
            .into_iter()
            .flatten()
            .any(|path| path.is_file())
            && menus.registered(Part::TerminalAlias)
    }

    fn legacy_shortcuts() -> Vec<PathBuf> {
        let folder = user_shortcut().and_then(|path| path.parent().map(Path::to_path_buf));
        folder.map_or_else(Vec::new, |folder| {
            LEGACY_SEARCH_SHORTCUTS
                .iter()
                .map(|name| folder.join(name))
                .filter(|path| path.is_file())
                .collect()
        })
    }

    /// «WTerminal» en el menú Inicio del usuario y «terminal» en Win+R.
    pub fn set_search(menus: &Menus, enabled: bool) -> Result<(), String> {
        let shortcut = user_shortcut().ok_or("No se encontró la carpeta del menú Inicio.")?;
        for path in legacy_shortcuts() {
            let _ = std::fs::remove_file(path);
        }
        // La copia instalada ya tiene su «WTerminal» para todos: otro en el
        // menú del usuario saldría repetido en el buscador.
        if enabled && !machine_shortcut().is_some_and(|path| path.is_file()) {
            if let Some(folder) = shortcut.parent() {
                std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
            }
            let description = crate::i18n::Translator::new(&crate::i18n::active_language()).t(
                "integration.searchDescription",
                "Terminal: abre WTerminal (shells, WSL, Python y más en pestañas).",
            );
            create_shortcut(&shortcut, &menus.exe, &description)?;
        } else if removable_shortcut(&shortcut, &menus.exe) {
            std::fs::remove_file(&shortcut).map_err(|error| error.to_string())?;
        }
        if enabled || menus.registered_by_this_copy(Part::TerminalAlias) {
            menus.set(Part::TerminalAlias, enabled)?;
        }
        Ok(())
    }

    /// Si un acceso directo lleva a esta copia o a una que ya no existe.
    fn removable_shortcut(path: &Path, exe: &str) -> bool {
        path.is_file() && shortcut_target(path).is_some_and(|target| ours_or_gone(&target, exe))
    }

    /// El acceso del usuario que lleva a una copia que ya no existe pasa a esta.
    fn refresh_shortcut(menus: &Menus) -> bool {
        let gone = user_shortcut()
            .filter(|path| path.is_file())
            .and_then(|path| shortcut_target(&path))
            .is_some_and(|target| {
                crate::platform::registry_hive::points_to_missing_wterminal(&target)
            });
        gone && set_search(menus, true).is_ok()
    }

    // ---- Terminal predeterminada ----

    /// El CLSID del servidor propio, si es válido y está registrado.
    fn registered_handoff_clsid(hive: &Hive) -> Option<String> {
        let raw = hive.user_value(HANDOFF_KEY, HANDOFF_CLSID_VALUE)?;
        normalize_clsid(&raw).filter(|clsid| hive.class_exists(&format!(r"CLSID\{clsid}")))
    }

    fn default_terminal(hive: &Hive) -> DefaultTerminalStatus {
        let read = |name: &str| {
            hive.user_value(r"Console\%%Startup", name)
                .unwrap_or_default()
        };
        let console = read("DelegationConsole");
        let terminal = read("DelegationTerminal");
        let own = registered_handoff_clsid(hive);
        DefaultTerminalStatus {
            choice: classify_delegation_with_own(&console, &terminal, own.as_deref()).to_string(),
            console,
            terminal,
            wterminal_receives: own.is_some(),
        }
    }

    pub fn status() -> ShellExtrasStatus {
        let hive = Hive::system();
        let menus = Menus::of_this_copy(&hive).ok();
        let registered = |part| menus.as_ref().is_some_and(|menus| menus.registered(part));
        ShellExtrasStatus {
            admin_menu: registered(Part::Admin),
            any_file: registered(Part::AnyFile),
            search: menus.as_ref().is_some_and(search_registered),
            associations: associations::associations(),
            default_terminal: default_terminal(&hive),
            control_pipe: crate::platform::control_pipe::pipe_name(
                crate::platform::is_process_elevated(),
            ),
        }
    }

    // ---- Lo de fábrica ----

    /// Al arrancar. La primera vez, y al llegar una versión nueva de lo de
    /// fábrica, enciende lo que toca; las demás, pone al día lo registrado, se
    /// queda con lo de las copias que ya no existen y ofrece las extensiones
    /// cuyo programa acaba de aparecer.
    pub fn ensure_defaults(menus_off: bool) -> Result<(), String> {
        let hive = Hive::system();
        let menus = Menus::of_this_copy(&hive)?;
        let scripts = Scripts::of_this_copy(&hive)?;
        let applied = hive.user_number(STATE, DEFAULTS).unwrap_or(0);
        if applied >= DEFAULTS_VERSION {
            let changed = menus.refresh()
                + scripts.refresh()
                + scripts.offer_ready(&associations::offered)
                + usize::from(refresh_shortcut(&menus));
            if changed > 0 {
                associations::notify_association_change();
                log_info!(
                    "Integración con Windows puesta al día con esta copia",
                    serde_json::json!({ "changes": changed, "exe": menus.exe })
                );
            }
            return Ok(());
        }
        // Quien desmarca los menús en la guía de una copia sin instalar tampoco
        // quiere el acceso en Inicio; el instalador tiene su casilla.
        let search = (applied == 0
            && (!menus_off || crate::platform::first_run::has_installer_choice()))
            || (applied > 0 && applied < 4 && menus_off)
            || search_registered(&menus)
            || !legacy_shortcuts().is_empty();
        update(&menus, &scripts, applied, menus_off, &associations::offered);
        if search {
            if let Err(error) = set_search(&menus, true) {
                log_warn!(
                    "No se pudo crear el acceso «WTerminal» del buscador",
                    serde_json::json!({ "error": error })
                );
            }
        }
        hive.put_number(STATE, DEFAULTS, DEFAULTS_VERSION)?;
        associations::notify_association_change();
        log_info!(
            "Integración con Windows: lo de fábrica, aplicado",
            serde_json::json!({ "from": applied, "to": DEFAULTS_VERSION, "menusOff": menus_off })
        );
        Ok(())
    }

    /// Las extensiones y los menús, de la versión `applied` (0, ninguna) a esta. Con los menús apagados no se enciende nada nuevo.
    pub fn update(
        menus: &Menus,
        scripts: &Scripts,
        applied: u32,
        menus_off: bool,
        offered: &dyn Fn(&FileRunner) -> bool,
    ) {
        if applied <= LAST_LEGACY_VERSION {
            let had = legacy::read(scripts.hive);
            legacy::undo(scripts.hive);
            let had = |ext: &str| had.get(ext).copied().unwrap_or_default();
            scripts.apply_defaults(applied, menus_off, &had, offered);
        } else {
            let had = |ext: &str| scripts.switches(ext);
            scripts.apply_defaults(applied, menus_off, &had, offered);
        }
        // Hasta la 7 iba con los menús de las carpetas, sin casilla propia.
        if applied < 8 {
            menus.remove_part(Part::AnyFile);
        }
        // Lo que ya estaba puesto recibe lo que trae esta versión.
        for part in [Part::Menus, Part::Admin] {
            let first = part == Part::Admin && applied == 0 && !menus_off;
            if !first && !menus.present(part) {
                continue;
            }
            if let Err(error) = menus.set(part, true) {
                log_warn!(
                    "No se pudo poner una parte de los menús del Explorador",
                    serde_json::json!({ "part": format!("{part:?}"), "error": error })
                );
            }
        }
    }

    /// Desinstalación: fuera lo de esta copia y lo de las que ya no existen; lo
    /// de otra que sigue existiendo se queda. Si no queda nada, se olvida
    /// también lo recordado, y una reinstalación empieza de nuevo.
    pub fn remove(menus: &Menus, scripts: &Scripts) {
        let hive = scripts.hive;
        // Lo de las versiones anteriores, si nunca se llegó a actualizar.
        if hive.user_number(STATE, DEFAULTS).unwrap_or(0) <= LAST_LEGACY_VERSION {
            legacy::undo(hive);
        }
        menus.remove();
        scripts.remove();
        scripts.refresh_file_verb();
        if !menus.any_registered() && scripts.registered().is_empty() {
            hive.delete_tree(STATE);
        }
    }

    /// El acceso del menú Inicio del usuario, al desinstalar.
    pub fn remove_shortcut(exe: &str) {
        for path in legacy_shortcuts() {
            let _ = std::fs::remove_file(path);
        }
        if let Some(path) = user_shortcut().filter(|path| removable_shortcut(path, exe)) {
            let _ = std::fs::remove_file(path);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::platform::explorer_menus::Labels;
        use crate::platform::registry_hive::{TestHive, CLASSES};
        use crate::platform::script_associations::{Switches, Texts};
        use crate::scripts::runners::FILE_RUNNERS;

        const HERE: &str = r"C:\Program Files\WTerminal\wterminal.exe";

        fn copy<'a>(test: &'a TestHive, exe: &str) -> (Menus<'a>, Scripts<'a>) {
            let menus = Menus {
                hive: &test.hive,
                exe: exe.to_string(),
                labels: Labels {
                    here: "Abrir WTerminal aquí".into(),
                    open_with: "Abrir con WTerminal".into(),
                    admin: "Abrir WTerminal aquí como administrador".into(),
                },
            };
            let scripts = Scripts {
                hive: &test.hive,
                exe: exe.to_string(),
                texts: Texts {
                    run: "Ejecutar en WTerminal".into(),
                    open: "Abrir con WTerminal".into(),
                    description: "Terminal".into(),
                    file_type: "Archivo de {type}".into(),
                },
            };
            (menus, scripts)
        }

        #[test]
        fn un_acceso_directo_se_crea_y_dice_a_donde_lleva() {
            let folder = tempfile::tempdir().unwrap();
            let path = folder.path().join("WTerminal ñ.lnk");
            let target = folder.path().join("wterminal.exe");
            std::fs::write(&target, "").unwrap();
            let target = target.to_string_lossy().into_owned();
            create_shortcut(&path, &target, "Terminal").unwrap();
            assert_eq!(shortcut_target(&path), Some(target.clone()));
            assert!(removable_shortcut(&path, &target));
            // El de otra copia que existe no se toca; si deja de existir, sí.
            assert!(!removable_shortcut(&path, HERE));
            std::fs::remove_file(&target).unwrap();
            assert!(removable_shortcut(&path, HERE));
            // Uno que no se puede leer se deja.
            let broken = folder.path().join("roto.lnk");
            std::fs::write(&broken, "x").unwrap();
            assert_eq!(shortcut_target(&broken), None);
            assert!(!removable_shortcut(&broken, HERE));
        }

        #[test]
        fn la_primera_vez_se_enciende_todo_y_al_desinstalar_no_queda_nada() {
            let test = TestHive::new();
            let (menus, scripts) = copy(&test, HERE);
            update(&menus, &scripts, 0, false, &|_| true);
            menus.set(Part::Menus, true).unwrap();
            menus.set(Part::TerminalAlias, true).unwrap();
            scripts.refresh_file_verb();
            assert!(menus.registered(Part::Admin));
            assert_eq!(scripts.registered().len(), FILE_RUNNERS.len());
            remove(&menus, &scripts);
            let left: Vec<String> = test
                .user_dump()
                .into_iter()
                .filter(|line| line.to_lowercase().contains("wterminal") || line.contains('|'))
                .filter(|line| line != r"\Software\WTerminal")
                .collect();
            assert_eq!(left, Vec::<String>::new());
        }

        #[test]
        fn con_los_menus_apagados_no_se_enciende_nada() {
            let test = TestHive::new();
            let (menus, scripts) = copy(&test, HERE);
            update(&menus, &scripts, 0, true, &|_| true);
            assert!(!menus.any_registered());
            assert!(scripts.registered().is_empty());
        }

        #[test]
        fn una_version_nueva_no_vuelve_a_encender_lo_que_se_apago() {
            let test = TestHive::new();
            let (menus, scripts) = copy(&test, HERE);
            update(&menus, &scripts, 0, false, &|_| true);
            scripts.set(&["py".into()], "run", false).unwrap();
            scripts.set(&["py".into()], "default", false).unwrap();
            scripts.set(&["sh".into()], "default", false).unwrap();
            menus.set(Part::Admin, false).unwrap();
            let before = test.user_dump();
            update(&menus, &scripts, DEFAULTS_VERSION, false, &|_| true);
            assert_eq!(test.user_dump(), before);
            assert_eq!(scripts.switches("py"), Switches::default());
            assert!(!scripts.switches("sh").default_run);
        }

        #[test]
        fn los_menus_de_una_version_anterior_reciben_lo_que_les_falta() {
            let test = TestHive::new();
            let (menus, scripts) = copy(&test, HERE);
            for part in [Part::Menus, Part::Admin] {
                menus.set(part, true).unwrap();
            }
            // Las anteriores a la 7 no tenían los discos.
            test.hive.delete_tree(&format!(r"{CLASSES}\Drive"));
            assert!(!menus.registered(Part::Menus) && !menus.registered(Part::Admin));
            update(&menus, &scripts, LAST_LEGACY_VERSION, false, &|_| true);
            assert!(menus.registered(Part::Menus) && menus.registered(Part::Admin));
            // Apagados, siguen apagados.
            for part in [Part::Menus, Part::Admin] {
                menus.set(part, false).unwrap();
            }
            update(&menus, &scripts, LAST_LEGACY_VERSION, true, &|_| true);
            assert!(!menus.any_registered());
        }

        /// La 7 lo ponía en todos los archivos sin casilla para quitarlo.
        #[test]
        fn abrir_con_wterminal_en_cualquier_archivo_solo_si_se_enciende() {
            let test = TestHive::new();
            let (menus, scripts) = copy(&test, HERE);
            update(&menus, &scripts, 0, false, &|_| true);
            menus.set(Part::Menus, true).unwrap();
            assert!(!menus.registered(Part::AnyFile));
            menus.set(Part::AnyFile, true).unwrap();
            // Encendido por el usuario, las siguientes no lo quitan.
            update(&menus, &scripts, DEFAULTS_VERSION, false, &|_| true);
            assert!(menus.registered(Part::AnyFile));
            update(&menus, &scripts, 7, false, &|_| true);
            assert!(!menus.registered(Part::AnyFile) && menus.registered(Part::Menus));
            // El de otra copia que sigue ahí es suyo.
            let alive = std::env::current_exe().unwrap();
            let (other, _) = copy(&test, &alive.to_string_lossy());
            other.set(Part::AnyFile, true).unwrap();
            update(&menus, &scripts, 7, false, &|_| true);
            assert!(other.registered(Part::AnyFile));
        }

        #[test]
        fn al_quitar_una_copia_se_recuerda_lo_que_necesita_la_otra() {
            let test = TestHive::new();
            let alive = std::env::current_exe().unwrap();
            let (other_menus, _) = copy(&test, &alive.to_string_lossy());
            other_menus.set(Part::Menus, true).unwrap();
            other_menus.set(Part::AnyFile, true).unwrap();
            test.hive.put(STATE, "nota", "x").unwrap();
            let (menus, scripts) = copy(&test, HERE);
            menus.set(Part::Admin, true).unwrap();
            scripts.set(&["sh".into()], "run", true).unwrap();
            remove(&menus, &scripts);
            assert!(other_menus.registered(Part::Menus));
            assert!(test.hive.user_exists(STATE));
            // Los .sh de la que se fue vuelven a «Abrir con WTerminal».
            assert!(!test
                .hive
                .user_value(&format!(r"{CLASSES}\*\shell\WTerminal"), "AppliesTo")
                .unwrap()
                .contains("=.sh"));
            remove(&other_menus, &copy(&test, &alive.to_string_lossy()).1);
            assert!(!test.hive.user_exists(STATE));
        }

        #[test]
        fn la_terminal_predeterminada_propia_cuenta_si_esta_registrada() {
            let test = TestHive::new();
            let clsid = crate::platform::default_terminal::SERVER_CLSID;
            for (name, value) in [
                ("DelegationConsole", DELEGATION_WT_CONSOLE),
                ("DelegationTerminal", clsid),
            ] {
                test.hive.put(r"Console\%%Startup", name, value).unwrap();
            }
            test.hive
                .put(HANDOFF_KEY, HANDOFF_CLSID_VALUE, clsid)
                .unwrap();
            // Sin el servidor registrado, Windows no tiene a quién llamar.
            assert!(!default_terminal(&test.hive).wterminal_receives);
            test.hive
                .put(&format!(r"{CLASSES}\CLSID\{clsid}"), "", "WTerminal")
                .unwrap();
            let status = default_terminal(&test.hive);
            assert!(status.wterminal_receives);
            assert_eq!(status.choice, "wterminal");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lo_de_fabrica_llega_hasta_la_ultima_fila_de_la_tabla() {
        // Una extensión nueva con una versión mayor obliga a subir la de lo de
        // fábrica: si no, no le llegaría a quien ya lo tiene aplicado.
        let last = crate::scripts::runners::FILE_RUNNERS
            .iter()
            .map(|runner| {
                runner
                    .menu_since
                    .max(runner.double_click_since.unwrap_or(0))
            })
            .max();
        assert!(last <= Some(DEFAULTS_VERSION), "{last:?}");
        assert_eq!(SEARCH_SHORTCUT, "WTerminal.lnk");
    }

    #[test]
    fn la_terminal_predeterminada_se_reconoce_por_sus_clsid() {
        assert_eq!(classify_delegation("", ""), "windows");
        assert_eq!(
            classify_delegation(DELEGATION_LET_WINDOWS_DECIDE, DELEGATION_LET_WINDOWS_DECIDE),
            "windows"
        );
        assert_eq!(
            classify_delegation(DELEGATION_CONHOST, DELEGATION_CONHOST),
            "conhost"
        );
        assert_eq!(
            classify_delegation(
                &DELEGATION_WT_CONSOLE.to_ascii_lowercase(),
                DELEGATION_WT_TERMINAL
            ),
            "windows-terminal"
        );
        assert_eq!(
            classify_delegation(DELEGATION_WT_DEV_CONSOLE, DELEGATION_WT_DEV_TERMINAL),
            "windows-terminal-dev"
        );
        assert_eq!(
            classify_delegation("{11111111-2222-3333-4444-555555555555}", "{x}"),
            "other"
        );
    }

    #[test]
    fn la_terminal_propia_solo_cuenta_con_un_clsid_valido() {
        let own = "{12345678-ABCD-4ABC-8DEF-0123456789AB}";
        assert_eq!(
            normalize_clsid(&own.to_ascii_lowercase()).as_deref(),
            Some(own)
        );
        for bad in [
            "",
            "12345678-ABCD-4ABC-8DEF-0123456789AB",
            "{x}",
            "{12345678-ABCD-4ABC-8DEF-0123456789AZ}",
            DELEGATION_LET_WINDOWS_DECIDE,
            "{12345678-ABCD-4ABC-8DEF-0123456789AB}x",
        ] {
            assert_eq!(normalize_clsid(bad), None, "{bad}");
        }
        assert_eq!(
            classify_delegation_with_own("", &own.to_ascii_lowercase(), Some(own)),
            "wterminal"
        );
        assert_eq!(
            classify_delegation_with_own(DELEGATION_CONHOST, DELEGATION_CONHOST, Some(own)),
            "conhost"
        );
        assert_eq!(classify_delegation_with_own("", own, None), "other");
    }
}
