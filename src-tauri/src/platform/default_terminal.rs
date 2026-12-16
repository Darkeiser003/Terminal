//! WTerminal como terminal predeterminada de Windows (traspaso de consolas,
//! 15-12).
//!
//! Lo que se pone (y se quita, con lo de antes guardado):
//!
//! - **Usuario (HKCU), sin administrador:** el servidor de traspaso
//!   (`wterminal.exe handoff-server`, `platform/windows/handoff_server.rs`), su
//!   proxy COM (`WTerminalHandoffProxy.dll`, junto al ejecutable), el
//!   OpenConsole que lleva WTerminal (si nadie tiene ya ese CLSID en HKCU) y
//!   `HKCU\Console\%%Startup` (`DelegationConsole` = OpenConsole,
//!   `DelegationTerminal` = el servidor). Los valores que había se guardan en
//!   `HKCU\Software\WTerminal\Handoff` y vuelven al quitar.
//! - **Administrador (HKLM), opcional:** lo mismo en `HKLM\SOFTWARE\Classes`
//!   (los procesos elevados no miran HKCU): así las consolas de administrador
//!   van a una WTerminal de administrador. Pide UAC.
//!
//! Con Windows Terminal instalado funciona igual, pero Windows usa su
//! OpenConsole (su paquete gana con el mismo CLSID) y elegir otra terminal en
//! el ajuste de Windows lo desactiva: el estado lo dice (`windows_terminal`).
//!
//! Necesita Windows 11 22H2 (build 22621) o posterior.

use serde::Serialize;

/// El servidor de traspaso (`DelegationTerminal`).
pub const SERVER_CLSID: &str = "{FB6CF8B7-76B0-4848-84AC-E1F9FA8EF834}";
/// El proxy COM de las interfaces del traspaso.
pub const PROXY_CLSID: &str = "{A0492297-23F5-48F3-B042-6575BECF34E2}";
/// El OpenConsole de Microsoft (el de Windows Terminal release y el del
/// paquete ConPTY que lleva WTerminal): el `DelegationConsole`.
pub const OPENCONSOLE_CLSID: &str = "{2EACA947-7F5F-4CFA-BA87-8F7FBEEFBE69}";
pub const PROXY_DLL: &str = "WTerminalHandoffProxy.dll";
pub const OPENCONSOLE_EXE: &str = "OpenConsole.exe";
/// La orden con la que COM arranca el servidor (y añade `-Embedding`).
pub const SERVER_ARG: &str = "handoff-server";
/// Primera build de Windows con delegación de consola (Windows 11 22H2).
pub const MIN_BUILD: u32 = 22621;
/// Las interfaces que lleva el proxy: todas las versiones, como Windows
/// Terminal, porque una sola DLL atiende a todas.
pub const PROXY_INTERFACES: [(&str, &str); 5] = [
    ("{59D55CCE-FC8A-48B4-ACE8-0A9286C6557F}", "ITerminalHandoff"),
    (
        "{AA6B364F-4A50-4176-9002-0AE755E7B5EF}",
        "ITerminalHandoff2",
    ),
    (
        "{6F23DA90-15C5-4203-9DB0-64E73F1B1B00}",
        "ITerminalHandoff3",
    ),
    ("{E686C757-9A35-4A1C-B3CE-0BCC8B5C69F4}", "IConsoleHandoff"),
    (
        "{746E6BC0-AB05-4E38-AB14-71E86763141F}",
        "IDefaultTerminalMarker",
    ),
];
/// Lo que se guarda de antes (en `windows_shell_extras::HANDOFF_KEY`).
const PREVIOUS_CONSOLE: &str = "PreviousDelegationConsole";
const PREVIOUS_TERMINAL: &str = "PreviousDelegationTerminal";
/// Lo que aparta el instalador mientras copia (`hooks.nsh`, PREINSTALL) y
/// devuelve al terminar; si no terminó, lo repone WTerminal al arrancar.
#[cfg_attr(not(windows), allow(dead_code))]
const INSTALL_SUSPENDED_TERMINAL: &str = "InstallSuspendedTerminal";
#[cfg_attr(not(windows), allow(dead_code))]
const INSTALL_SUSPENDED_CONSOLE: &str = "InstallSuspendedConsole";
/// Marca de «no había valor».
const NONE: &str = "-";

/// La orden de `LocalServer32` del servidor.
pub fn server_command(exe: &str) -> String {
    format!("\"{exe}\" {SERVER_ARG}")
}

/// Lo que hay que escribir para registrar el servidor y el proxy, como
/// (clave relativa a `Classes`, valor, dato). Puro, para probarlo.
pub fn class_entries(exe: &str, proxy: &str) -> Vec<(String, &'static str, String)> {
    let mut entries = vec![
        (
            format!(r"CLSID\{SERVER_CLSID}"),
            "",
            "WTerminal: traspaso de consolas".to_string(),
        ),
        (
            format!(r"CLSID\{SERVER_CLSID}\LocalServer32"),
            "",
            server_command(exe),
        ),
        (
            format!(r"CLSID\{PROXY_CLSID}"),
            "",
            "WTerminal: proxy del traspaso de consolas".to_string(),
        ),
        (
            format!(r"CLSID\{PROXY_CLSID}\InprocServer32"),
            "",
            proxy.to_string(),
        ),
        (
            format!(r"CLSID\{PROXY_CLSID}\InprocServer32"),
            "ThreadingModel",
            "Both".to_string(),
        ),
    ];
    for (iid, name) in PROXY_INTERFACES {
        entries.push((format!(r"Interface\{iid}"), "", name.to_string()));
        entries.push((
            format!(r"Interface\{iid}\ProxyStubClsid32"),
            "",
            PROXY_CLSID.to_string(),
        ));
    }
    entries
}

/// El valor que se guarda de antes (`-` si no había).
pub fn previous_marker(value: Option<&str>) -> String {
    value
        .filter(|value| !value.trim().is_empty())
        .map_or_else(|| NONE.to_string(), str::to_string)
}

/// Lo guardado como valor a devolver (`None` = borrar).
pub fn previous_value(marker: &str) -> Option<String> {
    (marker != NONE && !marker.trim().is_empty()).then(|| marker.to_string())
}

/// El estado, para Ajustes y `:default-terminal`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DefaultTerminalHandoff {
    /// Windows 11 22H2 o posterior.
    pub supported: bool,
    /// Están el proxy y OpenConsole junto a WTerminal (o en su caché).
    pub available: bool,
    /// Lo que falta, si no está disponible.
    pub missing: Vec<String>,
    /// Las consolas nuevas del usuario se abren en WTerminal.
    pub enabled: bool,
    /// También las de administrador (registro en HKLM).
    pub admin: bool,
    /// Esta WTerminal está elevada (puede cambiar lo de administrador sin UAC).
    pub elevated: bool,
    /// Windows Terminal (o su Preview) está instalado.
    pub windows_terminal: bool,
    /// El servidor registrado es de otra copia de WTerminal que sigue existiendo.
    pub other_copy: Option<String>,
    /// Banner de WTerminal en las consolas traspasadas: shells con su paso.
    pub banner_shells: Vec<String>,
}

#[cfg(windows)]
pub use system::*;

#[cfg(windows)]
mod system {
    use super::*;
    use std::path::{Path, PathBuf};
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
    use winreg::RegKey;

    use crate::platform::traits::ProcessPlatform;
    use crate::platform::windows_shell_extras::{
        command_points_to, HANDOFF_CLSID_VALUE, HANDOFF_KEY,
    };

    const STARTUP_KEY: &str = r"Console\%%Startup";

    #[derive(Clone, Copy)]
    pub enum Scope {
        User,
        Machine,
    }

    fn classes(scope: Scope) -> Result<RegKey, String> {
        let (root, path) = match scope {
            Scope::User => (RegKey::predef(HKEY_CURRENT_USER), r"Software\Classes"),
            Scope::Machine => (RegKey::predef(HKEY_LOCAL_MACHINE), r"SOFTWARE\Classes"),
        };
        root.create_subkey(path)
            .map(|(key, _)| key)
            .map_err(|error| error.to_string())
    }

    fn read(scope: Scope, path: &str, name: &str) -> Option<String> {
        let (root, base) = match scope {
            Scope::User => (RegKey::predef(HKEY_CURRENT_USER), r"Software\Classes"),
            Scope::Machine => (RegKey::predef(HKEY_LOCAL_MACHINE), r"SOFTWARE\Classes"),
        };
        root.open_subkey_with_flags(format!(r"{base}\{path}"), KEY_READ)
            .and_then(|key| key.get_value::<String, _>(name))
            .ok()
    }

    fn hkcu_value(path: &str, name: &str) -> Option<String> {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(path)
            .and_then(|key| key.get_value::<String, _>(name))
            .ok()
    }

    fn set_hkcu_value(path: &str, name: &str, value: Option<&str>) -> Result<(), String> {
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(path)
            .map_err(|error| error.to_string())?;
        match value {
            Some(value) => key
                .set_value(name, &value)
                .map_err(|error| error.to_string()),
            None => match key.delete_value(name) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    Err(error.to_string())
                }
                _ => Ok(()),
            },
        }
    }

    /// Windows 11 22H2 o posterior.
    pub fn supported() -> bool {
        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
            .and_then(|key| key.get_value::<String, _>("CurrentBuildNumber"))
            .ok()
            .and_then(|build| build.trim().parse::<u32>().ok())
            .is_some_and(|build| build >= MIN_BUILD)
    }

    /// Windows Terminal (o su Preview) instalado para este usuario.
    pub fn windows_terminal_installed() -> bool {
        let packages = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(packages)
            .map(|key| {
                key.enum_keys().flatten().any(|name| {
                    name.starts_with("Microsoft.WindowsTerminal_")
                        || name.starts_with("Microsoft.WindowsTerminalPreview_")
                })
            })
            .unwrap_or(false)
    }

    /// Los archivos: este ejecutable, el proxy y OpenConsole (junto al
    /// ejecutable o, en el portable de un solo archivo, en su caché).
    pub fn files() -> Result<(PathBuf, PathBuf, PathBuf), Vec<String>> {
        let exe = std::env::current_exe().map_err(|error| vec![error.to_string()])?;
        let folder = exe.parent().map(Path::to_path_buf).unwrap_or_default();
        let mut proxy = folder.join(PROXY_DLL);
        let mut console = folder.join(OPENCONSOLE_EXE);
        if !proxy.is_file() {
            if let Some(cached) = crate::single_file::current().and_then(|payload| {
                payload
                    .materialize(
                        &crate::single_file::HANDOFF_FILES,
                        &crate::single_file::runtime_cache_root(),
                    )
                    .ok()
            }) {
                proxy = cached.join(PROXY_DLL);
            }
        }
        if !console.is_file() {
            if let Some(dll) = crate::platform::host().sideloaded_conpty() {
                if let Some(parent) = dll.parent() {
                    console = parent.join(OPENCONSOLE_EXE);
                }
            }
        }
        let missing: Vec<String> = [&proxy, &console]
            .iter()
            .filter(|path| !path.is_file())
            .map(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default()
            })
            .collect();
        if missing.is_empty() {
            Ok((exe, proxy, console))
        } else {
            Err(missing)
        }
    }

    fn server_registered(scope: Scope) -> Option<String> {
        read(scope, &format!(r"CLSID\{SERVER_CLSID}\LocalServer32"), "")
    }

    fn ours(scope: Scope, exe: &str) -> bool {
        server_registered(scope).is_some_and(|command| command_points_to(&command, exe))
    }

    /// El ejecutable del servidor registrado (para ver si es de otra copia).
    fn registered_exe(scope: Scope) -> Option<String> {
        let command = server_registered(scope)?;
        let command = command.trim();
        let exe = match command.strip_prefix('"') {
            Some(rest) => rest.split('"').next()?.to_string(),
            None => command.split_whitespace().next()?.to_string(),
        };
        Some(exe)
    }

    fn delegation_active() -> bool {
        hkcu_value(STARTUP_KEY, "DelegationTerminal")
            .is_some_and(|value| value.eq_ignore_ascii_case(SERVER_CLSID))
    }

    pub fn status() -> DefaultTerminalHandoff {
        let exe = std::env::current_exe()
            .map(|exe| exe.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (available, missing) = match files() {
            Ok(_) => (true, Vec::new()),
            Err(missing) => (false, missing),
        };
        let other_copy = registered_exe(Scope::User)
            .filter(|registered| !command_points_to(registered, &exe))
            .filter(|registered| Path::new(registered).is_file());
        DefaultTerminalHandoff {
            supported: supported(),
            available,
            missing,
            enabled: delegation_active() && server_registered(Scope::User).is_some(),
            admin: server_registered(Scope::Machine).is_some(),
            elevated: crate::platform::is_process_elevated(),
            windows_terminal: windows_terminal_installed(),
            other_copy,
            banner_shells: crate::platform::handoff_banner::installed_shells(),
        }
    }

    /// Registra el servidor, el proxy y (si nadie lo tiene en ese ámbito) el
    /// OpenConsole de WTerminal. Lo de otro proxy en esas interfaces se pisa,
    /// pero se guarda para devolverlo.
    fn register_classes(
        scope: Scope,
        exe: &Path,
        proxy: &Path,
        console: &Path,
    ) -> Result<(), String> {
        let root = classes(scope)?;
        for (iid, _) in PROXY_INTERFACES {
            let path = format!(r"Interface\{iid}\ProxyStubClsid32");
            if let Some(previous) = read(scope, &path, "") {
                if !previous.eq_ignore_ascii_case(PROXY_CLSID) {
                    let state = match scope {
                        Scope::User => format!(r"{HANDOFF_KEY}\PreviousProxy"),
                        Scope::Machine => format!(r"{HANDOFF_KEY}\PreviousProxyMachine"),
                    };
                    set_hkcu_value(&state, iid, Some(&previous))?;
                }
            }
        }
        for (path, name, value) in class_entries(&exe.to_string_lossy(), &proxy.to_string_lossy()) {
            let (key, _) = root
                .create_subkey(&path)
                .map_err(|error| format!("{path}: {error}"))?;
            key.set_value(name, &value)
                .map_err(|error| format!("{path}: {error}"))?;
        }
        let console_key = format!(r"CLSID\{OPENCONSOLE_CLSID}\LocalServer32");
        if read(scope, &console_key, "").is_none() {
            let (key, _) = root
                .create_subkey(&console_key)
                .map_err(|error| error.to_string())?;
            key.set_value("", &format!("\"{}\"", console.display()))
                .map_err(|error| error.to_string())?;
            let (parent, _) = root
                .create_subkey(format!(r"CLSID\{OPENCONSOLE_CLSID}"))
                .map_err(|error| error.to_string())?;
            let _ = parent.set_value("", &"OpenConsole (WTerminal)");
        }
        Ok(())
    }

    /// Quita lo registrado por esta copia (o por una que ya no existe) y
    /// devuelve los proxies de antes.
    fn unregister_classes(scope: Scope, exe: &str) -> Result<(), String> {
        let root = classes(scope)?;
        let registered = registered_exe(scope);
        let gone = registered
            .as_deref()
            .is_some_and(|path| !Path::new(path).is_file());
        if registered.is_some() && !ours(scope, exe) && !gone {
            // De otra copia que sigue existiendo: se queda.
            return Ok(());
        }
        let console_key = format!(r"CLSID\{OPENCONSOLE_CLSID}\LocalServer32");
        let console_ours = read(scope, &console_key, "").is_some_and(|command| {
            let command = command.trim().trim_matches('"').to_string();
            Path::new(&command)
                .parent()
                .zip(Path::new(exe).parent())
                .is_some_and(|(a, b)| a.eq(b))
                || !Path::new(&command).is_file()
        });
        if console_ours {
            let _ = root.delete_subkey_all(format!(r"CLSID\{OPENCONSOLE_CLSID}"));
        }
        let _ = root.delete_subkey_all(format!(r"CLSID\{SERVER_CLSID}"));
        let _ = root.delete_subkey_all(format!(r"CLSID\{PROXY_CLSID}"));
        let state = match scope {
            Scope::User => format!(r"{HANDOFF_KEY}\PreviousProxy"),
            Scope::Machine => format!(r"{HANDOFF_KEY}\PreviousProxyMachine"),
        };
        for (iid, _) in PROXY_INTERFACES {
            let path = format!(r"Interface\{iid}");
            let ours_now = read(scope, &format!(r"{path}\ProxyStubClsid32"), "")
                .is_some_and(|value| value.eq_ignore_ascii_case(PROXY_CLSID));
            if !ours_now {
                continue;
            }
            match hkcu_value(&state, iid) {
                Some(previous) => {
                    let (key, _) = root
                        .create_subkey(format!(r"{path}\ProxyStubClsid32"))
                        .map_err(|error| error.to_string())?;
                    key.set_value("", &previous)
                        .map_err(|error| error.to_string())?;
                }
                None => {
                    let _ = root.delete_subkey_all(&path);
                }
            }
        }
        let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&state);
        Ok(())
    }

    /// Enciende o apaga el traspaso para este usuario.
    pub fn set_enabled(enabled: bool) -> Result<DefaultTerminalHandoff, String> {
        if enabled {
            if !supported() {
                return Err("Necesita Windows 11 22H2 o posterior.".into());
            }
            let (exe, proxy, console) = files().map_err(|missing| {
                format!("Faltan archivos de WTerminal: {}.", missing.join(", "))
            })?;
            register_classes(Scope::User, &exe, &proxy, &console)?;
            // Lo de antes, una sola vez (si ya estaba encendido, no se pisa).
            if !delegation_active() {
                set_hkcu_value(
                    HANDOFF_KEY,
                    PREVIOUS_CONSOLE,
                    Some(&previous_marker(
                        hkcu_value(STARTUP_KEY, "DelegationConsole").as_deref(),
                    )),
                )?;
                set_hkcu_value(
                    HANDOFF_KEY,
                    PREVIOUS_TERMINAL,
                    Some(&previous_marker(
                        hkcu_value(STARTUP_KEY, "DelegationTerminal").as_deref(),
                    )),
                )?;
            }
            set_hkcu_value(STARTUP_KEY, "DelegationConsole", Some(OPENCONSOLE_CLSID))?;
            set_hkcu_value(STARTUP_KEY, "DelegationTerminal", Some(SERVER_CLSID))?;
            set_hkcu_value(HANDOFF_KEY, HANDOFF_CLSID_VALUE, Some(SERVER_CLSID))?;
            if crate::preferences::current().handoff_banner {
                let _ = crate::platform::handoff_banner::set_installed(true);
            }
            log_info!(
                "Terminal predeterminada de Windows: WTerminal",
                serde_json::json!({})
            );
        } else {
            let exe = std::env::current_exe()
                .map(|exe| exe.to_string_lossy().into_owned())
                .unwrap_or_default();
            disable_user(&exe)?;
            log_info!(
                "Terminal predeterminada de Windows: la de antes",
                serde_json::json!({})
            );
        }
        Ok(status())
    }

    fn disable_user(exe: &str) -> Result<(), String> {
        if delegation_active() {
            let console = hkcu_value(HANDOFF_KEY, PREVIOUS_CONSOLE);
            let terminal = hkcu_value(HANDOFF_KEY, PREVIOUS_TERMINAL);
            set_hkcu_value(
                STARTUP_KEY,
                "DelegationConsole",
                console.as_deref().and_then(previous_value).as_deref(),
            )?;
            set_hkcu_value(
                STARTUP_KEY,
                "DelegationTerminal",
                terminal.as_deref().and_then(previous_value).as_deref(),
            )?;
        }
        set_hkcu_value(HANDOFF_KEY, PREVIOUS_CONSOLE, None)?;
        set_hkcu_value(HANDOFF_KEY, PREVIOUS_TERMINAL, None)?;
        if hkcu_value(HANDOFF_KEY, HANDOFF_CLSID_VALUE)
            .is_some_and(|value| value.eq_ignore_ascii_case(SERVER_CLSID))
        {
            set_hkcu_value(HANDOFF_KEY, HANDOFF_CLSID_VALUE, None)?;
        }
        let _ = crate::platform::handoff_banner::set_installed(false);
        unregister_classes(Scope::User, exe)
    }

    /// Las consolas de administrador (HKLM). Sin elevar, se pide UAC y se
    /// espera a la copia elevada (`integration set default-terminal-admin`).
    pub fn set_admin(enabled: bool) -> Result<DefaultTerminalHandoff, String> {
        if !crate::platform::is_process_elevated() {
            let exe = std::env::current_exe().map_err(|error| error.to_string())?;
            let code = crate::platform::run_elevated_wait(
                &exe,
                &[
                    "integration".to_string(),
                    "set".to_string(),
                    "default-terminal-admin".to_string(),
                    if enabled { "on" } else { "off" }.to_string(),
                ],
            )?;
            if code != 0 {
                return Err(format!(
                    "La copia de administrador terminó con el código {code}."
                ));
            }
            return Ok(status());
        }
        if enabled {
            let (exe, proxy, console) = files().map_err(|missing| {
                format!("Faltan archivos de WTerminal: {}.", missing.join(", "))
            })?;
            register_classes(Scope::Machine, &exe, &proxy, &console)?;
        } else {
            let exe = std::env::current_exe()
                .map(|exe| exe.to_string_lossy().into_owned())
                .unwrap_or_default();
            unregister_classes(Scope::Machine, &exe)?;
        }
        log_info!(
            "Terminal predeterminada: consolas de administrador",
            serde_json::json!({ "enabled": enabled })
        );
        Ok(status())
    }

    /// Al arrancar: si está encendido y lo registrado apunta a un WTerminal que
    /// ya no existe (el portable cambió de versión y de caché, o se movió la
    /// carpeta), se vuelve a registrar con esta copia. Lo de otra copia que
    /// existe no se toca. Y el paso del banner se repone si falta (Clink puede
    /// reescribir el AutoRun de cmd).
    pub fn repair_at_startup() {
        // Un instalador que apartó la terminal predeterminada para copiar sus
        // archivos y no llegó a devolverla (se canceló o falló): se repone.
        if let Some(terminal) = hkcu_value(HANDOFF_KEY, INSTALL_SUSPENDED_TERMINAL) {
            let console = hkcu_value(HANDOFF_KEY, INSTALL_SUSPENDED_CONSOLE);
            if !delegation_active() && terminal.eq_ignore_ascii_case(SERVER_CLSID) {
                let _ = set_hkcu_value(STARTUP_KEY, "DelegationTerminal", Some(&terminal));
                if let Some(console) = console.as_deref().filter(|value| !value.is_empty()) {
                    let _ = set_hkcu_value(STARTUP_KEY, "DelegationConsole", Some(console));
                }
                log_info!(
                    "Terminal predeterminada repuesta tras una instalación que no terminó",
                    serde_json::json!({})
                );
            }
            let _ = set_hkcu_value(HANDOFF_KEY, INSTALL_SUSPENDED_TERMINAL, None);
            let _ = set_hkcu_value(HANDOFF_KEY, INSTALL_SUSPENDED_CONSOLE, None);
        }
        if !delegation_active() {
            return;
        }
        let gone = registered_exe(Scope::User).is_some_and(|path| !Path::new(&path).is_file());
        if gone {
            if let Ok((exe, proxy, console)) = files() {
                // El OpenConsole viejo también apuntaba a lo que ya no está.
                let _ = classes(Scope::User)
                    .map(|root| root.delete_subkey_all(format!(r"CLSID\{OPENCONSOLE_CLSID}")));
                match register_classes(Scope::User, &exe, &proxy, &console) {
                    Ok(()) => log_info!(
                        "Terminal predeterminada: registro reparado con esta copia",
                        serde_json::json!({ "exe": exe.to_string_lossy() })
                    ),
                    Err(error) => log_warn!(
                        "Terminal predeterminada: no se pudo reparar el registro",
                        serde_json::json!({ "error": error })
                    ),
                }
            }
        }
        let exe = std::env::current_exe()
            .map(|exe| exe.to_string_lossy().into_owned())
            .unwrap_or_default();
        if ours(Scope::User, &exe) && crate::preferences::current().handoff_banner {
            let _ = crate::platform::handoff_banner::set_installed(true);
        }
    }

    /// Desinstalación: lo de esta copia, de los dos ámbitos (HKLM solo si el
    /// desinstalador está elevado). Lo de otra copia que existe se queda.
    pub fn uninstall_cleanup() -> Result<(), String> {
        let exe = std::env::current_exe()
            .map(|exe| exe.to_string_lossy().into_owned())
            .unwrap_or_default();
        let registered = registered_exe(Scope::User);
        let other = registered
            .as_deref()
            .is_some_and(|path| !command_points_to(path, &exe) && Path::new(path).is_file());
        if !other {
            disable_user(&exe)?;
        }
        if crate::platform::is_process_elevated() {
            unregister_classes(Scope::Machine, &exe)?;
        }
        Ok(())
    }
}

#[cfg(not(windows))]
pub fn status() -> DefaultTerminalHandoff {
    DefaultTerminalHandoff::default()
}

#[cfg(not(windows))]
pub fn set_enabled(_enabled: bool) -> Result<DefaultTerminalHandoff, String> {
    Err("La terminal predeterminada de Windows solo existe en Windows.".into())
}

#[cfg(not(windows))]
pub fn set_admin(_enabled: bool) -> Result<DefaultTerminalHandoff, String> {
    Err("La terminal predeterminada de Windows solo existe en Windows.".into())
}

#[tauri::command]
pub fn windows_default_terminal_status() -> DefaultTerminalHandoff {
    status()
}

#[tauri::command(async)]
pub fn windows_default_terminal_set(enabled: bool) -> Result<DefaultTerminalHandoff, String> {
    set_enabled(enabled)
}

#[tauri::command(async)]
pub fn windows_default_terminal_set_admin(enabled: bool) -> Result<DefaultTerminalHandoff, String> {
    set_admin(enabled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_registro_lleva_servidor_proxy_y_las_cinco_interfaces() {
        let exe = r"C:\Program Files\WTerminal\wterminal.exe";
        let proxy = r"C:\Program Files\WTerminal\WTerminalHandoffProxy.dll";
        let entries = class_entries(exe, proxy);
        let find = |path: &str, name: &str| {
            entries
                .iter()
                .find(|(p, n, _)| p == path && *n == name)
                .map(|(_, _, v)| v.clone())
        };
        assert_eq!(
            find(&format!(r"CLSID\{SERVER_CLSID}\LocalServer32"), ""),
            Some(format!("\"{exe}\" handoff-server"))
        );
        assert_eq!(
            find(&format!(r"CLSID\{PROXY_CLSID}\InprocServer32"), ""),
            Some(proxy.to_string())
        );
        assert_eq!(
            find(
                &format!(r"CLSID\{PROXY_CLSID}\InprocServer32"),
                "ThreadingModel"
            ),
            Some("Both".to_string())
        );
        for (iid, _) in PROXY_INTERFACES {
            assert_eq!(
                find(&format!(r"Interface\{iid}\ProxyStubClsid32"), ""),
                Some(PROXY_CLSID.to_string())
            );
        }
        // La orden del servidor la reconoce la desinstalación como suya.
        assert!(crate::platform::windows_shell_extras::command_points_to(
            &server_command(exe),
            exe
        ));
    }

    #[test]
    fn lo_de_antes_se_guarda_y_vuelve_igual() {
        assert_eq!(previous_marker(None), "-");
        assert_eq!(previous_marker(Some("  ")), "-");
        assert_eq!(previous_value(&previous_marker(None)), None);
        let wt = "{E12CFF52-A866-4C77-9A90-F570A7AA2C6B}";
        assert_eq!(
            previous_value(&previous_marker(Some(wt))).as_deref(),
            Some(wt)
        );
    }

    #[test]
    fn los_clsid_tienen_el_formato_del_registro() {
        for clsid in [SERVER_CLSID, PROXY_CLSID, OPENCONSOLE_CLSID] {
            assert!(
                crate::platform::windows_shell_extras::normalize_clsid(clsid).as_deref()
                    == Some(clsid),
                "{clsid}"
            );
        }
    }
}
