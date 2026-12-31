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
#[cfg_attr(not(windows), allow(dead_code))]
const PREVIOUS_CONSOLE: &str = "PreviousDelegationConsole";
#[cfg_attr(not(windows), allow(dead_code))]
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
}

impl DefaultTerminalHandoff {
    /// Si se puede cambiar en este Windows con esta copia.
    pub fn switchable(&self) -> bool {
        self.enabled || (self.supported && self.available)
    }
}

#[cfg(windows)]
pub use system::*;

#[cfg(windows)]
mod system {
    use super::*;
    use crate::platform::registry_hive::{command_exe, command_points_to, Hive, CLASSES};
    use crate::platform::traits::ProcessPlatform;
    use crate::platform::windows_shell_extras::{
        classify_delegation, HANDOFF_CLSID_VALUE, HANDOFF_KEY,
    };
    use std::path::{Path, PathBuf};
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    /// La terminal predeterminada que tiene elegida Windows.
    const STARTUP_KEY: &str = r"Console\%%Startup";
    const DELEGATION_CONSOLE: &str = "DelegationConsole";
    const DELEGATION_TERMINAL: &str = "DelegationTerminal";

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

    /// Lo que hace falta para recibir consolas.
    pub struct Files {
        pub exe: PathBuf,
        pub proxy: PathBuf,
        pub console: PathBuf,
    }

    impl Files {
        /// Este ejecutable, y el proxy y OpenConsole junto a él o, en el
        /// portable de un solo archivo, en su caché.
        pub fn of_this_copy() -> Files {
            let exe = std::env::current_exe().unwrap_or_default();
            let folder = exe.parent().map(Path::to_path_buf).unwrap_or_default();
            let mut proxy = folder.join(PROXY_DLL);
            let mut console = folder.join(OPENCONSOLE_EXE);
            if !proxy.is_file() {
                let cached = crate::single_file::current().and_then(|payload| {
                    payload
                        .materialize(
                            &crate::single_file::HANDOFF_FILES,
                            &crate::single_file::runtime_cache_root(),
                        )
                        .ok()
                });
                if let Some(cached) = cached {
                    proxy = cached.join(PROXY_DLL);
                }
            }
            if !console.is_file() {
                if let Some(cached) = crate::platform::host()
                    .sideloaded_conpty()
                    .and_then(|dll| dll.parent().map(Path::to_path_buf))
                {
                    console = cached.join(OPENCONSOLE_EXE);
                }
            }
            Files {
                exe,
                proxy,
                console,
            }
        }

        /// Los nombres de los que faltan.
        pub fn missing(&self) -> Vec<String> {
            [&self.exe, &self.proxy, &self.console]
                .iter()
                .filter(|path| !path.is_file())
                .filter_map(|path| path.file_name())
                .map(|name| name.to_string_lossy().into_owned())
                .collect()
        }
    }

    /// Para quién se registra el servidor de traspaso.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Scope {
        /// Las consolas del usuario.
        User,
        /// Las de administrador: los procesos elevados no miran HKCU.
        Machine,
    }

    /// La terminal predeterminada, desde una copia de WTerminal.
    pub struct Handoff<'a> {
        /// Lo que elige Windows, lo guardado de antes y lo de las consolas del
        /// usuario.
        pub user: &'a Hive,
        /// Lo de las consolas de administrador.
        pub machine: &'a Hive,
        pub files: Files,
    }

    fn server_key() -> String {
        format!(r"CLSID\{SERVER_CLSID}\LocalServer32")
    }

    fn proxy_key() -> String {
        format!(r"CLSID\{PROXY_CLSID}\InprocServer32")
    }

    fn console_key() -> String {
        format!(r"CLSID\{OPENCONSOLE_CLSID}\LocalServer32")
    }

    fn is_file(path: &str) -> bool {
        Path::new(path).is_file()
    }

    impl Handoff<'_> {
        fn exe(&self) -> String {
            self.files.exe.to_string_lossy().into_owned()
        }

        fn hive(&self, scope: Scope) -> &Hive {
            match scope {
                Scope::User => self.user,
                Scope::Machine => self.machine,
            }
        }

        /// Los proxies que había en las interfaces del traspaso.
        fn previous_proxies(scope: Scope) -> String {
            match scope {
                Scope::User => format!(r"{HANDOFF_KEY}\PreviousProxy"),
                Scope::Machine => format!(r"{HANDOFF_KEY}\PreviousProxyMachine"),
            }
        }

        fn class(&self, scope: Scope, path: &str, name: &str) -> Option<String> {
            self.hive(scope)
                .user_value(&format!(r"{CLASSES}\{path}"), name)
        }

        /// El ejecutable del servidor registrado.
        fn server(&self, scope: Scope) -> Option<String> {
            command_exe(&self.class(scope, &server_key(), "")?)
        }

        /// El servidor registrado, si es de otra copia que sigue existiendo.
        fn other_copy(&self, scope: Scope) -> Option<String> {
            let exe = self.exe();
            self.server(scope)
                .filter(|server| !command_points_to(server, &exe) && is_file(server))
        }

        /// Windows tiene elegida WTerminal.
        fn chosen(&self) -> bool {
            self.user
                .user_value(STARTUP_KEY, DELEGATION_TERMINAL)
                .is_some_and(|value| value.eq_ignore_ascii_case(SERVER_CLSID))
        }

        /// Las consolas nuevas del usuario se abren en WTerminal.
        pub fn enabled(&self) -> bool {
            self.chosen() && self.server(Scope::User).is_some()
        }

        /// Las consolas de administrador también.
        pub fn admin(&self) -> bool {
            self.server(Scope::Machine).is_some()
        }

        /// Si está registrado todo lo que necesita Windows y sus archivos
        /// existen. Un antivirus o un limpiador puede haber borrado una parte.
        fn healthy(&self, scope: Scope) -> bool {
            self.server(scope).is_some_and(|exe| is_file(&exe))
                && self
                    .class(scope, &proxy_key(), "")
                    .is_some_and(|dll| is_file(&dll))
                && self
                    .class(scope, &console_key(), "")
                    .and_then(|command| command_exe(&command))
                    .is_some_and(|exe| is_file(&exe))
                && PROXY_INTERFACES.iter().all(|(iid, _)| {
                    self.class(scope, &format!(r"Interface\{iid}\ProxyStubClsid32"), "")
                        .is_some_and(|proxy| proxy.eq_ignore_ascii_case(PROXY_CLSID))
                })
        }

        /// Registra el servidor, el proxy y, si no hay ninguno que funcione, el
        /// OpenConsole de WTerminal. Los proxies de otros se guardan para
        /// devolverlos.
        fn register(&self, scope: Scope) -> Result<(), String> {
            let missing = self.files.missing();
            if !missing.is_empty() {
                return Err(format!(
                    "Faltan archivos de WTerminal: {}.",
                    missing.join(", ")
                ));
            }
            for (iid, _) in PROXY_INTERFACES {
                let current = self.class(scope, &format!(r"Interface\{iid}\ProxyStubClsid32"), "");
                if let Some(previous) =
                    current.filter(|value| !value.eq_ignore_ascii_case(PROXY_CLSID))
                {
                    self.user
                        .put(&Self::previous_proxies(scope), iid, &previous)?;
                }
            }
            let hive = self.hive(scope);
            let entries = class_entries(&self.exe(), &self.files.proxy.to_string_lossy());
            for (path, name, value) in entries {
                hive.put(&format!(r"{CLASSES}\{path}"), name, &value)?;
            }
            let working = self
                .class(scope, &console_key(), "")
                .and_then(|command| command_exe(&command))
                .is_some_and(|exe| is_file(&exe));
            if !working {
                hive.put(
                    &format!(r"{CLASSES}\CLSID\{OPENCONSOLE_CLSID}"),
                    "",
                    "OpenConsole (WTerminal)",
                )?;
                hive.put(
                    &format!(r"{CLASSES}\{}", console_key()),
                    "",
                    &format!("\"{}\"", self.files.console.display()),
                )?;
            }
            Ok(())
        }

        /// Si el OpenConsole registrado es el de esta copia o ya no existe.
        fn console_removable(&self, scope: Scope) -> bool {
            let Some(registered) = self
                .class(scope, &console_key(), "")
                .and_then(|command| command_exe(&command))
            else {
                return false;
            };
            let same = |path: &Path| command_points_to(&registered, &path.to_string_lossy());
            let beside = self.files.exe.with_file_name(OPENCONSOLE_EXE);
            same(&self.files.console) || same(&beside) || !is_file(&registered)
        }

        /// Quita lo que registró esta copia o una que ya no existe y devuelve
        /// los proxies de antes. Lo de otra copia que existe se queda.
        fn unregister(&self, scope: Scope) -> Result<(), String> {
            if self.other_copy(scope).is_some() {
                return Ok(());
            }
            let hive = self.hive(scope);
            let console = self.console_removable(scope).then_some(OPENCONSOLE_CLSID);
            for clsid in [SERVER_CLSID, PROXY_CLSID].into_iter().chain(console) {
                hive.delete_tree(&format!(r"{CLASSES}\CLSID\{clsid}"));
            }
            let previous = Self::previous_proxies(scope);
            for (iid, _) in PROXY_INTERFACES {
                let stub = format!(r"Interface\{iid}\ProxyStubClsid32");
                let ours = self
                    .class(scope, &stub, "")
                    .is_some_and(|proxy| proxy.eq_ignore_ascii_case(PROXY_CLSID));
                if !ours {
                    continue;
                }
                match self.user.user_value(&previous, iid) {
                    Some(proxy) => {
                        hive.put(&format!(r"{CLASSES}\{stub}"), "", &proxy)?;
                    }
                    None => {
                        hive.delete_tree(&format!(r"{CLASSES}\Interface\{iid}"));
                    }
                }
            }
            self.user.delete_tree(&previous);
            Ok(())
        }

        /// Las consolas del usuario pasan a WTerminal; lo que había elegido se
        /// guarda para devolverlo.
        pub fn enable(&self) -> Result<(), String> {
            self.register(Scope::User)?;
            if !self.chosen() {
                for (name, saved) in [
                    (DELEGATION_CONSOLE, PREVIOUS_CONSOLE),
                    (DELEGATION_TERMINAL, PREVIOUS_TERMINAL),
                ] {
                    let current = self.user.user_value(STARTUP_KEY, name);
                    self.user
                        .put(HANDOFF_KEY, saved, &previous_marker(current.as_deref()))?;
                }
            }
            for (path, name, value) in [
                (STARTUP_KEY, DELEGATION_CONSOLE, OPENCONSOLE_CLSID),
                (STARTUP_KEY, DELEGATION_TERMINAL, SERVER_CLSID),
                (HANDOFF_KEY, HANDOFF_CLSID_VALUE, SERVER_CLSID),
            ] {
                self.user.put(path, name, value)?;
            }
            Ok(())
        }

        /// De fábrica, si Windows decide solo: la terminal que eligió el
        /// usuario se queda. Devuelve si se encendió.
        pub fn enable_by_default(&self) -> Result<bool, String> {
            let read = |name: &str| self.user.user_value(STARTUP_KEY, name).unwrap_or_default();
            let free = classify_delegation(&read(DELEGATION_CONSOLE), &read(DELEGATION_TERMINAL))
                == "windows"
                && self.other_copy(Scope::User).is_none()
                && self.files.missing().is_empty();
            if free {
                self.enable()?;
            }
            Ok(free)
        }

        /// Windows vuelve a lo que tenía elegido. Si después se eligió otra
        /// terminal, se queda esa.
        pub fn disable(&self) -> Result<(), String> {
            let chosen = self.chosen();
            for (name, saved) in [
                (DELEGATION_CONSOLE, PREVIOUS_CONSOLE),
                (DELEGATION_TERMINAL, PREVIOUS_TERMINAL),
            ] {
                let previous = self
                    .user
                    .user_value(HANDOFF_KEY, saved)
                    .and_then(|marker| previous_value(&marker));
                if chosen {
                    match previous {
                        Some(value) => {
                            self.user.put(STARTUP_KEY, name, &value)?;
                        }
                        None => {
                            self.user.delete_value(STARTUP_KEY, name);
                        }
                    }
                }
                self.user.delete_value(HANDOFF_KEY, saved);
            }
            self.unregister(Scope::User)?;
            if self.other_copy(Scope::User).is_none() {
                self.user.delete_value(HANDOFF_KEY, HANDOFF_CLSID_VALUE);
            }
            self.user.prune(r"Software\WTerminal", "Handoff");
            Ok(())
        }

        /// Las consolas de administrador, para todos los usuarios. Hay que ser
        /// administrador.
        pub fn set_machine(&self, enabled: bool) -> Result<(), String> {
            if enabled {
                self.register(Scope::Machine)
            } else {
                self.unregister(Scope::Machine)
            }
        }

        /// Un instalador que apartó la terminal predeterminada para copiar sus
        /// archivos y no llegó a devolverla (se canceló o falló): se repone.
        fn restore_suspended(&self) -> bool {
            let Some(terminal) = self
                .user
                .user_value(HANDOFF_KEY, INSTALL_SUSPENDED_TERMINAL)
            else {
                return false;
            };
            let restore = !self.chosen() && terminal.eq_ignore_ascii_case(SERVER_CLSID);
            if restore {
                let console = self
                    .user
                    .user_value(HANDOFF_KEY, INSTALL_SUSPENDED_CONSOLE)
                    .filter(|value| !value.trim().is_empty())
                    .unwrap_or_else(|| OPENCONSOLE_CLSID.to_string());
                let _ = self.user.put(STARTUP_KEY, DELEGATION_CONSOLE, &console);
                let _ = self.user.put(STARTUP_KEY, DELEGATION_TERMINAL, &terminal);
            }
            for name in [INSTALL_SUSPENDED_TERMINAL, INSTALL_SUSPENDED_CONSOLE] {
                self.user.delete_value(HANDOFF_KEY, name);
            }
            restore
        }

        /// Al arrancar: si Windows tiene elegida WTerminal y lo registrado no
        /// funciona (el portable cambió de versión, se movió la carpeta, un
        /// antivirus borró una parte), se registra con esta copia. Lo de otra
        /// que existe y funciona no se toca. Devuelve lo que arregló.
        pub fn repair(&self, elevated: bool) -> Result<Vec<Scope>, String> {
            self.restore_suspended();
            let mut repaired = Vec::new();
            if self.chosen() && !self.healthy(Scope::User) {
                self.enable()?;
                repaired.push(Scope::User);
            }
            if elevated && self.admin() && !self.healthy(Scope::Machine) {
                self.register(Scope::Machine)?;
                repaired.push(Scope::Machine);
            }
            Ok(repaired)
        }

        /// Desinstalación: lo de esta copia y lo de las que ya no existen; lo
        /// de administrador, solo si el desinstalador lo es.
        pub fn remove(&self, elevated: bool) -> Result<(), String> {
            if self.other_copy(Scope::User).is_none() {
                self.disable()?;
            }
            if elevated {
                self.unregister(Scope::Machine)?;
            }
            Ok(())
        }
    }

    /// Hace algo con la terminal predeterminada de este Windows desde esta copia.
    fn here<T>(action: impl FnOnce(&Handoff) -> T) -> T {
        let (user, machine) = (Hive::system(), Hive::machine());
        action(&Handoff {
            user: &user,
            machine: &machine,
            files: Files::of_this_copy(),
        })
    }

    pub fn status() -> DefaultTerminalHandoff {
        here(|handoff| {
            let missing = handoff.files.missing();
            DefaultTerminalHandoff {
                supported: supported(),
                available: missing.is_empty(),
                missing,
                enabled: handoff.enabled(),
                admin: handoff.admin(),
                elevated: crate::platform::is_process_elevated(),
                windows_terminal: windows_terminal_installed(),
                other_copy: handoff.other_copy(Scope::User),
            }
        })
    }

    /// Lo de fábrica (`Handoff::enable_by_default`), si este Windows lo admite.
    pub fn enable_by_default() -> Result<bool, String> {
        if !supported() {
            return Ok(false);
        }
        here(|handoff| handoff.enable_by_default())
    }

    /// Enciende o apaga el traspaso para este usuario.
    pub fn set_enabled(enabled: bool) -> Result<DefaultTerminalHandoff, String> {
        if enabled && !supported() {
            return Err("Necesita Windows 11 22H2 o posterior.".into());
        }
        here(|handoff| {
            if enabled {
                handoff.enable()
            } else {
                handoff.disable()
            }
        })?;
        log_info!(
            "Terminal predeterminada de Windows cambiada",
            serde_json::json!({ "wterminal": enabled })
        );
        Ok(status())
    }

    /// Las consolas de administrador (HKLM). Sin elevar, se pide UAC y se
    /// espera a la copia elevada (`integration set default-terminal-admin`).
    pub fn set_admin(enabled: bool) -> Result<DefaultTerminalHandoff, String> {
        if enabled && !supported() {
            return Err("Necesita Windows 11 22H2 o posterior.".into());
        }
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
        here(|handoff| handoff.set_machine(enabled))?;
        log_info!(
            "Terminal predeterminada: consolas de administrador",
            serde_json::json!({ "enabled": enabled })
        );
        Ok(status())
    }

    /// Al arrancar (`Handoff::repair`).
    pub fn repair_at_startup() {
        match here(|handoff| handoff.repair(crate::platform::is_process_elevated())) {
            Ok(repaired) if repaired.is_empty() => {}
            Ok(repaired) => log_info!(
                "Terminal predeterminada: registro reparado con esta copia",
                serde_json::json!({ "scopes": format!("{repaired:?}") })
            ),
            Err(error) => log_warn!(
                "Terminal predeterminada: no se pudo reparar el registro",
                serde_json::json!({ "error": error })
            ),
        }
    }

    /// Al desinstalar (`Handoff::remove`).
    pub fn uninstall_cleanup() -> Result<(), String> {
        here(|handoff| handoff.remove(crate::platform::is_process_elevated()))
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::platform::registry_hive::TestHive;

        const WT_CONSOLE: &str = "{2EACA947-7F5F-4CFA-BA87-8F7FBEEFBE69}";
        const WT_TERMINAL: &str = "{E12CFF52-A866-4C77-9A90-F570A7AA2C6B}";
        const WT_PROXY: &str = "{3171DE52-6EFA-4AEF-8A9F-D02BD67E7A4F}";

        /// Una copia de WTerminal con sus archivos en una carpeta.
        struct Copy {
            folder: tempfile::TempDir,
            /// OpenConsole va aparte, como en el portable de un solo archivo.
            cache: Option<tempfile::TempDir>,
        }

        impl Copy {
            fn installed() -> Copy {
                let folder = tempfile::tempdir().unwrap();
                for name in ["wterminal.exe", PROXY_DLL, OPENCONSOLE_EXE] {
                    std::fs::write(folder.path().join(name), "").unwrap();
                }
                Copy {
                    folder,
                    cache: None,
                }
            }

            fn portable() -> Copy {
                let (folder, cache) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
                std::fs::write(folder.path().join("wterminal.exe"), "").unwrap();
                for name in [PROXY_DLL, OPENCONSOLE_EXE] {
                    std::fs::write(cache.path().join(name), "").unwrap();
                }
                Copy {
                    folder,
                    cache: Some(cache),
                }
            }

            fn files(&self) -> Files {
                let folder = self.folder.path();
                let library = self.cache.as_ref().map_or(folder, |cache| cache.path());
                Files {
                    exe: folder.join("wterminal.exe"),
                    proxy: library.join(PROXY_DLL),
                    console: library.join(OPENCONSOLE_EXE),
                }
            }
        }

        struct Windows {
            test: TestHive,
            machine: Hive,
        }

        impl Windows {
            fn new() -> Windows {
                let test = TestHive::new();
                let machine = test.machine();
                Windows { test, machine }
            }

            fn from<'a>(&'a self, copy: &Copy) -> Handoff<'a> {
                Handoff {
                    user: &self.test.hive,
                    machine: &self.machine,
                    files: copy.files(),
                }
            }

            fn chosen(&self) -> (Option<String>, Option<String>) {
                let read = |name| self.test.hive.user_value(STARTUP_KEY, name);
                (read(DELEGATION_CONSOLE), read(DELEGATION_TERMINAL))
            }

            fn choose(&self, console: &str, terminal: &str) {
                for (name, value) in [
                    (DELEGATION_CONSOLE, console),
                    (DELEGATION_TERMINAL, terminal),
                ] {
                    self.test.hive.put(STARTUP_KEY, name, value).unwrap();
                }
            }
        }

        fn ours() -> (Option<String>, Option<String>) {
            (
                Some(OPENCONSOLE_CLSID.to_string()),
                Some(SERVER_CLSID.to_string()),
            )
        }

        #[test]
        fn encenderla_y_apagarla_deja_todo_como_estaba() {
            for previous in [None, Some((WT_CONSOLE, WT_TERMINAL))] {
                for copy in [Copy::installed(), Copy::portable()] {
                    let windows = Windows::new();
                    if let Some((console, terminal)) = previous {
                        windows.choose(console, terminal);
                    } else {
                        // La clave existe siempre en Windows 11.
                        windows.test.hive.put(STARTUP_KEY, "x", "x").unwrap();
                    }
                    windows
                        .test
                        .hive
                        .put(&format!(r"{CLASSES}\CLSID\{{otra}}"), "", "x")
                        .unwrap();
                    windows
                        .test
                        .hive
                        .put(&format!(r"{CLASSES}\Interface\{{otra}}"), "", "x")
                        .unwrap();
                    windows
                        .test
                        .hive
                        .put(r"Software\WTerminal", "x", "x")
                        .unwrap();
                    let before = windows.test.user_dump();
                    let handoff = windows.from(&copy);
                    assert!(!handoff.enabled());
                    handoff.enable().unwrap();
                    assert!(handoff.enabled() && handoff.healthy(Scope::User));
                    assert!(!handoff.admin());
                    assert_eq!(windows.chosen(), ours());
                    // Encenderla otra vez no pisa lo guardado de antes.
                    handoff.enable().unwrap();
                    handoff.disable().unwrap();
                    assert!(!handoff.enabled());
                    assert_eq!(windows.test.user_dump(), before, "{previous:?}");
                }
            }
        }

        #[test]
        fn de_fabrica_se_enciende_si_windows_decide_solo() {
            let auto = "{00000000-0000-0000-0000-000000000000}";
            for (previous, expected) in [
                (None, true),
                (Some((auto, auto)), true),
                (Some((WT_CONSOLE, WT_TERMINAL)), false),
                (Some(("{B23D10C0-E52E-411E-9D5B-C09FDF709C7D}", "")), false),
            ] {
                let windows = Windows::new();
                if let Some((console, terminal)) = previous {
                    windows.choose(console, terminal);
                }
                let before = windows.test.user_dump();
                let copy = Copy::installed();
                let handoff = windows.from(&copy);
                assert_eq!(handoff.enable_by_default(), Ok(expected), "{previous:?}");
                assert_eq!(handoff.enabled(), expected);
                if !expected {
                    assert_eq!(windows.test.user_dump(), before);
                }
            }
            // La que recibe otra copia, y una a la que le faltan archivos.
            let windows = Windows::new();
            let (one, two) = (Copy::installed(), Copy::installed());
            windows.from(&one).enable().unwrap();
            assert_eq!(windows.from(&two).enable_by_default(), Ok(false));
            let windows = Windows::new();
            std::fs::remove_file(two.files().proxy).unwrap();
            assert_eq!(windows.from(&two).enable_by_default(), Ok(false));
        }

        #[test]
        fn si_despues_se_eligio_otra_terminal_se_queda_esa() {
            let windows = Windows::new();
            let copy = Copy::installed();
            let handoff = windows.from(&copy);
            handoff.enable().unwrap();
            windows.choose(WT_CONSOLE, WT_TERMINAL);
            assert!(!handoff.enabled());
            handoff.disable().unwrap();
            assert_eq!(
                windows.chosen(),
                (Some(WT_CONSOLE.to_string()), Some(WT_TERMINAL.to_string()))
            );
            assert_eq!(handoff.server(Scope::User), None);
        }

        #[test]
        fn lo_de_windows_terminal_vuelve_a_su_sitio() {
            let windows = Windows::new();
            let hive = &windows.test.hive;
            let folder = tempfile::tempdir().unwrap();
            let console = folder.path().join("OpenConsole.exe");
            std::fs::write(&console, "").unwrap();
            hive.put(
                &format!(r"{CLASSES}\{}", console_key()),
                "",
                &format!("\"{}\"", console.display()),
            )
            .unwrap();
            for (iid, name) in PROXY_INTERFACES {
                hive.put(&format!(r"{CLASSES}\Interface\{iid}"), "", name)
                    .unwrap();
                hive.put(
                    &format!(r"{CLASSES}\Interface\{iid}\ProxyStubClsid32"),
                    "",
                    WT_PROXY,
                )
                .unwrap();
            }
            hive.put(r"Software\WTerminal", "x", "x").unwrap();
            hive.put(STARTUP_KEY, "x", "x").unwrap();
            let before = windows.test.user_dump();
            let copy = Copy::installed();
            let handoff = windows.from(&copy);
            handoff.enable().unwrap();
            assert!(handoff.healthy(Scope::User));
            handoff.disable().unwrap();
            assert_eq!(windows.test.user_dump(), before);
        }

        #[test]
        fn un_openconsole_que_ya_no_esta_se_cambia_por_el_nuestro() {
            let windows = Windows::new();
            let copy = Copy::installed();
            let handoff = windows.from(&copy);
            windows
                .test
                .hive
                .put(
                    &format!(r"{CLASSES}\{}", console_key()),
                    "",
                    r#""C:\no-existe\OpenConsole.exe""#,
                )
                .unwrap();
            handoff.enable().unwrap();
            assert_eq!(
                handoff
                    .class(Scope::User, &console_key(), "")
                    .and_then(|command| command_exe(&command)),
                Some(copy.files().console.to_string_lossy().into_owned())
            );
        }

        #[test]
        fn sin_sus_archivos_no_se_registra_nada() {
            let windows = Windows::new();
            let copy = Copy::installed();
            std::fs::remove_file(copy.files().proxy).unwrap();
            let before = windows.test.user_dump();
            let error = windows.from(&copy).enable().unwrap_err();
            assert!(error.contains(PROXY_DLL), "{error}");
            assert_eq!(windows.test.user_dump(), before);
        }

        #[test]
        fn se_repara_lo_que_borro_un_antivirus() {
            for damage in [
                format!(r"CLSID\{SERVER_CLSID}"),
                format!(r"CLSID\{PROXY_CLSID}"),
                format!(r"CLSID\{OPENCONSOLE_CLSID}"),
                format!(r"Interface\{}", PROXY_INTERFACES[2].0),
            ] {
                let windows = Windows::new();
                windows.choose(WT_CONSOLE, WT_TERMINAL);
                let copy = Copy::installed();
                let handoff = windows.from(&copy);
                handoff.enable().unwrap();
                assert_eq!(handoff.repair(false).unwrap(), []);
                windows
                    .test
                    .hive
                    .delete_tree(&format!(r"{CLASSES}\{damage}"));
                assert_eq!(handoff.repair(false).unwrap(), [Scope::User], "{damage}");
                assert!(handoff.healthy(Scope::User));
                assert_eq!(handoff.repair(false).unwrap(), []);
                // Lo guardado de antes sigue ahí.
                handoff.disable().unwrap();
                assert_eq!(windows.chosen().1.as_deref(), Some(WT_TERMINAL));
            }
        }

        #[test]
        fn si_la_copia_registrada_ya_no_existe_la_releva_esta() {
            let windows = Windows::new();
            let old = Copy::portable();
            windows.from(&old).enable().unwrap();
            windows.from(&old).set_machine(true).unwrap();
            let new = Copy::installed();
            let handoff = windows.from(&new);
            // Mientras existe, no se toca.
            assert!(handoff.other_copy(Scope::User).is_some());
            assert_eq!(handoff.repair(true).unwrap(), []);
            drop(old);
            assert_eq!(handoff.other_copy(Scope::User), None);
            // Sin ser administrador solo se arregla lo del usuario.
            assert_eq!(handoff.repair(false).unwrap(), [Scope::User]);
            assert_eq!(handoff.repair(true).unwrap(), [Scope::Machine]);
            assert!(handoff.healthy(Scope::User) && handoff.healthy(Scope::Machine));
        }

        #[test]
        fn apagada_no_se_repara() {
            let windows = Windows::new();
            let copy = Copy::installed();
            assert_eq!(windows.from(&copy).repair(true).unwrap(), []);
            windows.choose(WT_CONSOLE, WT_TERMINAL);
            assert_eq!(windows.from(&copy).repair(true).unwrap(), []);
            assert_eq!(windows.from(&copy).server(Scope::User), None);
        }

        #[test]
        fn una_instalacion_a_medias_devuelve_la_terminal_apartada() {
            let windows = Windows::new();
            let copy = Copy::installed();
            let handoff = windows.from(&copy);
            handoff.enable().unwrap();
            let hive = &windows.test.hive;
            let suspend = |terminal: &str| {
                hive.put(HANDOFF_KEY, INSTALL_SUSPENDED_TERMINAL, terminal)
                    .unwrap();
                hive.put(HANDOFF_KEY, INSTALL_SUSPENDED_CONSOLE, OPENCONSOLE_CLSID)
                    .unwrap();
                for name in [DELEGATION_CONSOLE, DELEGATION_TERMINAL] {
                    hive.delete_value(STARTUP_KEY, name);
                }
            };
            suspend(SERVER_CLSID);
            assert!(!handoff.enabled());
            handoff.repair(false).unwrap();
            assert!(handoff.enabled());
            assert_eq!(
                hive.user_value(HANDOFF_KEY, INSTALL_SUSPENDED_TERMINAL),
                None
            );
            assert_eq!(
                hive.user_value(HANDOFF_KEY, INSTALL_SUSPENDED_CONSOLE),
                None
            );
            // La de otro programa no la devuelve WTerminal.
            suspend(WT_TERMINAL);
            handoff.repair(false).unwrap();
            assert_eq!(windows.chosen(), (None, None));
        }

        #[test]
        fn las_consolas_de_administrador_van_aparte() {
            let windows = Windows::new();
            let copy = Copy::installed();
            let handoff = windows.from(&copy);
            let user = windows.test.user_dump();
            handoff.set_machine(true).unwrap();
            assert!(handoff.admin() && !handoff.enabled());
            assert_eq!(windows.test.user_dump(), user);
            handoff.enable().unwrap();
            handoff.disable().unwrap();
            assert!(handoff.admin());
            handoff.set_machine(false).unwrap();
            assert!(!handoff.admin());
            assert_eq!(handoff.server(Scope::Machine), None);
        }

        #[test]
        fn al_desinstalar_no_queda_nada_de_esta_copia() {
            for elevated in [true, false] {
                let windows = Windows::new();
                windows.test.hive.put(STARTUP_KEY, "x", "x").unwrap();
                windows
                    .test
                    .hive
                    .put(r"Software\WTerminal", "x", "x")
                    .unwrap();
                windows
                    .test
                    .hive
                    .put(&format!(r"{CLASSES}\CLSID\x"), "", "x")
                    .unwrap();
                windows
                    .test
                    .hive
                    .put(&format!(r"{CLASSES}\Interface\x"), "", "x")
                    .unwrap();
                let before = windows.test.user_dump();
                let copy = Copy::installed();
                let handoff = windows.from(&copy);
                handoff.enable().unwrap();
                handoff.set_machine(true).unwrap();
                handoff.remove(elevated).unwrap();
                assert_eq!(windows.test.user_dump(), before);
                assert_eq!(handoff.admin(), !elevated);
            }
        }

        #[test]
        fn al_desinstalar_una_copia_se_queda_lo_de_la_otra() {
            let windows = Windows::new();
            let (one, two) = (Copy::installed(), Copy::portable());
            windows.from(&one).enable().unwrap();
            windows.from(&one).set_machine(true).unwrap();
            windows.from(&two).remove(true).unwrap();
            let left = windows.from(&one);
            assert!(left.enabled() && left.healthy(Scope::User) && left.admin());
            // La que borró un antivirus sin desinstalarse no deja nada: la
            // quita cualquier otra.
            drop(one);
            windows.from(&two).remove(true).unwrap();
            assert_eq!(windows.chosen(), (None, None));
            assert_eq!(windows.from(&two).server(Scope::Machine), None);
        }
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
        assert!(crate::platform::registry_hive::command_points_to(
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
