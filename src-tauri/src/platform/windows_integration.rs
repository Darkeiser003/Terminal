//! Integración de WTerminal con Windows, siempre por usuario (HKCU): el estado
//! que ve Ajustes, cada interruptor y lo que se hace al arrancar y al
//! desinstalar. Los menús y App Paths están en `explorer_menus`; las
//! extensiones, en `script_associations`; el buscador y lo de fábrica, en
//! `windows_shell_extras`; la terminal predeterminada, en `default_terminal`.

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
    /// Abrir aquí como administrador, el buscador, las extensiones y la
    /// terminal predeterminada (`platform/windows_shell_extras.rs`).
    pub extras: super::windows_shell_extras::ShellExtrasStatus,
}

/// Donde Windows guarda, por usuario, la compatibilidad de cada ejecutable.
#[cfg(windows)]
const LAYERS_KEY: &str = r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";
const RUN_AS_ADMIN: &str = "RUNASADMIN";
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
pub fn status() -> WindowsIntegrationStatus {
    use super::explorer_menus::Menus;
    let nsudo_path = super::nsudo_path();
    let hive = super::registry_hive::Hive::system();
    let menus = Menus::of_this_copy(&hive).ok();
    WindowsIntegrationStatus {
        supported: true,
        context_menu_registered: menus.as_ref().is_some_and(|menus| menus.verbs_registered()),
        protocol_registered: menus
            .as_ref()
            .is_some_and(|menus| menus.protocol_registered()),
        app_path_registered: menus
            .as_ref()
            .is_some_and(|menus| menus.app_path_registered()),
        nsudo_available: nsudo_path.is_some(),
        nsudo_path,
        elevated: super::is_process_elevated(),
        nsudo_launcher: crate::environments::current_nsudo_launcher()
            .as_str()
            .to_string(),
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
        elevated: false,
        nsudo_launcher: "direct".into(),
        gsudo_path: None,
        windows_sudo: "missing".into(),
        run_as_admin_flag: false,
        extras: super::windows_shell_extras::status(),
    }
}

/// Lo que quiere el usuario de los menús, App Paths y `wterminal://`. Como el
/// PATH: se activan solos la primera vez; si se apagan (Ajustes o la casilla del
/// instalador) se apunta y ya no vuelven solos. Desinstalar lo olvida.
#[cfg(windows)]
const AUTO_ENABLE: &str = "AutoEnable";

/// Las pruebas (E2E y el smoke de la build) nunca registran su ejecutable
/// temporal en el perfil real del usuario.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn automated() -> bool {
    std::env::var("LTERMINAL_E2E_TESTING").as_deref() == Ok("1")
        || std::env::var("LTERMINAL_E2E_DISABLE_PATH_AUTO").as_deref() == Ok("1")
}

/// Se activa sola si nadie la ha apagado y no hay nada registrado: si ya está
/// (también si es de otra copia, como un portable), se deja como está.
pub fn should_auto_enable(preference: Option<bool>, registered: bool, automated: bool) -> bool {
    !automated && preference != Some(false) && !registered
}

/// Al arrancar: los menús, App Paths, `wterminal://`, el buscador y las
/// extensiones se registran solos salvo que el usuario los haya apagado, y lo
/// registrado se pone al día.
#[cfg(windows)]
pub fn ensure_default_enabled() -> Result<(), String> {
    use super::explorer_menus::Menus;
    use super::registry_hive::{Hive, STATE};
    if automated() {
        return Ok(());
    }
    let hive = Hive::system();
    let preference = hive
        .user_number(STATE, AUTO_ENABLE)
        .map(|enabled| enabled != 0);
    super::windows_shell_extras::ensure_defaults(preference == Some(false))?;
    let menus = Menus::of_this_copy(&hive)?;
    let registered =
        menus.verbs_registered() || menus.protocol_registered() || menus.app_path_registered();
    if should_auto_enable(preference, registered, false) {
        set_menus(true)?;
        log_info!("Menús «Abrir WTerminal aquí», App Paths y wterminal:// activados de fábrica");
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn ensure_default_enabled() -> Result<(), String> {
    Ok(())
}

/// Los menús del Explorador, App Paths y `wterminal://`, y lo que quiere el
/// usuario de ellos.
#[cfg(windows)]
fn set_menus(enabled: bool) -> Result<(), String> {
    use super::explorer_menus::{Menus, Part};
    use super::registry_hive::{Hive, STATE};
    use super::script_associations::notify_association_change;
    let hive = Hive::system();
    if !automated() {
        hive.put_number(STATE, AUTO_ENABLE, u32::from(enabled))?;
    }
    Menus::of_this_copy(&hive)?.set(Part::Menus, enabled)?;
    notify_association_change();
    Ok(())
}

#[cfg(windows)]
pub fn set_enabled(enabled: bool) -> Result<WindowsIntegrationStatus, String> {
    set_menus(enabled)?;
    Ok(status())
}

#[cfg(not(windows))]
pub fn set_enabled(_enabled: bool) -> Result<WindowsIntegrationStatus, String> {
    Err("La integración con el Registro solo existe en Windows".into())
}

/// Desinstalación: quita todo lo que registró esta copia y lo de las que ya no
/// existen; lo de otra que sigue existiendo se queda.
#[cfg(windows)]
pub fn uninstall_cleanup() -> Result<(), String> {
    use super::{explorer_menus::Menus, script_associations as scripts, windows_shell_extras};
    let hive = super::registry_hive::Hive::system();
    let menus = Menus::of_this_copy(&hive)?;
    windows_shell_extras::remove(&menus, &scripts::Scripts::of_this_copy(&hive)?);
    windows_shell_extras::remove_shortcut(&menus.exe);
    scripts::notify_association_change();
    Ok(())
}

/// La primera vez busca en el PATH los programas de todas las extensiones y
/// puede tardar medio segundo: Ajustes no lo espera para enseñarse.
#[tauri::command(async)]
pub fn windows_integration_status() -> WindowsIntegrationStatus {
    // Solo E2E, hasta 5 s: comprueba que Ajustes se puede usar mientras tanto.
    let delay = crate::commands::e2e_delay_ms(
        std::env::var("LTERMINAL_E2E_TESTING").as_deref() == Ok("1"),
        std::env::var("LTERMINAL_E2E_INTEGRATION_DELAY_MS")
            .ok()
            .as_deref(),
    );
    std::thread::sleep(std::time::Duration::from_millis(delay));
    status()
}

/// «Restablecer › Integración con Windows»: los menús, las extensiones y la
/// terminal predeterminada de este usuario, como la primera vez.
#[tauri::command(async)]
pub fn windows_integration_reset() -> Result<WindowsIntegrationStatus, String> {
    #[cfg(windows)]
    if !automated() {
        use super::registry_hive::{Hive, STATE};
        uninstall_cleanup()?;
        let hive = Hive::system();
        for name in [AUTO_ENABLE, super::windows_shell_extras::DEFAULTS] {
            hive.delete_value(STATE, name);
        }
        ensure_default_enabled()?;
        super::default_terminal::enable_by_default()?;
        log_info!("Integración con Windows restablecida a la de fábrica");
    }
    Ok(status())
}

/// Enciende o apaga un elemento de la integración: `menus`, `any-file`,
/// `admin-menu`, `search`, los de la terminal predeterminada, `assoc.<ext>.<run|open|default>`
/// o `assoc-group.<grupo>.<run|open|default>`. Es lo mismo que
/// `wterminal integration set <elemento> on|off`.
#[cfg(windows)]
pub fn set_item(item: &str, enabled: bool) -> Result<WindowsIntegrationStatus, String> {
    use super::explorer_menus::{Menus, Part};
    use super::script_associations as scripts;
    let hive = super::registry_hive::Hive::system();
    match item {
        "menus" => return set_enabled(enabled),
        "any-file" => {
            Menus::of_this_copy(&hive)?.set(Part::AnyFile, enabled)?;
            // Menos en los que ya tienen «Ejecutar en WTerminal».
            scripts::Scripts::of_this_copy(&hive)?.refresh_file_verb();
            scripts::notify_association_change();
        }
        "admin-menu" => {
            Menus::of_this_copy(&hive)?.set(Part::Admin, enabled)?;
        }
        "search" => {
            super::windows_shell_extras::set_search(&Menus::of_this_copy(&hive)?, enabled)?;
        }
        // La terminal predeterminada de Windows (traspaso de consolas).
        "default-terminal" => {
            super::default_terminal::set_enabled(enabled)?;
        }
        "default-terminal-admin" => {
            super::default_terminal::set_admin(enabled)?;
        }
        other => scripts::set_association_item(other, enabled).unwrap_or_else(|| {
            Err(format!(
                "Elemento desconocido: «{other}». Usa menus, any-file, admin-menu, search, default-terminal, default-terminal-admin, assoc.<ext>.<run|open|default> o assoc-group.<grupo>.<run|open|default> (grupos: {}).",
                scripts::group_ids().collect::<Vec<_>>().join(", ")
            ))
        })?,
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

/// Abre una página de la Configuración de Windows.
fn open_windows_settings(page: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        crate::process::hidden_command("explorer.exe")
            .arg(page)
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = page;
        Err("Solo disponible en Windows".into())
    }
}

/// `windows:defaultTerminalSettings`: abre el ajuste de Windows de la
/// terminal predeterminada (Sistema › Para programadores › Terminal).
#[tauri::command(async)]
pub fn windows_default_terminal_settings() -> Result<(), String> {
    open_windows_settings("ms-settings:developers")
}

/// `windows:defaultAppsSettings`: la página de WTerminal en Aplicaciones
/// predeterminadas, donde Windows deja elegirla para cada extensión.
#[tauri::command(async)]
pub fn windows_default_apps_settings() -> Result<(), String> {
    open_windows_settings(&format!(
        "ms-settings:defaultapps?registeredAppUser={}",
        super::script_associations::APP_NAME
    ))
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
    }

    #[cfg(not(windows))]
    #[test]
    fn fuera_de_windows_no_intenta_escribir_el_registro() {
        let error = set_enabled(true).expect_err("Linux no debe registrar integración Windows");
        assert!(error.contains("solo existe en Windows"));
    }
}
