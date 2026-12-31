//! Permite invocar WTerminal como `wterminal` desde shells del usuario.
//!
//! Windows registra solo el PATH de HKCU y avisa a las aplicaciones del
//! cambio. Linux crea un lanzador gestionado en `~/.local/bin` y añade esa
//! carpeta a los perfiles de shell más comunes. No necesita permisos root.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathIntegrationStatus {
    pub supported: bool,
    pub enabled: bool,
    pub command: String,
    pub location: Option<String>,
    pub note: String,
}

fn should_auto_enable(preference: Option<bool>, enabled: bool) -> bool {
    preference != Some(false) && !enabled
}

fn e2e_skips_path_auto() -> bool {
    std::env::var("LTERMINAL_E2E_DISABLE_PATH_AUTO").as_deref() == Ok("1")
}

/// Misma carpeta en un PATH de Windows: sin comillas, sin barra final, con
/// cualquier barra y sin distinguir mayúsculas.
fn same_windows_dir(left: &str, right: &str) -> bool {
    let normalize = |value: &str| {
        value
            .trim()
            .trim_matches('"')
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase()
    };
    normalize(left) == normalize(right)
}

/// 21-12 (Romen: ¿por qué está el Escritorio en el PATH?): una copia portable
/// ejecutada desde el Escritorio se añadía sola, y DELANTE, al PATH del
/// usuario. En una carpeta que usa todo el mundo (Escritorio, Descargas,
/// Documentos, la carpeta personal, los temporales) cualquier `git.exe` o
/// `python.exe` que caiga allí taparía al de verdad. Desde ahí no se añade
/// sola; desde Ajustes se puede seguir activando a mano.
#[cfg_attr(not(windows), allow(dead_code))]
fn shared_user_folder(dir: &str, shared: &[String]) -> bool {
    shared.iter().any(|folder| same_windows_dir(dir, folder))
}

/// Lo registrado es una carpeta distinta de la de esta copia en la que ya no
/// hay ningún WTerminal (el portable se borró o se movió): la entrada del
/// PATH sobra.
#[cfg_attr(not(windows), allow(dead_code))]
fn stale_registration(registered: Option<&str>, own: &str, has_app: &dyn Fn(&str) -> bool) -> bool {
    registered.is_some_and(|path| !same_windows_dir(path, own) && !has_app(path))
}

/// Lo registrado es de otra copia de WTerminal (un portable junto a la
/// instalada, por ejemplo) si apunta a otro sitio que sigue existiendo: al
/// desinstalar esta copia no se toca, o la otra perdería su integración. Si ya
/// no existe, nadie lo usa y se limpia como propio.
pub fn owned_by_other_copy(
    registered: Option<&str>,
    own: &str,
    exists: &dyn Fn(&str) -> bool,
) -> bool {
    registered.is_some_and(|path| !same_windows_dir(path, own) && exists(path))
}

/// El PATH sin esa carpeta; lo demás, tal cual (también un `;` final, que dejan
/// algunos instaladores).
#[cfg_attr(not(windows), allow(dead_code))]
fn path_without(path: &str, dir: &str) -> String {
    path.split(';')
        .filter(|entry| !same_windows_dir(entry, dir))
        .collect::<Vec<_>>()
        .join(";")
}

/// El PATH con esa carpeta la primera y una sola vez.
#[cfg_attr(not(windows), allow(dead_code))]
fn path_with_first(path: &str, dir: &str) -> String {
    let rest = path_without(path, dir);
    if rest.is_empty() {
        dir.to_string()
    } else {
        format!("{dir};{rest}")
    }
}

/// PATH de usuario con las carpetas `bin` de las herramientas centralizadas.
/// Quita las que WTerminal añadió antes y ya no tocan, añade al final las que
/// faltan (al final: no tapan nada que el usuario ya tuviera) y devuelve
/// también cuáles son suyas: una carpeta que ya estaba en el PATH no se apunta
/// como añadida, así que nunca se quita al desactivarlo. Un `;` final se
/// conserva.
pub fn path_with_tool_bins(
    path: &str,
    previously_added: &[String],
    desired: &[String],
) -> (String, Vec<String>) {
    let mut entries: Vec<String> = path
        .split(';')
        .filter(|_| !path.is_empty())
        .filter(|entry| {
            let ours = previously_added
                .iter()
                .any(|added| same_windows_dir(entry, added));
            let wanted = desired.iter().any(|dir| same_windows_dir(entry, dir));
            !ours || wanted
        })
        .map(str::to_string)
        .collect();
    let mut added = Vec::new();
    for dir in desired {
        let present = entries.iter().any(|entry| same_windows_dir(entry, dir));
        let was_ours = previously_added
            .iter()
            .any(|previous| same_windows_dir(previous, dir));
        if !present {
            let trailing = entries.last().is_some_and(|entry| entry.is_empty());
            entries.insert(entries.len() - usize::from(trailing), dir.clone());
            added.push(dir.clone());
        } else if was_ours {
            added.push(dir.clone());
        }
    }
    (entries.join(";"), added)
}

/// Al desinstalar, una carpeta de herramientas (una `bin` del PATH o el valor
/// de una variable como `CARGO_HOME`) se queda si existe y no cae dentro de lo
/// que el desinstalador va a borrar (`going_away`). Antes se quitaba todo
/// aunque la carpeta propia se conservara: Rust dejaba de funcionar fuera de
/// WTerminal hasta volver a abrirlo (29-11, VM nueva).
pub fn survives_uninstall(
    dir: &str,
    going_away: &[std::path::PathBuf],
    exists: &dyn Fn(&str) -> bool,
) -> bool {
    let normalize = |value: &str| {
        value
            .trim()
            .trim_matches('"')
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase()
    };
    let target = normalize(dir);
    exists(dir)
        && !going_away.iter().any(|gone| {
            let gone = normalize(&gone.to_string_lossy());
            target == gone || target.starts_with(&format!("{gone}\\"))
        })
}

/// Qué hacer con una variable de herramientas en el entorno del usuario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VariableChange {
    Set(String, String),
    Remove(String),
}

/// Variables de herramientas del entorno del usuario: las que WTerminal
/// publicó antes (`previous`, con el valor que escribió) frente a las que
/// necesitan ahora sus carpetas `bin` (`desired`). `current` lee el valor
/// actual. Solo se toca lo propio: una variable que el usuario ya tenía (o
/// cambió después a mano) no se pisa ni se borra, y tampoco se apunta como
/// propia. Devuelve los cambios y la nueva lista de variables propias.
pub fn tool_variable_changes(
    previous: &[(String, String)],
    desired: &[(String, String)],
    current: &dyn Fn(&str) -> Option<String>,
) -> (Vec<VariableChange>, Vec<(String, String)>) {
    let same_name = |left: &str, right: &str| left.eq_ignore_ascii_case(right);
    let ours_with = |name: &str, value: &str| {
        previous
            .iter()
            .any(|(old, old_value)| same_name(old, name) && same_windows_dir(old_value, value))
    };
    let mut changes = Vec::new();
    let mut owned = Vec::new();
    for (name, value) in desired {
        match current(name) {
            None => {
                changes.push(VariableChange::Set(name.clone(), value.clone()));
                owned.push((name.clone(), value.clone()));
            }
            Some(existing) if same_windows_dir(&existing, value) => {
                if ours_with(name, &existing) {
                    owned.push((name.clone(), value.clone()));
                }
            }
            Some(existing) if ours_with(name, &existing) => {
                // La puso WTerminal con otra carpeta (cambió la raíz).
                changes.push(VariableChange::Set(name.clone(), value.clone()));
                owned.push((name.clone(), value.clone()));
            }
            Some(_) => {}
        }
    }
    for (name, old_value) in previous {
        if desired.iter().any(|(wanted, _)| same_name(wanted, name)) {
            continue;
        }
        if current(name).is_some_and(|existing| same_windows_dir(&existing, old_value)) {
            changes.push(VariableChange::Remove(name.clone()));
        }
    }
    (changes, owned)
}

/// Pone en el PATH del usuario las carpetas `bin` de «Herramientas y lenguajes
/// nuevos» mientras la integración con el PATH esté activa, y las quita si se
/// apaga la categoría o la integración: lo que se instala desde WTerminal se ve
/// en cualquier terminal. Con ellas van las variables que esas carpetas
/// necesitan (`PYTHONUSERBASE` para los lanzadores de `pip --user`): sin ella,
/// `ipython` estaba en el PATH pero fallaba con «No module named 'IPython'».
/// Nunca en pruebas (`LTERMINAL_E2E_DISABLE_PATH_AUTO`).
pub fn sync_tool_bins() -> Result<(), String> {
    // Los tests de unidad que guardan ajustes tampoco tocan el PATH real.
    if cfg!(test) || e2e_skips_path_auto() {
        return Ok(());
    }
    host::sync_tool_bins(
        &crate::config::toolchain_store::published_bin_dirs(),
        &crate::config::toolchain_store::published_variables(),
    )
}

/// Avisa a Windows (y a las ventanas abiertas) de que cambió una variable
/// de entorno del usuario. Lo usan los ajustes de programas (22-11).
#[cfg(windows)]
pub fn notify_environment_changed() {
    host::broadcast_environment_change();
}

#[cfg(windows)]
mod host {
    use super::PathIntegrationStatus;
    use std::path::{Path, PathBuf};
    use winreg::{enums::*, RegKey, RegValue};

    const ENVIRONMENT: &str = r"Environment";
    const STATE: &str = r"Software\WTerminal\PathIntegration";

    fn exe_directory() -> Result<PathBuf, String> {
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        exe.parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| "No se pudo resolver la carpeta de WTerminal".into())
    }

    fn equal_path(left: &str, right: &str) -> bool {
        let normalize = |value: &str| {
            value
                .trim()
                .trim_matches('"')
                .replace('/', "\\")
                .trim_end_matches('\\')
                .to_ascii_lowercase()
        };
        normalize(left) == normalize(right)
    }

    fn read_path() -> (String, Option<RegType>) {
        let key = RegKey::predef(HKEY_CURRENT_USER);
        let Ok(environment) = key.open_subkey_with_flags(ENVIRONMENT, KEY_READ) else {
            return (String::new(), None);
        };
        let Ok(value) = environment.get_raw_value("Path") else {
            return (String::new(), None);
        };
        let path = environment.get_value("Path").unwrap_or_default();
        (path, Some(value.vtype))
    }

    fn write_path(path: &str, value_type: Option<RegType>) -> Result<(), String> {
        let key = RegKey::predef(HKEY_CURRENT_USER);
        let (environment, _) = key
            .create_subkey(ENVIRONMENT)
            .map_err(|error| format!("No se pudo abrir el PATH del usuario: {error}"))?;
        if path.is_empty() {
            let _ = environment.delete_value("Path");
        } else {
            let kind = value_type
                .filter(|kind| *kind == REG_SZ || *kind == REG_EXPAND_SZ)
                .unwrap_or(REG_EXPAND_SZ);
            let mut bytes: Vec<u8> = path.encode_utf16().flat_map(u16::to_le_bytes).collect();
            bytes.extend_from_slice(&[0, 0]);
            environment
                .set_raw_value(
                    "Path",
                    &RegValue {
                        vtype: kind,
                        bytes: bytes.into(),
                    },
                )
                .map_err(|error| format!("No se pudo guardar el PATH del usuario: {error}"))?;
        }
        broadcast_environment_change();
        Ok(())
    }

    fn registered_path() -> Option<String> {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(STATE, KEY_READ)
            .ok()?
            .get_value("RegisteredPath")
            .ok()
    }

    fn registered_entry_was_added() -> bool {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(STATE, KEY_READ)
            .ok()
            .and_then(|state| state.get_value::<u32, _>("AddedEntry").ok())
            .is_some_and(|value| value != 0)
    }

    fn auto_add_preference() -> Option<bool> {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(STATE, KEY_READ)
            .ok()?
            .get_value::<u32, _>("AutoAdd")
            .ok()
            .map(|value| value != 0)
    }

    fn save_auto_add_preference(enabled: bool) -> Result<(), String> {
        if super::e2e_skips_path_auto() {
            return Ok(());
        }
        let root = RegKey::predef(HKEY_CURRENT_USER);
        let (state, _) = root
            .create_subkey(STATE)
            .map_err(|error| format!("No se pudo guardar la preferencia del PATH: {error}"))?;
        state
            .set_value("AutoAdd", &u32::from(enabled))
            .map_err(|error| error.to_string())
    }

    fn save_registered_path(path: Option<(&str, bool)>) -> Result<(), String> {
        let root = RegKey::predef(HKEY_CURRENT_USER);
        if let Some((path, added_entry)) = path {
            let (state, _) = root
                .create_subkey(STATE)
                .map_err(|error| format!("No se pudo guardar el estado del PATH: {error}"))?;
            state
                .set_value("RegisteredPath", &path)
                .and_then(|()| state.set_value("AddedEntry", &u32::from(added_entry)))
                .map_err(|error| error.to_string())?;
        } else if let Ok(state) = root.open_subkey_with_flags(STATE, KEY_WRITE) {
            let _ = state.delete_value("RegisteredPath");
            let _ = state.delete_value("AddedEntry");
        }
        Ok(())
    }

    pub(super) fn broadcast_environment_change() {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use std::ptr::null_mut;
        const HWND_BROADCAST: isize = 0xffff;
        const WM_SETTINGCHANGE: u32 = 0x001a;
        const SMTO_ABORTIFHUNG: u32 = 0x0002;
        #[link(name = "user32")]
        unsafe extern "system" {
            fn SendMessageTimeoutW(
                hwnd: isize,
                msg: u32,
                wparam: usize,
                lparam: *const u16,
                flags: u32,
                timeout: u32,
                result: *mut usize,
            ) -> isize;
        }
        let setting: Vec<u16> = OsStr::new("Environment")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                0,
                setting.as_ptr(),
                SMTO_ABORTIFHUNG,
                5000,
                null_mut(),
            );
        }
    }

    pub fn status() -> Result<PathIntegrationStatus, String> {
        let (path, _) = read_path();
        let registered = registered_path();
        let enabled = registered
            .as_deref()
            .is_some_and(|entry| path.split(';').any(|part| equal_path(part, entry)));
        Ok(PathIntegrationStatus {
            supported: true,
            enabled,
            command: "wterminal".into(),
            location: registered.or_else(|| exe_directory().ok().map(|path| path.display().to_string())),
            note: "WTerminal se añade automáticamente al PATH del usuario al iniciar por primera vez. Puedes desactivarlo aquí; las consolas abiertas deben reiniciarse para recibir cambios.".into(),
        })
    }

    pub fn set_enabled(enabled: bool) -> Result<PathIntegrationStatus, String> {
        let (path, kind) = read_path();
        if enabled {
            let directory = exe_directory()?;
            let directory = directory.to_string_lossy().into_owned();
            let previous = registered_path();
            let previous_was_added = registered_entry_was_added();
            let already_present = path.split(';').any(|entry| equal_path(entry, &directory));
            let added_entry = !already_present
                || (previous_was_added
                    && previous
                        .as_deref()
                        .is_some_and(|old| equal_path(old, &directory)));
            let others = match previous.as_deref().filter(|_| previous_was_added) {
                Some(old) => super::path_without(&path, old),
                None => path,
            };
            write_path(&super::path_with_first(&others, &directory), kind)?;
            save_registered_path(Some((&directory, added_entry)))?;
            let process_path = std::env::var("PATH").unwrap_or_default();
            if !process_path
                .split(';')
                .any(|entry| equal_path(entry, &directory))
            {
                std::env::set_var("PATH", format!("{directory};{process_path}"));
            }
        } else {
            remove_registered_entry()?;
        }
        save_auto_add_preference(enabled)?;
        // Las carpetas bin de las herramientas van y vienen con la integración.
        if let Err(error) = super::sync_tool_bins() {
            log_warn!(
                "No se pudieron actualizar las carpetas de herramientas en el PATH",
                serde_json::json!({ "error": error })
            );
        }
        status()
    }

    /// Quita del PATH la carpeta de WTerminal, si la añadió él, y olvida que
    /// estaba registrada.
    fn remove_registered_entry() -> Result<(), String> {
        let previous = registered_path();
        if let Some(directory) = previous.as_deref().filter(|_| registered_entry_was_added()) {
            let process_path = std::env::var("PATH").unwrap_or_default();
            let (stored_path, kind) = read_path();
            write_path(&super::path_without(&stored_path, directory), kind)?;
            std::env::set_var("PATH", super::path_without(&process_path, directory));
        }
        save_registered_path(None)
    }

    /// Quita del PATH la carpeta de esta copia, conste o no que la añadió
    /// WTerminal, y nada más.
    pub fn forget_own_directory() -> Result<(), String> {
        let (stored, kind) = read_path();
        let next = super::path_without(&stored, &exe_directory()?.to_string_lossy());
        if next != stored {
            write_path(&next, kind)?;
        }
        Ok(())
    }

    /// Desinstalación: fuera la carpeta de WTerminal del PATH; las `bin` y las
    /// variables de herramientas que puso él, solo si apuntan a algo que el
    /// desinstalador va a borrar (`going_away`) o que ya no existe. Lo que se
    /// queda sigue apuntado como propio (`ToolBinDirs`, `ToolVariables`): una
    /// reinstalación lo reconoce, y una desinstalación posterior que borre la
    /// carpeta propia lo quita. Nunca vuelve a poner lo que el usuario quitó.
    pub fn uninstall_cleanup(going_away: &[PathBuf]) -> Result<(), String> {
        remove_registered_entry()?;
        let keeps = |value: &str| {
            super::survives_uninstall(value, going_away, &|path| Path::new(path).exists())
        };
        let (stored, kind) = read_path();
        // La carpeta de esta copia desaparece: su entrada sobra aunque no conste
        // que la añadió WTerminal.
        let path = super::path_without(&stored, &exe_directory()?.to_string_lossy());
        let previous_bins = added_tool_bins();
        let kept_bins: Vec<String> = previous_bins
            .iter()
            .filter(|dir| {
                keeps(dir)
                    && path
                        .split(';')
                        .any(|entry| super::same_windows_dir(entry, dir))
            })
            .cloned()
            .collect();
        let (next, added) = super::path_with_tool_bins(&path, &previous_bins, &kept_bins);
        let previous_variables = added_tool_variables();
        let kept_variables: Vec<(String, String)> = previous_variables
            .iter()
            .filter(|(name, value)| {
                keeps(value)
                    && read_user_variable(name)
                        .is_some_and(|current| super::same_windows_dir(&current, value))
            })
            .cloned()
            .collect();
        let (changes, owned) =
            super::tool_variable_changes(&previous_variables, &kept_variables, &read_user_variable);
        apply_variable_changes(&changes)?;
        if next != stored {
            write_path(&next, kind)?;
        } else if !changes.is_empty() {
            broadcast_environment_change();
        }
        forget_state()?;
        save_added_tool_bins(&added)?;
        save_added_tool_variables(&owned)?;
        if !added.is_empty() || !owned.is_empty() {
            log_info!(
                "Desinstalación: se conservan las herramientas de la carpeta propia en el entorno del usuario",
                serde_json::json!({ "dirs": added, "variables": owned })
            );
        }
        Ok(())
    }

    /// Carpetas del perfil que usa todo el mundo (ver `shared_user_folder`).
    /// Esta copia se abrió desde una carpeta donde cae cualquier descarga.
    pub fn in_shared_folder() -> bool {
        exe_directory()
            .is_ok_and(|own| super::shared_user_folder(&own.to_string_lossy(), &shared_folders()))
    }

    fn shared_folders() -> Vec<String> {
        [
            dirs::home_dir(),
            dirs::desktop_dir(),
            dirs::download_dir(),
            dirs::document_dir(),
            Some(std::env::temp_dir()),
        ]
        .into_iter()
        .flatten()
        .map(|dir| dir.to_string_lossy().into_owned())
        .collect()
    }

    /// La carpeta tiene un ejecutable de WTerminal (instalado o portable).
    fn has_wterminal(dir: &str) -> bool {
        std::fs::read_dir(dir).is_ok_and(|entries| {
            entries.filter_map(Result::ok).any(|entry| {
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                name.starts_with("wterminal") && name.ends_with(".exe")
            })
        })
    }

    pub fn ensure_default_enabled() -> Result<(), String> {
        let own = exe_directory()?.to_string_lossy().into_owned();
        let registered = registered_path();
        // Una entrada que puso WTerminal y ya no lleva a ningún WTerminal se
        // quita; así la copia que arranca puede ocupar su lugar.
        if registered_entry_was_added()
            && super::stale_registration(registered.as_deref(), &own, &has_wterminal)
        {
            remove_registered_entry()?;
            log_info!(
                "Quitada del PATH una carpeta de WTerminal que ya no tiene WTerminal",
                serde_json::json!({ "path": registered })
            );
        }
        if !super::should_auto_enable(auto_add_preference(), status()?.enabled) {
            return Ok(());
        }
        if in_shared_folder() {
            log_info!(
                "WTerminal no se añade solo al PATH desde una carpeta compartida (Escritorio, Descargas…); se puede activar en Ajustes",
                serde_json::json!({ "path": own })
            );
            return Ok(());
        }
        set_enabled(true).map(|_| ())
    }

    pub fn registered_by_other_copy() -> Result<bool, String> {
        let own = exe_directory()?;
        Ok(super::owned_by_other_copy(
            registered_path().as_deref(),
            &own.to_string_lossy(),
            &|path| Path::new(path).exists(),
        ))
    }

    /// Borra todo el estado de la integración (`RegisteredPath`, `AutoAdd`,
    /// carpetas y variables propias). Solo tras `set_enabled(false)`, que ya
    /// ha usado ese estado para saber qué quitar.
    pub fn forget_state() -> Result<(), String> {
        match RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(STATE) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!(
                "No se pudo borrar el estado de la integración con el PATH: {error}"
            )),
        }
    }

    const TOOL_BINS: &str = "ToolBinDirs";

    /// Carpetas de herramientas que WTerminal añadió al PATH del usuario.
    fn added_tool_bins() -> Vec<String> {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(STATE, KEY_READ)
            .ok()
            .and_then(|state| state.get_value::<String, _>(TOOL_BINS).ok())
            .map(|value| {
                value
                    .split(';')
                    .filter(|entry| !entry.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn save_added_tool_bins(dirs: &[String]) -> Result<(), String> {
        let root = RegKey::predef(HKEY_CURRENT_USER);
        if dirs.is_empty() {
            if let Ok(state) = root.open_subkey_with_flags(STATE, KEY_WRITE) {
                let _ = state.delete_value(TOOL_BINS);
            }
            return Ok(());
        }
        let (state, _) = root
            .create_subkey(STATE)
            .map_err(|error| format!("No se pudo guardar el estado del PATH: {error}"))?;
        state
            .set_value(TOOL_BINS, &dirs.join(";"))
            .map_err(|error| error.to_string())
    }

    const TOOL_VARIABLES: &str = "ToolVariables";

    /// Variables de herramientas que WTerminal escribió, `NOMBRE=valor` por
    /// línea, con el valor que escribió.
    fn added_tool_variables() -> Vec<(String, String)> {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(STATE, KEY_READ)
            .ok()
            .and_then(|state| state.get_value::<String, _>(TOOL_VARIABLES).ok())
            .map(|value| {
                value
                    .lines()
                    .filter_map(|line| line.split_once('='))
                    .map(|(name, value)| (name.to_string(), value.to_string()))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn save_added_tool_variables(variables: &[(String, String)]) -> Result<(), String> {
        let root = RegKey::predef(HKEY_CURRENT_USER);
        if variables.is_empty() {
            if let Ok(state) = root.open_subkey_with_flags(STATE, KEY_WRITE) {
                let _ = state.delete_value(TOOL_VARIABLES);
            }
            return Ok(());
        }
        let (state, _) = root
            .create_subkey(STATE)
            .map_err(|error| format!("No se pudo guardar el estado del PATH: {error}"))?;
        let text = variables
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join("\n");
        state
            .set_value(TOOL_VARIABLES, &text)
            .map_err(|error| error.to_string())
    }

    fn read_user_variable(name: &str) -> Option<String> {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(ENVIRONMENT, KEY_READ)
            .ok()?
            .get_value::<String, _>(name)
            .ok()
            .filter(|value| !value.is_empty())
    }

    fn apply_variable_changes(changes: &[super::VariableChange]) -> Result<(), String> {
        let (environment, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(ENVIRONMENT)
            .map_err(|error| format!("No se pudo abrir el entorno del usuario: {error}"))?;
        for change in changes {
            match change {
                super::VariableChange::Set(name, value) => environment
                    .set_value(name, value)
                    .map_err(|error| format!("No se pudo guardar {name}: {error}"))?,
                super::VariableChange::Remove(name) => {
                    let _ = environment.delete_value(name);
                }
            }
        }
        Ok(())
    }

    pub fn sync_tool_bins(
        desired: &[PathBuf],
        variables: &[(String, String)],
    ) -> Result<(), String> {
        let enabled = status()?.enabled;
        let desired: Vec<String> = if enabled {
            desired
                .iter()
                .map(|dir| dir.to_string_lossy().into_owned())
                .collect()
        } else {
            Vec::new()
        };
        let previous = added_tool_bins();
        let (path, kind) = read_path();
        let (next, added) = super::path_with_tool_bins(&path, &previous, &desired);

        let wanted_variables = if enabled { variables } else { &[] };
        let (variable_changes, owned_variables) = super::tool_variable_changes(
            &added_tool_variables(),
            wanted_variables,
            &read_user_variable,
        );
        apply_variable_changes(&variable_changes)?;
        save_added_tool_variables(&owned_variables)?;

        if next != path {
            // `write_path` avisa a las aplicaciones del cambio de entorno, que
            // incluye también las variables recién escritas.
            write_path(&next, kind)?;
        } else if !variable_changes.is_empty() {
            broadcast_environment_change();
        }
        if next != path || !variable_changes.is_empty() {
            log_info!(
                "Carpetas y variables de herramientas de WTerminal en el entorno del usuario",
                serde_json::json!({ "dirs": added, "variables": owned_variables })
            );
        }
        save_added_tool_bins(&added)
    }

    #[cfg(test)]
    pub(super) fn same_path(left: &str, right: &str) -> bool {
        equal_path(left, right)
    }
}

#[cfg(target_os = "linux")]
mod host {
    use super::PathIntegrationStatus;
    use std::path::{Path, PathBuf};

    const START: &str = "# >>> WTerminal managed PATH >>>";
    const END: &str = "# <<< WTerminal managed PATH <<<";
    const ADDED_SEPARATOR: &str = "# WTerminal added a line break before this block";
    const LAUNCHER_MARKER: &str = "# WTerminal managed launcher v1";

    fn auto_add_preference_path() -> Result<PathBuf, String> {
        Ok(crate::paths::user_data_dir().join("path-integration-auto"))
    }

    fn auto_add_preference() -> Result<Option<bool>, String> {
        match std::fs::read_to_string(auto_add_preference_path()?) {
            Ok(value) if value.trim() == "enabled" => Ok(Some(true)),
            Ok(value) if value.trim() == "disabled" => Ok(Some(false)),
            Ok(_) => Err("La preferencia automática del PATH no es válida".into()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    fn save_auto_add_preference(enabled: bool) -> Result<(), String> {
        if super::e2e_skips_path_auto() {
            return Ok(());
        }
        let path = auto_add_preference_path()?;
        let value = if enabled { "enabled\n" } else { "disabled\n" };
        write_atomic(&path, value)
    }

    fn home() -> Result<PathBuf, String> {
        dirs::home_dir().ok_or_else(|| "No se pudo resolver la carpeta personal".into())
    }

    fn launcher_path() -> Result<PathBuf, String> {
        Ok(home()?.join(".local/bin/wterminal"))
    }

    fn app_executable() -> Result<PathBuf, String> {
        if let Some(path) = crate::install_dir::appimage_path() {
            return Ok(path);
        }
        std::env::current_exe().map_err(|error| error.to_string())
    }

    fn shell_files(root: &Path) -> Vec<(PathBuf, bool)> {
        vec![
            (root.join(".profile"), false),
            (root.join(".bashrc"), false),
            (root.join(".zprofile"), false),
            (root.join(".zshenv"), false),
            (root.join(".config/fish/config.fish"), true),
        ]
    }

    fn managed_block(fish: bool, added_separator: bool) -> String {
        let separator = if added_separator {
            format!("{ADDED_SEPARATOR}\n")
        } else {
            String::new()
        };
        if fish {
            format!("{START}\n{separator}fish_add_path -- \"$HOME/.local/bin\"\n{END}")
        } else {
            format!("{START}\n{separator}case \":$PATH:\" in *\":$HOME/.local/bin:\"*) ;; *) export PATH=\"$HOME/.local/bin:$PATH\" ;; esac\n{END}")
        }
    }

    fn update_block(contents: &str, fish: bool, enabled: bool) -> Result<String, String> {
        let start = contents.find(START);
        let end = contents.find(END);
        let mut result = match (start, end) {
            (Some(start), Some(end)) if end >= start => {
                let after = end + END.len();
                let block_added_separator = contents[start..end].contains(ADDED_SEPARATOR);
                let mut prefix = &contents[..start];
                if block_added_separator {
                    prefix = prefix.strip_suffix('\n').unwrap_or(prefix);
                }
                let suffix = contents[after..].strip_prefix('\n').unwrap_or(&contents[after..]);
                let mut text = String::new();
                text.push_str(prefix);
                text.push_str(suffix);
                text
            }
            (None, None) => contents.to_string(),
            _ => return Err("El bloque de PATH gestionado en un perfil de shell está dañado; no se ha modificado".into()),
        };
        if enabled {
            let added_separator = !result.is_empty() && !result.ends_with('\n');
            if added_separator {
                result.push('\n');
            }
            result.push_str(&managed_block(fish, added_separator));
            result.push('\n');
        }
        Ok(result)
    }

    fn write_atomic(path: &Path, contents: &str) -> Result<(), String> {
        let existing_permissions = std::fs::metadata(path)
            .ok()
            .map(|metadata| metadata.permissions());
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let temp = path.with_extension(format!("wterminal-{}.tmp", std::process::id()));
        std::fs::write(&temp, contents).map_err(|error| error.to_string())?;
        if let Some(permissions) = existing_permissions {
            if let Err(error) = std::fs::set_permissions(&temp, permissions) {
                let _ = std::fs::remove_file(&temp);
                return Err(error.to_string());
            }
        }
        std::fs::rename(&temp, path).map_err(|error| {
            let _ = std::fs::remove_file(&temp);
            error.to_string()
        })
    }

    fn update_shell_files(enabled: bool) -> Result<(), String> {
        let root = home()?;
        for (path, fish) in shell_files(&root) {
            let effective_path = match std::fs::symlink_metadata(&path) {
                Ok(metadata) if metadata.file_type().is_symlink() => {
                    path.canonicalize().map_err(|error| {
                        format!("No se pudo resolver el perfil {}: {error}", path.display())
                    })?
                }
                _ => path.clone(),
            };
            let contents = match std::fs::read_to_string(&effective_path) {
                Ok(contents) => contents,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(error) => {
                    return Err(format!(
                        "No se pudo leer {}: {error}",
                        effective_path.display()
                    ))
                }
            };
            let updated = update_block(&contents, fish, enabled)?;
            if updated != contents {
                write_atomic(&effective_path, &updated)?;
            }
        }
        Ok(())
    }

    fn has_managed_launcher(path: &Path) -> bool {
        std::fs::read_to_string(path)
            .is_ok_and(|contents| contents.starts_with(&format!("#!/bin/sh\n{LAUNCHER_MARKER}\n")))
    }

    fn shell_quote(path: &str) -> String {
        format!("'{}'", path.replace('\'', "'\\''"))
    }

    fn update_process_path(bin: &Path, enabled: bool) {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut entries: Vec<PathBuf> = std::env::split_paths(&path).collect();
        let equal = |entry: &PathBuf| {
            entry.canonicalize().unwrap_or_else(|_| entry.clone())
                == bin.canonicalize().unwrap_or_else(|_| bin.to_path_buf())
        };
        if enabled && !entries.iter().any(&equal) {
            entries.insert(0, bin.to_path_buf());
        } else if !enabled {
            entries.retain(|entry| !equal(entry));
        }
        if let Ok(value) = std::env::join_paths(entries) {
            std::env::set_var("PATH", value);
        }
    }

    pub fn status() -> Result<PathIntegrationStatus, String> {
        let path = launcher_path()?;
        let enabled = has_managed_launcher(&path);
        Ok(PathIntegrationStatus {
            supported: true,
            enabled,
            command: "wterminal".into(),
            location: Some(path.display().to_string()),
            note: "WTerminal crea automáticamente el comando wterminal al iniciar por primera vez y añade ~/.local/bin a Bash, Zsh y Fish. Puedes desactivarlo aquí.".into(),
        })
    }

    pub fn set_enabled(enabled: bool) -> Result<PathIntegrationStatus, String> {
        let path = launcher_path()?;
        let bin = path.parent().ok_or("Ruta de lanzador no válida")?;
        if enabled {
            let existing_is_symlink = std::fs::symlink_metadata(&path)
                .is_ok_and(|metadata| metadata.file_type().is_symlink());
            if path.exists() && (existing_is_symlink || !has_managed_launcher(&path)) {
                return Err(format!(
                    "Ya existe {} y no pertenece a WTerminal; no se ha sobrescrito",
                    path.display()
                ));
            }
            std::fs::create_dir_all(bin).map_err(|error| error.to_string())?;
            let target = app_executable()?.to_string_lossy().into_owned();
            let launcher = format!(
                "#!/bin/sh\n{LAUNCHER_MARKER}\nexec {} \"$@\"\n",
                shell_quote(&target)
            );
            write_atomic(&path, &launcher)?;
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
                .map_err(|error| error.to_string())?;
            update_shell_files(true)?;
        } else {
            if path.exists() {
                if !has_managed_launcher(&path) {
                    return Err(format!(
                        "{} no pertenece a WTerminal; no se ha eliminado",
                        path.display()
                    ));
                }
                std::fs::remove_file(&path).map_err(|error| error.to_string())?;
            }
            update_shell_files(false)?;
        }
        update_process_path(bin, enabled);
        save_auto_add_preference(enabled)?;
        status()
    }

    pub fn ensure_default_enabled() -> Result<(), String> {
        if !super::should_auto_enable(auto_add_preference()?, status()?.enabled) {
            return Ok(());
        }
        set_enabled(true).map(|_| ())
    }

    /// En Linux las carpetas de herramientas van, por ahora, solo delante en
    /// el PATH de WTerminal: el bloque gestionado de los perfiles de shell solo
    /// añade `~/.local/bin`.
    pub fn sync_tool_bins(
        _desired: &[PathBuf],
        _variables: &[(String, String)],
    ) -> Result<(), String> {
        Ok(())
    }

    /// En Linux no hay desinstalador que llame a esto.
    pub fn registered_by_other_copy() -> Result<bool, String> {
        Ok(false)
    }

    /// En Linux no hay desinstalador que llame a esto.
    pub fn forget_state() -> Result<(), String> {
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn update_block_for_test(
        contents: &str,
        fish: bool,
        enabled: bool,
    ) -> Result<String, String> {
        update_block(contents, fish, enabled)
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod host {
    use super::PathIntegrationStatus;

    pub fn status() -> Result<PathIntegrationStatus, String> {
        Ok(PathIntegrationStatus {
            supported: false,
            enabled: false,
            command: "wterminal".into(),
            location: None,
            note: "Añadir WTerminal al PATH solo está disponible en Windows y Linux.".into(),
        })
    }

    pub fn set_enabled(_enabled: bool) -> Result<PathIntegrationStatus, String> {
        Err("Añadir WTerminal al PATH solo está disponible en Windows y Linux.".into())
    }

    pub fn ensure_default_enabled() -> Result<(), String> {
        Ok(())
    }

    pub fn sync_tool_bins(
        _desired: &[std::path::PathBuf],
        _variables: &[(String, String)],
    ) -> Result<(), String> {
        Ok(())
    }

    pub fn registered_by_other_copy() -> Result<bool, String> {
        Ok(false)
    }

    pub fn forget_state() -> Result<(), String> {
        Ok(())
    }
}

#[cfg(windows)]
pub use host::in_shared_folder;
pub use host::{set_enabled, status};

/// Registra WTerminal en el PATH la primera vez. La desactivación explícita en
/// Ajustes se conserva entre inicios; la integración de otras aplicaciones
/// sigue siendo responsabilidad de cada herramienta que las instala.
pub fn ensure_default_enabled() -> Result<(), String> {
    if e2e_skips_path_auto() {
        return Ok(());
    }
    host::ensure_default_enabled()
}

/// Desinstalación: quita su carpeta del PATH y las carpetas `bin` y variables
/// de herramientas que apuntan a lo que el desinstalador borra (`going_away`,
/// vacío si se conserva la carpeta propia), y olvida su estado. Lo que se
/// queda en la carpeta propia (toolchains de Rust, programas…) sigue en el
/// entorno del usuario: antes se quitaba todo y Rust dejaba de funcionar fuera
/// de WTerminal (29-11). No se usa `set_enabled(false)`, que además guarda «el
/// usuario la desactivó» (`AutoAdd = 0`): esa preferencia sobrevivía a la
/// desinstalación y una reinstalación ya no se añadía sola al PATH. Si la
/// integración es de otra copia, se queda como está (desinstalar esta le
/// quitaba el PATH y las herramientas al portable), menos la carpeta de esta,
/// que desaparece: con un portable abierto después, se quedaba (27-12).
pub fn uninstall_cleanup(going_away: &[std::path::PathBuf]) -> Result<(), String> {
    if host::registered_by_other_copy()? {
        #[cfg(windows)]
        host::forget_own_directory()?;
        return Ok(());
    }
    #[cfg(windows)]
    {
        host::uninstall_cleanup(going_away)
    }
    #[cfg(not(windows))]
    {
        let _ = going_away;
        host::set_enabled(false)?;
        host::forget_state()
    }
}

#[tauri::command]
pub fn path_integration_status() -> Result<PathIntegrationStatus, String> {
    status()
}

#[tauri::command(async)]
pub fn path_integration_set(enabled: bool) -> Result<PathIntegrationStatus, String> {
    set_enabled(enabled)
}

#[cfg(test)]
mod tests {
    use super::{
        path_with_first, path_with_tool_bins, path_without, shared_user_folder, stale_registration,
        survives_uninstall, tool_variable_changes, VariableChange,
    };

    #[test]
    fn no_se_anade_solo_desde_el_escritorio_ni_descargas() {
        let shared = vec![
            r"C:\Users\Ana\Desktop".to_string(),
            r"C:\Users\Ana\Downloads".to_string(),
        ];
        assert!(shared_user_folder(r"c:\users\ana\desktop\", &shared));
        assert!(shared_user_folder(r"C:\Users\Ana\Downloads", &shared));
        assert!(!shared_user_folder(
            r"C:\Users\Ana\AppData\Local\WTerminal",
            &shared
        ));
        assert!(!shared_user_folder(
            r"C:\Users\Ana\Desktop\WTerminal",
            &shared
        ));
    }

    #[test]
    fn una_entrada_sin_wterminal_dentro_sobra() {
        let own = r"C:\Program Files\WTerminal";
        let vacia = |_: &str| false;
        let con_app = |_: &str| true;
        assert!(stale_registration(
            Some(r"C:\Users\Ana\Desktop"),
            own,
            &vacia
        ));
        assert!(!stale_registration(
            Some(r"C:\Users\Ana\Desktop"),
            own,
            &con_app
        ));
        // La propia nunca, aunque no se encuentre el ejecutable.
        assert!(!stale_registration(
            Some(r"c:\program files\wterminal\"),
            own,
            &vacia
        ));
        assert!(!stale_registration(None, own, &vacia));
    }

    fn pair(name: &str, value: &str) -> (String, String) {
        (name.to_string(), value.to_string())
    }

    #[test]
    fn al_desinstalar_se_queda_lo_que_sigue_existiendo_y_no_se_borra() {
        // 29-11: el desinstalador quitaba CARGO_HOME, RUSTUP_HOME y la bin de
        // cargo aunque la carpeta propia (con las toolchains) se conservara.
        let existe = |_: &str| true;
        let cargo = r"D:\WTerminal\entornos\toolchains\cargo-home";
        // Carpeta propia conservada: todo lo que existe se queda.
        assert!(survives_uninstall(cargo, &[], &existe));
        // «Borrar la carpeta propia» con toolchains conservadas: se queda.
        let cache = std::path::PathBuf::from(r"D:\WTerminal\entornos\cache");
        assert!(survives_uninstall(
            cargo,
            std::slice::from_ref(&cache),
            &existe
        ));
        // Lo que cae dentro de lo que se borra, no (sin mayúsculas ni barras).
        let toolchains = std::path::PathBuf::from(r"d:/wterminal/ENTORNOS/toolchains/");
        assert!(!survives_uninstall(
            cargo,
            std::slice::from_ref(&toolchains),
            &existe
        ));
        assert!(!survives_uninstall(
            &format!(r"{cargo}\bin"),
            &[toolchains],
            &existe
        ));
        // Un prefijo que no es carpeta padre no cuenta.
        assert!(survives_uninstall(
            r"D:\WTerminal\entornos\cache-extra\bin",
            &[cache],
            &existe
        ));
        // Lo que ya no existe se quita.
        assert!(!survives_uninstall(cargo, &[], &|_| false));
    }

    #[test]
    fn conservar_unas_bin_quita_las_demas_y_las_sigue_apuntando_como_propias() {
        let path = r"C:\Windows;D:\s\toolchains\cargo-home\bin;D:\s\cache\go\bin";
        let previous = vec![
            r"D:\s\toolchains\cargo-home\bin".to_string(),
            r"D:\s\cache\go\bin".to_string(),
        ];
        let kept = vec![r"D:\s\toolchains\cargo-home\bin".to_string()];
        let (next, added) = path_with_tool_bins(path, &previous, &kept);
        assert_eq!(next, r"C:\Windows;D:\s\toolchains\cargo-home\bin");
        assert_eq!(added, kept);
    }

    /// 25-12: WinGet dejó un `;` al final del PATH y desinstalar lo quitaba.
    #[test]
    fn poner_y_quitar_lo_propio_deja_el_path_identico() {
        let own = r"C:\Program Files\WTerminal";
        let bins = vec![r"D:\s\npm".to_string(), r"D:\s\go\bin".to_string()];
        for path in [
            r"C:\a;D:\b\;",
            r"C:\a;D:\b",
            r"C:\a;;%USERPROFILE%\b;",
            r"C:\a",
            "",
        ] {
            // Sin nada propio, ni se toca.
            assert_eq!(path_without(path, own), path);
            assert_eq!(path_with_tool_bins(path, &[], &[]).0, path);
            assert_eq!(path_without(&path_with_first(path, own), own), path);
            let (with_bins, added) = path_with_tool_bins(path, &[], &bins);
            assert_eq!(added, bins);
            assert!(!with_bins.starts_with(';'), "{with_bins}");
            assert_eq!(path_with_tool_bins(&with_bins, &added, &bins).0, with_bins);
            assert_eq!(path_with_tool_bins(&with_bins, &added, &[]).0, path);
        }
        // Repetida o con otra grafía, queda una sola vez y la primera.
        assert_eq!(
            path_with_first(r"C:\a;c:/program files/wterminal/;C:\b", own),
            r"C:\Program Files\WTerminal;C:\a;C:\b"
        );
    }

    #[test]
    fn publica_la_variable_que_necesita_su_bin_y_la_apunta_como_propia() {
        let desired = [pair(
            "PYTHONUSERBASE",
            r"E:\WTerminal\entornos\herramientas\python",
        )];
        let (changes, owned) = tool_variable_changes(&[], &desired, &|_| None);
        assert_eq!(
            changes,
            vec![VariableChange::Set(
                "PYTHONUSERBASE".into(),
                r"E:\WTerminal\entornos\herramientas\python".into()
            )]
        );
        assert_eq!(owned, desired.to_vec());
        // Ya escrita: idempotente (sin cambios, sigue siendo propia).
        let (changes, again) = tool_variable_changes(&owned, &desired, &|_| {
            Some(r"e:\wterminal\entornos\herramientas\python\".into())
        });
        assert!(changes.is_empty());
        assert_eq!(again, owned);
    }

    #[test]
    fn nunca_pisa_ni_borra_la_variable_del_usuario() {
        let desired = [pair(
            "PYTHONUSERBASE",
            r"E:\WTerminal\entornos\herramientas\python",
        )];
        let user = |_: &str| Some(r"D:\mi-python".to_string());
        let (changes, owned) = tool_variable_changes(&[], &desired, &user);
        assert!(changes.is_empty());
        assert!(owned.is_empty());
        // Igual valor pero puesto por el usuario: no se apunta como propio,
        // así que apagar la integración no se lo quita.
        let same = |_: &str| Some(r"E:\WTerminal\entornos\herramientas\python".to_string());
        let (_, owned) = tool_variable_changes(&[], &desired, &same);
        assert!(owned.is_empty());
        // Era nuestra, pero el usuario la cambió a mano: no se toca al quitarla.
        let previous = [pair(
            "PYTHONUSERBASE",
            r"E:\WTerminal\entornos\herramientas\python",
        )];
        let (changes, owned) = tool_variable_changes(&previous, &[], &user);
        assert!(changes.is_empty());
        assert!(owned.is_empty());
    }

    #[test]
    fn retira_la_propia_al_apagar_y_la_actualiza_si_cambia_la_raiz() {
        let old = r"E:\WTerminal\entornos\herramientas\python";
        let previous = [pair("PYTHONUSERBASE", old)];
        let current = |_: &str| Some(old.to_string());
        let (changes, owned) = tool_variable_changes(&previous, &[], &current);
        assert_eq!(
            changes,
            vec![VariableChange::Remove("PYTHONUSERBASE".into())]
        );
        assert!(owned.is_empty());

        let moved = [pair("PYTHONUSERBASE", r"F:\entornos\herramientas\python")];
        let (changes, owned) = tool_variable_changes(&previous, &moved, &current);
        assert_eq!(
            changes,
            vec![VariableChange::Set(
                "PYTHONUSERBASE".into(),
                r"F:\entornos\herramientas\python".into()
            )]
        );
        assert_eq!(owned, moved.to_vec());
    }

    #[test]
    fn habilita_automaticamente_salvo_que_el_usuario_lo_haya_deshabilitado() {
        assert!(super::should_auto_enable(None, false));
        assert!(super::should_auto_enable(Some(true), false));
        assert!(!super::should_auto_enable(Some(false), false));
        assert!(!super::should_auto_enable(None, true));
    }

    #[test]
    fn al_desinstalar_no_se_toca_lo_registrado_por_otra_copia() {
        let own = r"C:\Program Files\WTerminal";
        let portable = r"D:\Portable";
        let exists = |_: &str| true;
        let gone = |_: &str| false;
        assert!(super::owned_by_other_copy(Some(portable), own, &exists));
        // Es la propia, con otra grafía: se limpia.
        assert!(!super::owned_by_other_copy(
            Some(r"c:/program files/wterminal/"),
            own,
            &exists
        ));
        // Nada registrado, o la otra copia ya no existe: se limpia.
        assert!(!super::owned_by_other_copy(None, own, &exists));
        assert!(!super::owned_by_other_copy(Some(portable), own, &gone));
    }

    #[test]
    fn las_carpetas_de_herramientas_entran_al_final_y_solo_salen_las_propias() {
        let npm = r"C:\e\herramientas\npm".to_string();
        let cargo = r"C:\e\herramientas\cargo\bin".to_string();
        // Primera vez: van al final, detrás de lo que ya había.
        let (path, added) = super::path_with_tool_bins(
            r"C:\WTerminal;C:\Windows",
            &[],
            &[npm.clone(), cargo.clone()],
        );
        assert_eq!(path, format!(r"C:\WTerminal;C:\Windows;{npm};{cargo}"));
        assert_eq!(added, vec![npm.clone(), cargo.clone()]);
        // Otra vez igual: no se duplican y siguen siendo suyas.
        let (again, still) =
            super::path_with_tool_bins(&path, &added, &[npm.clone(), cargo.clone()]);
        assert_eq!(again, path);
        assert_eq!(still, added);
        // Al apagar la categoría o la integración, salen solo las suyas.
        let (cleared, none) = super::path_with_tool_bins(&path, &added, &[]);
        assert_eq!(cleared, r"C:\WTerminal;C:\Windows");
        assert!(none.is_empty());
        // Una que el usuario ya tenía (otra grafía) no se apunta ni se quita.
        let user = r"c:/E/Herramientas/npm/";
        let (with_user, ours) = super::path_with_tool_bins(
            &format!(r"C:\Windows;{user}"),
            &[],
            std::slice::from_ref(&npm),
        );
        assert_eq!(with_user, format!(r"C:\Windows;{user}"));
        assert!(ours.is_empty());
        let (kept, _) = super::path_with_tool_bins(&with_user, &ours, &[]);
        assert_eq!(kept, with_user);
        // Las entradas vacías del PATH tampoco son suyas: se quedan.
        let (same, _) = super::path_with_tool_bins(r"C:\Windows;;", &[], &[]);
        assert_eq!(same, r"C:\Windows;;");
    }

    #[cfg(windows)]
    #[test]
    fn compara_rutas_de_windows_sin_caso_ni_separadores_finales() {
        assert!(super::host::same_path(
            r"C:/Apps/WTerminal/",
            r"c:\apps\wterminal"
        ));
        assert!(!super::host::same_path(
            r"C:\Apps\WTerminal",
            r"C:\Apps\Other"
        ));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn modifica_solo_el_bloque_propio_y_es_idempotente() {
        let original = "export EDITOR=nano\n";
        let added = super::host::update_block_for_test(original, false, true).unwrap();
        assert!(added.contains("export EDITOR=nano"));
        assert_eq!(
            super::host::update_block_for_test(&added, false, true).unwrap(),
            added
        );
        assert_eq!(
            super::host::update_block_for_test(&added, false, false).unwrap(),
            original
        );
        let no_final_newline = "export EDITOR=vim";
        let added = super::host::update_block_for_test(no_final_newline, false, true).unwrap();
        assert_eq!(
            super::host::update_block_for_test(&added, false, false).unwrap(),
            no_final_newline
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn usa_la_sintaxis_de_fish_y_rechaza_bloques_incompletos() {
        let fish = super::host::update_block_for_test("set -gx EDITOR nano\n", true, true).unwrap();
        assert!(fish.contains("fish_add_path -- \"$HOME/.local/bin\""));
        assert!(super::host::update_block_for_test(
            "# >>> WTerminal managed PATH >>>\n",
            false,
            false
        )
        .is_err());
    }
}
