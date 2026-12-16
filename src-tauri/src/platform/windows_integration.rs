//! Integración de WTerminal con Windows, siempre por usuario (HKCU).
//! Nunca escribe HKLM ni suplanta los CLSID de delegación de consola: Windows
//! solo admite como terminal predeterminada moderna a hosts que implementan su
//! servidor de delegación. Sí registra App Paths, protocolo y menús de carpeta.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowsIntegrationStatus {
    pub supported: bool,
    pub context_menu_registered: bool,
    pub protocol_registered: bool,
    pub app_path_registered: bool,
    pub nsudo_available: bool,
    pub nsudo_path: Option<String>,
    pub modern_default_terminal_supported: bool,
    pub note: String,
    /// WTerminal se está ejecutando como administrador.
    pub elevated: bool,
    /// Cómo se abrirá NSudo: `direct`, `gsudo`, `windows-sudo` o
    /// `needs-admin` (`environments::NsudoLauncher`).
    pub nsudo_launcher: String,
    pub gsudo_path: Option<String>,
    /// Modo del sudo de Windows: `missing`, `disabled`, `new-window`,
    /// `input-disabled` o `inline`.
    pub windows_sudo: String,
    /// Este ejecutable lleva la marca de compatibilidad RUNASADMIN (escudo en
    /// el icono y UAC antes de abrirse). Solo la pone el usuario desde Ajustes.
    pub run_as_admin_flag: bool,
    /// Abrir aquí como administrador, «terminal» en el buscador, las
    /// asociaciones de scripts y la terminal predeterminada (11-12,
    /// `platform/windows_shell_extras.rs`).
    pub extras: super::windows_shell_extras::ShellExtrasStatus,
}

/// Donde Windows guarda, por usuario, la compatibilidad de cada ejecutable.
#[cfg(windows)]
const LAYERS_KEY: &str = r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";
const RUN_AS_ADMIN: &str = "RUNASADMIN";
#[cfg(windows)]
const APP_PATH_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\App Paths\wterminal.exe";

/// Valor de `Layers` con la marca RUNASADMIN puesta o quitada, conservando las
/// demás marcas (`~ WIN8RTM RUNASADMIN`). `None` si no queda ninguna: entonces
/// el valor se borra en vez de dejarlo vacío.
pub fn layers_with_run_as_admin(existing: &str, enabled: bool) -> Option<String> {
    let mut flags: Vec<&str> = existing
        .split_whitespace()
        .filter(|flag| *flag != "~" && !flag.eq_ignore_ascii_case(RUN_AS_ADMIN))
        .collect();
    if enabled {
        flags.push(RUN_AS_ADMIN);
    }
    (!flags.is_empty()).then(|| format!("~ {}", flags.join(" ")))
}

#[cfg(windows)]
fn current_layers() -> Option<String> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let name = std::env::current_exe().ok()?.to_string_lossy().into_owned();
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(LAYERS_KEY)
        .ok()?
        .get_value::<String, _>(&name)
        .ok()
}

#[cfg(windows)]
fn run_as_admin_flag_set() -> bool {
    current_layers().is_some_and(|value| {
        value
            .split_whitespace()
            .any(|flag| flag.eq_ignore_ascii_case(RUN_AS_ADMIN))
    })
}

/// Pone o quita la marca RUNASADMIN de este ejecutable, solo para el usuario
/// actual. Es la alternativa a «Iniciar siempre como administrador» para quien
/// quiere el escudo en el icono: Windows pide el UAC antes de abrirlo.
#[cfg(windows)]
pub fn set_run_as_admin_flag(enabled: bool) -> Result<WindowsIntegrationStatus, String> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let name = exe.to_string_lossy().into_owned();
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(LAYERS_KEY)
        .map_err(|error| error.to_string())?;
    let existing: String = key.get_value(&name).unwrap_or_default();
    match layers_with_run_as_admin(&existing, enabled) {
        Some(value) => key
            .set_value(&name, &value)
            .map_err(|error| error.to_string())?,
        None => {
            let _ = key.delete_value(&name);
        }
    }
    log_info!(
        "Marca de compatibilidad «ejecutar como administrador» actualizada",
        serde_json::json!({ "exe": name, "enabled": enabled })
    );
    Ok(status())
}

#[cfg(windows)]
fn command_value(exe: &std::path::Path, placeholder: &str) -> String {
    format!("\"{}\" \"--open-path\" \"{placeholder}\"", exe.display())
}

/// El menú de las carpetas lo puso este ejecutable (no otra copia, como un
/// portable): solo entonces se reescribe al arrancar.
#[cfg(windows)]
fn registered_by_this_copy() -> bool {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Classes\Directory\shell\WTerminal\command")
        .and_then(|key| key.get_value::<String, _>(""))
        .ok()
        .is_some_and(|command| {
            super::windows_shell_extras::command_points_to(&command, &exe.to_string_lossy())
        })
}

#[cfg(windows)]
fn key_exists(path: &str) -> bool {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    RegKey::predef(HKEY_CURRENT_USER).open_subkey(path).is_ok()
}

#[cfg(windows)]
fn context_menu_keys_registered() -> bool {
    [
        r"Software\Classes\Directory\Background\shell\WTerminal",
        r"Software\Classes\Directory\shell\WTerminal",
        r"Software\Classes\*\shell\WTerminal",
    ]
    .into_iter()
    .all(key_exists)
}

#[cfg(windows)]
pub fn status() -> WindowsIntegrationStatus {
    let nsudo_path = super::nsudo_path();
    WindowsIntegrationStatus {
        supported: true,
        context_menu_registered: context_menu_keys_registered(),
        protocol_registered: key_exists(r"Software\Classes\wterminal\shell\open\command"),
        app_path_registered: key_exists(APP_PATH_KEY),
        nsudo_available: nsudo_path.is_some(),
        nsudo_path,
        modern_default_terminal_supported: false,
        note: "WTerminal recibe consolas traspasadas (wterminal adopt) y pestañas de otros programas (wterminal open); el traspaso directo desde el host de consola de Windows lo conecta la parte del sistema. Todo se registra solo para tu usuario (HKCU).".into(),
        elevated: super::is_process_elevated(),
        nsudo_launcher: crate::environments::current_nsudo_launcher().as_str().to_string(),
        gsudo_path: super::gsudo_path().map(|path| path.to_string_lossy().into_owned()),
        windows_sudo: super::windows_sudo().as_str().to_string(),
        run_as_admin_flag: run_as_admin_flag_set(),
        extras: super::windows_shell_extras::status(),
    }
}

#[cfg(not(windows))]
pub fn status() -> WindowsIntegrationStatus {
    WindowsIntegrationStatus {
        supported: false,
        context_menu_registered: false,
        protocol_registered: false,
        app_path_registered: false,
        nsudo_available: false,
        nsudo_path: None,
        modern_default_terminal_supported: false,
        note: "Integración disponible únicamente en Windows.".into(),
        elevated: false,
        nsudo_launcher: "direct".into(),
        gsudo_path: None,
        windows_sudo: "missing".into(),
        run_as_admin_flag: false,
        extras: super::windows_shell_extras::status(),
    }
}

/// Lo que quiere el usuario de los menús, App Paths y `wterminal://` (04-12,
/// Romen: «¿por qué esto está apagado? Debería ser de fábrica»). Como el PATH:
/// se activan solos la primera vez; si se apagan (Ajustes o la casilla del
/// instalador) se apunta y ya no vuelven solos. Desinstalar lo olvida.
#[cfg(windows)]
const STATE: &str = r"Software\WTerminal\WindowsIntegration";

/// Las pruebas (E2E y el smoke de la build) nunca registran su ejecutable
/// temporal en el perfil real del usuario.
#[cfg_attr(not(windows), allow(dead_code))]
fn automated() -> bool {
    std::env::var("LTERMINAL_E2E_TESTING").as_deref() == Ok("1")
        || std::env::var("LTERMINAL_E2E_DISABLE_PATH_AUTO").as_deref() == Ok("1")
}

/// Se activa sola si nadie la ha apagado y no hay nada registrado: si ya está
/// (también si es de otra copia, como un portable), se deja como está.
pub fn should_auto_enable(preference: Option<bool>, registered: bool, automated: bool) -> bool {
    !automated && preference != Some(false) && !registered
}

#[cfg(windows)]
fn auto_enable_preference() -> Option<bool> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(STATE)
        .ok()?
        .get_value::<u32, _>("AutoEnable")
        .ok()
        .map(|value| value != 0)
}

#[cfg(windows)]
fn save_auto_enable_preference(enabled: bool) {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    if automated() {
        return;
    }
    let saved = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(STATE)
        .and_then(|(state, _)| state.set_value("AutoEnable", &u32::from(enabled)));
    if let Err(error) = saved {
        log_warn!(
            "No se pudo guardar la preferencia de los menús de WTerminal",
            serde_json::json!({ "enabled": enabled, "error": error.to_string() })
        );
    }
}

/// Al arrancar: los menús «Abrir con WTerminal», App Paths y `wterminal://`
/// se registran solos salvo que el usuario los haya apagado.
#[cfg(windows)]
pub fn ensure_default_enabled() -> Result<(), String> {
    let current = status();
    let registered = current.context_menu_registered
        || current.protocol_registered
        || current.app_path_registered;
    let preference = auto_enable_preference();
    // Lo de 11-12 (administrador, buscador y scripts), una vez y con los
    // menús: si se apagaron, tampoco.
    if !automated() {
        super::windows_shell_extras::ensure_defaults_once(preference == Some(false))?;
    }
    if !should_auto_enable(preference, registered, automated()) {
        // Ya puestos por esta copia: se reescriben (cuesta poco) para que
        // tengan el texto de esta versión y el idioma de ahora, p. ej.
        // «Abrir WTerminal aquí» en las carpetas (16-12).
        if current.context_menu_registered && !automated() && registered_by_this_copy() {
            set_enabled(true)?;
        }
        return Ok(());
    }
    set_enabled(true)?;
    log_info!("Menús «Abrir con WTerminal», App Paths y wterminal:// activados de fábrica");
    Ok(())
}

#[cfg(not(windows))]
pub fn ensure_default_enabled() -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
pub fn set_enabled(enabled: bool) -> Result<WindowsIntegrationStatus, String> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    save_auto_enable_preference(enabled);
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let directory_command = command_value(&exe, "%V");
    let file_command = command_value(&exe, "%1");
    let keys = [
        (
            r"Software\Classes\Directory\Background\shell\WTerminal",
            directory_command.as_str(),
        ),
        (
            r"Software\Classes\Directory\shell\WTerminal",
            directory_command.as_str(),
        ),
        (r"Software\Classes\*\shell\WTerminal", file_command.as_str()),
    ];
    if enabled {
        // Carpetas y fondo de carpeta: «Abrir WTerminal aquí», como el de
        // administrador; un archivo suelto: «Abrir con WTerminal» (16-12,
        // Romen: «deberían ser Abrir aquí, no abrir con»). En el idioma de
        // la interfaz.
        let t = crate::i18n::Translator::new(&crate::i18n::active_language());
        let here = t.t("integration.verbHere", "Abrir WTerminal aquí");
        let open_with = t.t("integration.verbOpen", "Abrir con WTerminal");
        for (path, command) in keys {
            let (key, _) = hkcu
                .create_subkey(path)
                .map_err(|error| error.to_string())?;
            let label = if path.starts_with(r"Software\Classes\Directory") {
                &here
            } else {
                &open_with
            };
            key.set_value("", label)
                .map_err(|error| error.to_string())?;
            key.set_value("Icon", &exe.to_string_lossy().as_ref())
                .map_err(|error| error.to_string())?;
            let (command_key, _) = key
                .create_subkey("command")
                .map_err(|error| error.to_string())?;
            command_key
                .set_value("", &command)
                .map_err(|error| error.to_string())?;
        }
        let (protocol, _) = hkcu
            .create_subkey(r"Software\Classes\wterminal")
            .map_err(|error| error.to_string())?;
        protocol
            .set_value("", &"URL:WTerminal Protocol")
            .map_err(|error| error.to_string())?;
        protocol
            .set_value("URL Protocol", &"")
            .map_err(|error| error.to_string())?;
        let (protocol_command, _) = protocol
            .create_subkey(r"shell\open\command")
            .map_err(|error| error.to_string())?;
        protocol_command
            .set_value("", &format!("\"{}\" \"%1\"", exe.display()))
            .map_err(|error| error.to_string())?;
        let (app_path, _) = hkcu
            .create_subkey(APP_PATH_KEY)
            .map_err(|error| error.to_string())?;
        app_path
            .set_value("", &exe.to_string_lossy().as_ref())
            .map_err(|error| error.to_string())?;
        if let Some(parent) = exe.parent() {
            app_path
                .set_value("Path", &parent.to_string_lossy().as_ref())
                .map_err(|error| error.to_string())?;
        }
    } else {
        for (path, _) in keys {
            let _ = hkcu.delete_subkey_all(path);
        }
        let _ = hkcu.delete_subkey_all(r"Software\Classes\wterminal");
        let _ = hkcu.delete_subkey_all(APP_PATH_KEY);
    }
    Ok(status())
}

#[cfg(not(windows))]
pub fn set_enabled(_enabled: bool) -> Result<WindowsIntegrationStatus, String> {
    Err("La integración con el Registro solo existe en Windows".into())
}

/// Desinstalación: quita los menús, el protocolo y App Paths, salvo que los
/// registrara otra copia de WTerminal. Se escriben juntos, así que App Paths
/// dice de cuál son.
#[cfg(windows)]
pub fn uninstall_cleanup() -> Result<(), String> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let registered = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(APP_PATH_KEY)
        .and_then(|key| key.get_value::<String, _>(""))
        .ok();
    if super::path_integration::owned_by_other_copy(
        registered.as_deref(),
        &exe.to_string_lossy(),
        &|path| std::path::Path::new(path).exists(),
    ) {
        // App Paths (y lo que se escribió con él) es de otra copia que sigue
        // existiendo y se queda. Lo que apunta a esta copia lo escribió ella
        // (cada copia enciende sus menús y extras por su cuenta) y se va con
        // ella: si no, quedaría apuntando a un ejecutable borrado.
        let own = exe.to_string_lossy();
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let command_of = |path: &str| -> Option<String> {
            hkcu.open_subkey(format!(r"{path}\command"))
                .and_then(|key| key.get_value::<String, _>(""))
                .ok()
        };
        for path in [
            r"Software\Classes\Directory\Background\shell\WTerminal",
            r"Software\Classes\Directory\shell\WTerminal",
            r"Software\Classes\*\shell\WTerminal",
            r"Software\Classes\wterminal\shell\open",
        ] {
            if command_of(path).is_some_and(|command| {
                super::windows_shell_extras::command_points_to(&command, &own)
            }) {
                let target = if path.ends_with(r"\shell\open") {
                    r"Software\Classes\wterminal"
                } else {
                    path
                };
                let _ = hkcu.delete_subkey_all(target);
            }
        }
        super::windows_shell_extras::uninstall_cleanup_pointing_to(&own);
        return Ok(());
    }
    set_enabled(false)?;
    super::windows_shell_extras::uninstall_cleanup();
    // Sin la preferencia «apagada» que acaba de apuntar `set_enabled(false)`:
    // una reinstalación vuelve a activarlos de fábrica, como el PATH.
    match RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(STATE) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "No se pudo borrar la preferencia de los menús de WTerminal: {error}"
        )),
    }
}

#[tauri::command]
pub fn windows_integration_status() -> WindowsIntegrationStatus {
    status()
}

#[tauri::command(async)]
pub fn windows_integration_set(enabled: bool) -> Result<WindowsIntegrationStatus, String> {
    set_enabled(enabled)
}

/// Enciende o apaga un elemento de la integración (11-12): `menus`,
/// `admin-menu`, `search` o `assoc.<ext>.<run|open|default>`. Es lo mismo que
/// `wterminal integration set <elemento> on|off`.
#[cfg(windows)]
pub fn set_item(item: &str, enabled: bool) -> Result<WindowsIntegrationStatus, String> {
    use super::windows_shell_extras as extras;
    match item {
        "menus" => return set_enabled(enabled),
        "admin-menu" => extras::set_admin_menu(enabled)?,
        "search" => extras::set_search(enabled)?,
        // La terminal predeterminada de Windows (traspaso de consolas).
        "default-terminal" => {
            super::default_terminal::set_enabled(enabled)?;
        }
        "default-terminal-admin" => {
            super::default_terminal::set_admin(enabled)?;
        }
        "default-terminal-banner" => {
            super::handoff_banner::set_installed(enabled)?;
        }
        other => match extras::parse_association_item(other) {
            Some((ext, verb)) => extras::set_association(&ext, verb, enabled)?,
            None => {
                return Err(format!(
                    "Elemento desconocido: «{other}». Usa menus, admin-menu, search, default-terminal, default-terminal-admin, default-terminal-banner o assoc.<ext>.<run|open|default> (ext: {}).",
                    extras::SCRIPT_EXTENSIONS.join(", ")
                ))
            }
        },
    }
    log_info!(
        "Integración de Windows cambiada",
        serde_json::json!({ "item": item, "enabled": enabled })
    );
    Ok(status())
}

#[cfg(not(windows))]
pub fn set_item(_item: &str, _enabled: bool) -> Result<WindowsIntegrationStatus, String> {
    Err("La integración con el Registro solo existe en Windows".into())
}

/// `windows:integrationItem`: un elemento de la integración desde Ajustes.
#[tauri::command(async)]
pub fn windows_integration_item_set(
    item: String,
    enabled: bool,
) -> Result<WindowsIntegrationStatus, String> {
    set_item(&item, enabled)
}

/// `windows:defaultTerminalSettings`: abre el ajuste de Windows de la
/// terminal predeterminada (Sistema › Para programadores › Terminal).
#[tauri::command(async)]
pub fn windows_default_terminal_settings() -> Result<(), String> {
    #[cfg(windows)]
    {
        crate::process::hidden_command("explorer.exe")
            .arg("ms-settings:developers")
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
    #[cfg(not(windows))]
    {
        Err("Solo disponible en Windows".into())
    }
}

/// El sudo de Windows (Windows 11 24H2 y posteriores): si existe y en qué
/// modo está. WTerminal lo usa para reintentar como administrador lo que lo
/// pide («Actualizar todo con winget», acciones de administrador) cuando no
/// hay gsudo, y solo «en línea» (`normal`) puede escribir en la misma pestaña.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WindowsSudoStatus {
    /// `sudo.exe` está en `System32`.
    pub available: bool,
    /// `disabled`, `forceNewWindow`, `disableInput` o `normal` (en línea).
    pub mode: String,
}

/// El valor `Enabled` de `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Sudo`
/// a su nombre de `sudo config`.
pub fn sudo_mode_name(value: Option<u32>) -> &'static str {
    match value {
        Some(1) => "forceNewWindow",
        Some(2) => "disableInput",
        Some(3) => "normal",
        _ => "disabled",
    }
}

/// `windows:sudoStatus`
#[tauri::command(async)]
pub fn windows_sudo_status() -> WindowsSudoStatus {
    #[cfg(windows)]
    {
        let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let available = std::path::Path::new(&system_root)
            .join("System32")
            .join("sudo.exe")
            .is_file();
        let value = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
            .open_subkey(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Sudo")
            .and_then(|key| key.get_value::<u32, _>("Enabled"))
            .ok();
        WindowsSudoStatus {
            available,
            mode: sudo_mode_name(value).to_string(),
        }
    }
    #[cfg(not(windows))]
    {
        WindowsSudoStatus {
            available: false,
            mode: "disabled".into(),
        }
    }
}

/// La orden elevada que deja el sudo de Windows en `mode` (`normal` o
/// `disable`): `sudo config --enable <mode>` con el UAC, en PowerShell.
pub fn sudo_config_script(mode: &str) -> String {
    format!(
        "try {{ $p = Start-Process -FilePath \"$env:SystemRoot\\System32\\sudo.exe\" -ArgumentList 'config','--enable','{mode}' -Verb RunAs -WindowStyle Hidden -Wait -PassThru; exit $p.ExitCode }} catch {{ exit 1223 }}"
    )
}

/// Cambia el modo del sudo de Windows y comprueba que quedó como se pidió.
#[cfg(windows)]
fn set_windows_sudo(mode: &str, expected: &str, done: &str) -> Result<WindowsSudoStatus, String> {
    let before = windows_sudo_status();
    if !before.available {
        return Err("Este Windows no trae sudo (llega con Windows 11 24H2).".into());
    }
    if before.mode == expected {
        return Ok(before);
    }
    let status = crate::process::hidden_command("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &sudo_config_script(mode),
        ])
        .status()
        .map_err(|error| error.to_string())?;
    let after = windows_sudo_status();
    if after.mode == expected {
        crate::log_info!(done, serde_json::json!({ "mode": after.mode }));
        return Ok(after);
    }
    if status.code() == Some(1223) {
        return Err("Se canceló el permiso de Windows (UAC).".into());
    }
    Err(format!(
        "sudo no quedó como se pidió (código {}).",
        status.code().unwrap_or(-1)
    ))
}

/// `windows:sudoEnable`: activa el sudo de Windows «en línea» con
/// `sudo config --enable normal`, como administrador (Windows pide el UAC).
/// Devuelve el estado que queda.
#[tauri::command(async)]
pub fn windows_sudo_enable() -> Result<WindowsSudoStatus, String> {
    #[cfg(windows)]
    {
        set_windows_sudo("normal", "normal", "sudo de Windows activado en línea")
    }
    #[cfg(not(windows))]
    {
        Err("Solo disponible en Windows".into())
    }
}

/// `windows:sudoDisable`: lo que se activa se puede quitar (15-12, Romen:
/// «hay opción para habilitar sudo de Windows, pero no para quitarlo»).
/// `sudo config --enable disable`, con el UAC. WTerminal sigue usando gsudo
/// o una ventana de administrador para lo que lo necesite.
#[tauri::command(async)]
pub fn windows_sudo_disable() -> Result<WindowsSudoStatus, String> {
    #[cfg(windows)]
    {
        set_windows_sudo("disable", "disabled", "sudo de Windows desactivado")
    }
    #[cfg(not(windows))]
    {
        Err("Solo disponible en Windows".into())
    }
}

/// Argumento que marca una copia ya relanzada como administrador: evita
/// volver a pedir el UAC en bucle si algo falla.
pub const ELEVATED_RELAUNCH_ARG: &str = "--elevated-relaunch";

/// Lo que decide «Iniciar siempre como administrador» al arrancar.
#[derive(Debug, Clone, Copy, Default)]
pub struct StartElevation {
    /// Esta copia ya es el relanzamiento (lleva `--elevated-relaunch`).
    pub relaunched: bool,
    /// E2E o smoke del build (`LTERMINAL_E2E_TESTING` o
    /// `LTERMINAL_E2E_DISABLE_ADMIN`): nunca piden el UAC.
    pub automated: bool,
    pub start_as_admin: bool,
    pub elevated: bool,
}

impl StartElevation {
    /// Relanzar solo si el usuario lo pidió, no es ya administrador y no es
    /// un relanzamiento ni una prueba automática.
    pub fn should_relaunch(self) -> bool {
        self.start_as_admin && !self.elevated && !self.relaunched && !self.automated
    }
}

/// Argumentos para la copia elevada: los mismos con los que se abrió esta,
/// más la marca de relanzamiento.
pub fn elevated_relaunch_arguments(current: &[String]) -> Vec<String> {
    current
        .iter()
        .filter(|argument| argument.as_str() != ELEVATED_RELAUNCH_ARG)
        .cloned()
        .chain(std::iter::once(ELEVATED_RELAUNCH_ARG.to_string()))
        .collect()
}

/// Abre otra copia de WTerminal como administrador (UAC). Si se lanzó, quien
/// llama cierra esta copia; con el aviso cancelado vuelve un error y todo
/// sigue como estaba.
#[cfg(windows)]
pub fn relaunch_elevated() -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let directory = std::env::current_dir().unwrap_or_else(|_| crate::paths::home_dir());
    let current: Vec<String> = std::env::args().skip(1).collect();
    super::run_elevated(
        &executable,
        &elevated_relaunch_arguments(&current),
        &directory,
    )
}

/// Argumentos para la copia sin elevar: los mismos con los que se abrió esta,
/// sin la marca del relanzamiento elevado.
pub fn unelevated_relaunch_arguments(current: &[String]) -> Vec<String> {
    current
        .iter()
        .filter(|argument| argument.as_str() != ELEVATED_RELAUNCH_ARG)
        .cloned()
        .collect()
}

/// Por qué no se puede volver a una copia sin elevar, o `None` si se puede:
/// solo si esta es administrador y nada la volvería a elevar al abrirse.
pub fn unelevated_restart_blocker(
    elevated: bool,
    start_as_admin: bool,
    run_as_admin_flag: bool,
) -> Option<&'static str> {
    if !elevated {
        Some("WTerminal ya se ejecuta sin permisos de administrador.")
    } else if start_as_admin {
        Some("Elige antes «Sin permisos de administrador»: con «Iniciar siempre como administrador» la copia nueva volvería a elevarse.")
    } else if run_as_admin_flag {
        Some("Elige antes «Sin permisos de administrador»: con la marca de WTerminal.exe Windows volvería a elevarlo.")
    } else {
        None
    }
}

/// Abre otra copia de WTerminal sin elevar (con el token del Explorador). Si
/// se lanzó, quien llama cierra esta copia.
#[cfg(windows)]
pub fn relaunch_unelevated() -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let directory = std::env::current_dir().unwrap_or_else(|_| crate::paths::home_dir());
    let current: Vec<String> = std::env::args().skip(1).collect();
    super::run_unelevated(
        &executable,
        &unelevated_relaunch_arguments(&current),
        &directory,
    )
}

/// `windows:runAsAdminFlag`: el escudo opcional del ejecutable (Ajustes →
/// Permisos de administrador).
#[tauri::command(async)]
pub fn windows_run_as_admin_set(enabled: bool) -> Result<WindowsIntegrationStatus, String> {
    #[cfg(windows)]
    {
        set_run_as_admin_flag(enabled)
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Err("Solo disponible en Windows".into())
    }
}

/// `app:restartAsAdmin`: «Reiniciar como administrador» de Ajustes.
#[tauri::command(async)]
pub fn app_restart_as_admin(app: tauri::AppHandle) -> Result<(), String> {
    #[cfg(windows)]
    {
        relaunch_elevated()?;
        log_info!("WTerminal se reinicia como administrador");
        app.exit(0);
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        Err("Solo disponible en Windows".into())
    }
}

/// `app:restartUnelevated`: «Reiniciar sin permisos de administrador» de
/// Ajustes. Un proceso elevado no puede soltar sus permisos: se abre otra
/// copia sin elevar y esta se cierra.
#[tauri::command(async)]
pub fn app_restart_unelevated(app: tauri::AppHandle) -> Result<(), String> {
    #[cfg(windows)]
    {
        if let Some(reason) = unelevated_restart_blocker(
            super::is_process_elevated(),
            crate::preferences::current().start_as_admin,
            run_as_admin_flag_set(),
        ) {
            return Err(reason.to_string());
        }
        relaunch_unelevated()?;
        log_info!("WTerminal se reinicia sin permisos de administrador");
        app.exit(0);
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        Err("Solo disponible en Windows".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_modo_de_sudo_de_windows_sale_con_su_nombre_de_sudo_config() {
        assert_eq!(sudo_mode_name(None), "disabled");
        assert_eq!(sudo_mode_name(Some(0)), "disabled");
        assert_eq!(sudo_mode_name(Some(1)), "forceNewWindow");
        assert_eq!(sudo_mode_name(Some(2)), "disableInput");
        // «En línea»: el único con el que WTerminal puede reintentar en la
        // misma pestaña (el script de «Actualizar todo» mira `Enabled -eq 3`).
        assert_eq!(sudo_mode_name(Some(3)), "normal");
    }

    #[test]
    fn el_sudo_de_windows_se_activa_y_se_desactiva_con_la_misma_orden() {
        // Lo que se pone se quita: «Activar» y «Desactivar» son la misma
        // `sudo config --enable <modo>`, elevada, y el UAC cancelado sale 1223.
        let on = sudo_config_script("normal");
        let off = sudo_config_script("disable");
        assert!(on.contains("'config','--enable','normal'") && on.contains("-Verb RunAs"));
        assert!(off.contains("'config','--enable','disable'") && off.contains("-Verb RunAs"));
        assert!(off.contains("exit 1223"));
        // `sudo config --enable disable` deja `Enabled` en 0: «disabled».
        assert_eq!(sudo_mode_name(Some(0)), "disabled");
    }

    #[test]
    fn los_menus_se_activan_solos_salvo_que_se_hayan_apagado() {
        // Primer arranque, nada registrado: se activan.
        assert!(should_auto_enable(None, false, false));
        assert!(should_auto_enable(Some(true), false, false));
        // Apagados en Ajustes o en el instalador: no vuelven solos.
        assert!(!should_auto_enable(Some(false), false, false));
        // Ya registrados (también por otra copia): no se tocan.
        assert!(!should_auto_enable(None, true, false));
        // Las pruebas nunca registran su ejecutable temporal.
        assert!(!should_auto_enable(None, false, true));
    }

    #[test]
    fn la_marca_runasadmin_se_pone_y_quita_sin_tocar_las_demas() {
        assert_eq!(
            layers_with_run_as_admin("", true).as_deref(),
            Some("~ RUNASADMIN")
        );
        assert_eq!(layers_with_run_as_admin("~ RUNASADMIN", false), None);
        assert_eq!(
            layers_with_run_as_admin("~ WIN8RTM HIGHDPIAWARE", true).as_deref(),
            Some("~ WIN8RTM HIGHDPIAWARE RUNASADMIN")
        );
        assert_eq!(
            layers_with_run_as_admin("~ WIN8RTM runasadmin HIGHDPIAWARE", false).as_deref(),
            Some("~ WIN8RTM HIGHDPIAWARE")
        );
        // Ponerla dos veces no la duplica.
        assert_eq!(
            layers_with_run_as_admin("~ RUNASADMIN", true).as_deref(),
            Some("~ RUNASADMIN")
        );
    }

    #[test]
    fn solo_se_relanza_si_se_pidio_y_no_es_admin_ni_relanzamiento_ni_prueba() {
        let pedido = StartElevation {
            start_as_admin: true,
            ..StartElevation::default()
        };
        assert!(pedido.should_relaunch());
        assert!(!StartElevation::default().should_relaunch());
        for evitado in [
            StartElevation {
                elevated: true,
                ..pedido
            },
            StartElevation {
                relaunched: true,
                ..pedido
            },
            StartElevation {
                automated: true,
                ..pedido
            },
        ] {
            assert!(!evitado.should_relaunch(), "{evitado:?}");
        }
    }

    #[test]
    fn la_copia_elevada_recibe_los_mismos_argumentos_y_una_sola_marca() {
        let current = vec!["--open-path".to_string(), r"C:\x y".to_string()];
        assert_eq!(
            elevated_relaunch_arguments(&current),
            vec!["--open-path", r"C:\x y", ELEVATED_RELAUNCH_ARG]
        );
        let again = elevated_relaunch_arguments(&elevated_relaunch_arguments(&current));
        assert_eq!(
            again
                .iter()
                .filter(|arg| *arg == ELEVATED_RELAUNCH_ARG)
                .count(),
            1
        );
    }

    #[test]
    fn la_copia_sin_elevar_pierde_la_marca_y_conserva_lo_demas() {
        let current = vec![
            "--open-path".to_string(),
            r"C:\x y".to_string(),
            ELEVATED_RELAUNCH_ARG.to_string(),
        ];
        assert_eq!(
            unelevated_relaunch_arguments(&current),
            vec!["--open-path", r"C:\x y"]
        );
        assert!(unelevated_relaunch_arguments(&[]).is_empty());
    }

    #[test]
    fn solo_se_vuelve_sin_elevar_si_nada_lo_volveria_a_elevar() {
        assert_eq!(unelevated_restart_blocker(true, false, false), None);
        assert!(unelevated_restart_blocker(false, false, false)
            .is_some_and(|reason| reason.contains("ya se ejecuta sin")));
        assert!(unelevated_restart_blocker(true, true, false)
            .is_some_and(|reason| reason.contains("Iniciar siempre")));
        assert!(unelevated_restart_blocker(true, false, true)
            .is_some_and(|reason| reason.contains("marca")));
    }

    #[cfg(not(windows))]
    #[test]
    fn fuera_de_windows_la_integracion_se_declara_no_disponible() {
        let integration = status();
        assert!(!integration.supported);
        assert!(!integration.context_menu_registered);
        assert!(!integration.protocol_registered);
        assert!(!integration.app_path_registered);
        assert!(!integration.nsudo_available);
        assert_eq!(integration.nsudo_path, None);
        assert!(!integration.modern_default_terminal_supported);
        assert!(integration.note.contains("únicamente en Windows"));
    }

    #[cfg(not(windows))]
    #[test]
    fn fuera_de_windows_no_intenta_escribir_el_registro() {
        let error = set_enabled(true).expect_err("Linux no debe registrar integración Windows");
        assert!(error.contains("solo existe en Windows"));
    }
}
