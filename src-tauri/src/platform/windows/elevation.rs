//! Token efectivo de WTerminal y elevación bajo demanda.
//!
//! Cuando hace falta ser administrador WTerminal se relanza con UAC:
//! «Reiniciar como administrador» en Ajustes, al arrancar si el usuario eligió
//! «Iniciar siempre como administrador», o Windows lo eleva si el usuario puso
//! la marca RUNASADMIN desde Ajustes. Para volver atrás, `run_unelevated` le
//! pide al Explorador, que no está elevado, que abra la copia nueva. NSudo, que
//! exige un proceso padre elevado (sin él termina con -1), se abre a través de
//! gsudo o del sudo de Windows en modo «en línea» si están disponibles: piden el
//! UAC y la shell elevada queda dentro de la misma pestaña, sin elevar el resto
//! de la app.

use std::path::{Path, PathBuf};

#[link(name = "shell32")]
extern "system" {
    fn IsUserAnAdmin() -> i32;
    fn ShellExecuteW(
        hwnd: *mut core::ffi::c_void,
        operation: *const u16,
        file: *const u16,
        parameters: *const u16,
        directory: *const u16,
        show: i32,
    ) -> isize;
}

/// Devuelve si el proceso actual tiene un token administrativo efectivo.
pub fn is_process_elevated() -> bool {
    // IsUserAnAdmin consulta el token efectivo: para un administrador sujeto
    // a UAC devuelve falso hasta que Windows inicia la aplicación elevada.
    unsafe { IsUserAnAdmin() != 0 }
}

/// Modo del sudo integrado de Windows 11 (`HKLM\SOFTWARE\Microsoft\Windows\
/// CurrentVersion\Sudo`, valor `Enabled`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowsSudo {
    /// No existe `sudo.exe` (Windows anterior a 24H2).
    Missing,
    Disabled,
    /// «En una ventana nueva»: abre otra consola, no sirve para una pestaña.
    NewWindow,
    /// «Con la entrada deshabilitada»: no sirve para una shell interactiva.
    InputDisabled,
    /// «En línea»: el proceso elevado usa la misma consola.
    Inline,
}

impl WindowsSudo {
    pub fn from_registry(value: Option<u32>, executable_present: bool) -> WindowsSudo {
        if !executable_present {
            return WindowsSudo::Missing;
        }
        match value {
            Some(1) => WindowsSudo::NewWindow,
            Some(2) => WindowsSudo::InputDisabled,
            Some(3) => WindowsSudo::Inline,
            _ => WindowsSudo::Disabled,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            WindowsSudo::Missing => "missing",
            WindowsSudo::Disabled => "disabled",
            WindowsSudo::NewWindow => "new-window",
            WindowsSudo::InputDisabled => "input-disabled",
            WindowsSudo::Inline => "inline",
        }
    }
}

pub fn windows_sudo_path() -> PathBuf {
    let root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join("System32").join("sudo.exe")
}

pub fn windows_sudo() -> WindowsSudo {
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
    let value = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Sudo")
        .and_then(|key| key.get_value::<u32, _>("Enabled"))
        .ok();
    WindowsSudo::from_registry(value, windows_sudo_path().is_file())
}

/// gsudo, en el PATH o, si no, donde lo deja su instalación
/// (`gsudo_known_location`, desde `path_env::which`).
pub fn gsudo_path() -> Option<PathBuf> {
    crate::path_env::which("gsudo")
}

/// gsudo instalado pero fuera del PATH de este proceso: lo usa
/// `path_env::which`, así que lo ven igual el aviso, las acciones de
/// administrador, el panel de dependencias y NSudo.
pub fn gsudo_known_location() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let mut programs: Vec<PathBuf> = crate::process::extra_environment()
        .into_iter()
        .filter(|(key, _)| key == "WTERMINAL_PROGRAMS")
        .map(|(_, value)| PathBuf::from(value))
        .collect();
    programs.extend(var("WTERMINAL_PROGRAMS"));
    let roots = GsudoRoots {
        programs,
        program_files: var("ProgramFiles"),
        program_files_x86: var("ProgramFiles(x86)"),
        local_app_data: var("LOCALAPPDATA"),
        user_profile: var("USERPROFILE"),
        program_data: var("ProgramData"),
    };
    gsudo_candidates(&roots)
        .into_iter()
        .find(|path| path.is_file())
        .or_else(|| gsudo_in_version_folder(&roots))
}

/// Sin la unión `Current` (repararlo con `winget install --force` no la
/// rehace, 11-12), el `gsudo.exe` de la versión más alta de su carpeta.
fn gsudo_in_version_folder(roots: &GsudoRoots) -> Option<PathBuf> {
    let mut bases: Vec<PathBuf> = roots
        .programs
        .iter()
        .map(|programs| programs.join("gerardog.gsudo"))
        .collect();
    for base in [&roots.program_files, &roots.program_files_x86]
        .into_iter()
        .flatten()
    {
        bases.push(base.join("gsudo"));
    }
    let version = |name: &str| -> Option<Vec<u64>> {
        name.split('.').map(|part| part.parse().ok()).collect()
    };
    bases
        .iter()
        .filter_map(|base| std::fs::read_dir(base).ok())
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let key = version(&entry.file_name().to_string_lossy())?;
            let exe = entry.path().join("gsudo.exe");
            exe.is_file().then_some((key, exe))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, exe)| exe)
}

/// Las carpetas de las que sale gsudo según cómo se instaló.
struct GsudoRoots {
    /// La carpeta de programas de WTerminal (`WTERMINAL_PROGRAMS`).
    programs: Vec<PathBuf>,
    program_files: Option<PathBuf>,
    program_files_x86: Option<PathBuf>,
    local_app_data: Option<PathBuf>,
    user_profile: Option<PathBuf>,
    program_data: Option<PathBuf>,
}

/// Dónde deja gsudo cada forma de instalarlo, por si su carpeta no está en el
/// PATH de este proceso (11-12, Christian: WTerminal le ofrecía instalar gsudo,
/// lo instalaba y se lo seguía ofreciendo). El MSI de WinGet lo deja en
/// `<destino>\Current` (la carpeta propia de WTerminal o `Program Files`) y
/// apunta esa carpeta en el PATH de la máquina, que no llega a lo que ya estaba
/// abierto ni a lo que se abre desde ahí; las versiones 1.x usaban
/// `Program Files (x86)\gsudo`; Scoop, Chocolatey y los portables de WinGet
/// dejan su atajo en su carpeta de atajos.
fn gsudo_candidates(roots: &GsudoRoots) -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = roots
        .programs
        .iter()
        .map(|programs| programs.join("gerardog.gsudo").join("Current"))
        .collect();
    for base in [&roots.program_files, &roots.program_files_x86]
        .into_iter()
        .flatten()
    {
        candidates.push(base.join("gsudo").join("Current"));
        candidates.push(base.join("gsudo"));
    }
    if let Some(local) = &roots.local_app_data {
        candidates.push(local.join("Microsoft").join("WinGet").join("Links"));
    }
    if let Some(profile) = &roots.user_profile {
        candidates.push(profile.join("scoop").join("shims"));
    }
    if let Some(data) = &roots.program_data {
        candidates.push(data.join("chocolatey").join("bin"));
    }
    candidates
        .into_iter()
        .map(|dir| dir.join("gsudo.exe"))
        .collect()
}

/// Un argumento de línea de órdenes de Windows con las reglas de
/// `CommandLineToArgvW`: comillas si hace falta, y las barras invertidas que
/// preceden a una comilla (o al cierre) se duplican.
pub fn quote_windows_arg(argument: &str) -> String {
    if !argument.is_empty() && !argument.contains([' ', '\t', '"']) {
        return argument.to_string();
    }
    let mut quoted = String::from('"');
    let mut backslashes = 0usize;
    for character in argument.chars() {
        match character {
            '\\' => backslashes += 1,
            '"' => {
                quoted.push_str(&"\\".repeat(backslashes * 2 + 1));
                quoted.push('"');
                backslashes = 0;
            }
            other => {
                quoted.push_str(&"\\".repeat(backslashes));
                quoted.push(other);
                backslashes = 0;
            }
        }
    }
    quoted.push_str(&"\\".repeat(backslashes * 2));
    quoted.push('"');
    quoted
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// Como [`run_elevated`], pero espera a que termine y devuelve su código: lo
/// usa lo que tiene que saber el resultado (las consolas de administrador de
/// la terminal predeterminada escriben en HKLM desde una copia elevada).
pub fn run_elevated_wait(executable: &Path, arguments: &[String]) -> Result<i32, String> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    let operation = wide("runas");
    let file = wide(&executable.to_string_lossy());
    let parameters = wide(&join_arguments(arguments));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: PCWSTR(operation.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(parameters.as_ptr()),
        nShow: 0,
        ..Default::default()
    };
    // SAFETY: cadenas terminadas en cero que viven durante la llamada; el
    // proceso devuelto se espera y se cierra aquí.
    unsafe {
        ShellExecuteExW(&mut info)
            .map_err(|_| "Se canceló el aviso de permisos de administrador.".to_string())?;
        if info.hProcess.is_invalid() {
            return Err("Windows no devolvió el proceso de administrador.".to_string());
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 1u32;
        let _ = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        Ok(code as i32)
    }
}

/// Lanza `executable` con UAC («runas»). Vuelve en cuanto Windows lo arranca
/// o el usuario cancela el aviso; un error en ese caso deja todo como estaba.
pub fn run_elevated(
    executable: &Path,
    arguments: &[String],
    directory: &Path,
) -> Result<(), String> {
    let operation = wide("runas");
    let file = wide(&executable.to_string_lossy());
    let parameters = wide(&join_arguments(arguments));
    let directory = wide(&directory.to_string_lossy());
    // SW_SHOWNORMAL. Un resultado mayor que 32 es éxito; 5 (acceso denegado)
    // es lo que devuelve Windows cuando el usuario rechaza el UAC.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            file.as_ptr(),
            parameters.as_ptr(),
            directory.as_ptr(),
            1,
        )
    };
    match result {
        code if code > 32 => Ok(()),
        5 => Err("Se canceló el aviso de permisos de administrador.".to_string()),
        code => Err(format!(
            "Windows no pudo iniciar el proceso como administrador (código {code})."
        )),
    }
}

/// Los argumentos de una orden, cada uno citado como lo lee
/// `CommandLineToArgvW`.
fn join_arguments(arguments: &[String]) -> String {
    arguments
        .iter()
        .map(|argument| quote_windows_arg(argument))
        .collect::<Vec<_>>()
        .join(" ")
}

/// COM en este hilo, hasta que se suelta.
struct Com;

impl Com {
    fn start() -> windows_core::Result<Com> {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
        // SAFETY: cada inicio correcto se cierra en Drop, en el mismo hilo.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        Ok(Com)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: cierra el inicio de [`Com::start`].
        unsafe { windows::Win32::System::Com::CoUninitialize() };
    }
}

/// La automatización de la shell, dentro del Explorador que lleva el escritorio.
fn desktop_shell() -> windows_core::Result<windows::Win32::UI::Shell::IShellDispatch2> {
    use windows::Win32::System::Com::{
        CoCreateInstance, IDispatch, IServiceProvider, CLSCTX_LOCAL_SERVER,
    };
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Shell::{
        IShellBrowser, IShellFolderViewDual, IShellWindows, SID_STopLevelBrowser, ShellWindows,
        CSIDL_DESKTOP, SVGIO_BACKGROUND, SWC_DESKTOP, SWFO_NEEDDISPATCH,
    };
    use windows_core::Interface;
    // SAFETY: COM iniciado en este hilo; los punteros viven en cada llamada.
    unsafe {
        let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
        let mut window = 0;
        let desktop = windows.FindWindowSW(
            &VARIANT::from(CSIDL_DESKTOP as i32),
            &VARIANT::default(),
            SWC_DESKTOP,
            &mut window,
            SWFO_NEEDDISPATCH,
        )?;
        let browser: IShellBrowser = desktop
            .cast::<IServiceProvider>()?
            .QueryService(&SID_STopLevelBrowser)?;
        let background: IDispatch = browser
            .QueryActiveShellView()?
            .GetItemObject(SVGIO_BACKGROUND)?;
        background
            .cast::<IShellFolderViewDual>()?
            .Application()?
            .cast()
    }
}

/// Si el Explorador del escritorio es administrador; nada si no hay escritorio.
fn desktop_elevated() -> Option<bool> {
    use windows::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};
    let mut process_id = 0u32;
    // SAFETY: ventana del sistema y variable propia.
    unsafe { GetWindowThreadProcessId(GetShellWindow(), Some(&mut process_id)) };
    super::handoff_server::process_elevated(process_id)
}

/// Abre `executable` SIN elevar aunque quien llama sea administrador. Un
/// proceso elevado no puede soltar sus permisos y todo lo que lanza los hereda:
/// se le pide al Explorador del escritorio, que no lo está, con la
/// automatización de la shell (`IShellDispatch2::ShellExecute`). Si el Explorador
/// también es administrador no hay sesión normal a la que volver.
pub fn run_unelevated(
    executable: &Path,
    arguments: &[String],
    directory: &Path,
) -> Result<(), String> {
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows_core::BSTR;
    // El Explorador no avisa a quien se lo pide de que falta el archivo.
    if !executable.is_file() {
        return Err(format!("No existe {}.", executable.display()));
    }
    match desktop_elevated() {
        None => {
            return Err(
                "No hay escritorio del Explorador que abra WTerminal con permisos normales."
                    .to_string(),
            )
        }
        Some(true) => return Err("El Explorador también se ejecuta como administrador: en esta sesión no hay permisos normales a los que volver.".to_string()),
        Some(false) => {}
    }
    let ask = || -> windows_core::Result<()> {
        let _com = Com::start()?;
        let text = |text: &str| VARIANT::from(BSTR::from(text));
        // SAFETY: COM iniciado en este hilo; los valores viven en la llamada.
        unsafe {
            desktop_shell()?.ShellExecute(
                &BSTR::from(executable.to_string_lossy().as_ref()),
                &text(&join_arguments(arguments)),
                &text(&directory.to_string_lossy()),
                &text("open"),
                &VARIANT::from(SW_SHOWNORMAL.0),
            )
        }
    };
    ask().map_err(|error| format!("El Explorador no pudo abrir WTerminal: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_modo_de_sudo_sale_del_registro_y_de_que_exista_sudo_exe() {
        assert_eq!(
            WindowsSudo::from_registry(Some(3), false),
            WindowsSudo::Missing
        );
        assert_eq!(
            WindowsSudo::from_registry(None, true),
            WindowsSudo::Disabled
        );
        assert_eq!(
            WindowsSudo::from_registry(Some(0), true),
            WindowsSudo::Disabled
        );
        assert_eq!(
            WindowsSudo::from_registry(Some(1), true),
            WindowsSudo::NewWindow
        );
        assert_eq!(
            WindowsSudo::from_registry(Some(2), true),
            WindowsSudo::InputDisabled
        );
        assert_eq!(
            WindowsSudo::from_registry(Some(3), true),
            WindowsSudo::Inline
        );
    }

    #[test]
    fn los_argumentos_se_citan_como_los_lee_windows() {
        assert_eq!(
            quote_windows_arg("--elevated-relaunch"),
            "--elevated-relaunch"
        );
        assert_eq!(quote_windows_arg(""), "\"\"");
        assert_eq!(
            quote_windows_arg(r"C:\Program Files\x"),
            r#""C:\Program Files\x""#
        );
        assert_eq!(quote_windows_arg(r#"di "hola""#), r#""di \"hola\"""#);
        assert_eq!(
            quote_windows_arg(r"C:\con espacio\"),
            r#""C:\con espacio\\""#
        );
    }

    #[test]
    fn cada_argumento_de_una_orden_se_cita_aparte() {
        assert_eq!(
            join_arguments(&["--open-path".to_string(), r"C:\x y".to_string()]),
            r#"--open-path "C:\x y""#
        );
        assert_eq!(join_arguments(&[]), "");
    }

    #[test]
    fn sin_elevar_un_ejecutable_que_no_existe_da_error_y_no_abre_nada() {
        let missing = std::env::temp_dir().join("wterminal-no-existe-7f3a.exe");
        let error = run_unelevated(&missing, &[], &std::env::temp_dir())
            .expect_err("no puede abrir un ejecutable que no existe");
        assert!(error.contains("wterminal-no-existe-7f3a.exe"), "{error}");
    }

    #[test]
    fn el_explorador_abre_sin_elevar_con_sus_argumentos_y_su_carpeta() {
        // Sin escritorio (un servicio, la CI) o con un Explorador elevado no hay
        // a quién pedírselo: el error lo dice.
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join("carpeta con ñ");
        std::fs::create_dir(&place).unwrap();
        let system = std::env::var("SystemRoot").unwrap();
        let shell = Path::new(&system).join(r"System32\cmd.exe");
        let result = run_unelevated(
            &shell,
            &[
                "/d".into(),
                "/c".into(),
                "whoami /groups > permisos.txt & ren permisos.txt listo.txt".into(),
            ],
            &place,
        );
        if desktop_elevated() != Some(false) {
            assert!(result.unwrap_err().contains("Explorador"));
            return;
        }
        result.unwrap();
        let report = place.join("listo.txt");
        let started = std::time::Instant::now();
        while !report.is_file() {
            assert!(
                started.elapsed() < std::time::Duration::from_secs(20),
                "el Explorador no abrió el programa en su carpeta"
            );
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        // S-1-16-12288 es el nivel de integridad alto, el de administrador.
        let groups = String::from_utf8_lossy(&std::fs::read(&report).unwrap()).into_owned();
        assert!(groups.contains("S-1-16-"), "{groups}");
        assert!(!groups.contains("S-1-16-12288"), "{groups}");
    }

    #[test]
    fn gsudo_fuera_del_path_se_busca_donde_lo_deja_cada_instalacion() {
        let roots = GsudoRoots {
            programs: vec![PathBuf::from(r"D:\entornos\programas")],
            program_files: Some(PathBuf::from(r"C:\Program Files")),
            program_files_x86: Some(PathBuf::from(r"C:\Program Files (x86)")),
            local_app_data: Some(PathBuf::from(r"C:\Users\u\AppData\Local")),
            user_profile: Some(PathBuf::from(r"C:\Users\u")),
            program_data: Some(PathBuf::from(r"C:\ProgramData")),
        };
        let candidates = gsudo_candidates(&roots);
        for expected in [
            r"D:\entornos\programas\gerardog.gsudo\Current\gsudo.exe",
            r"C:\Program Files\gsudo\Current\gsudo.exe",
            r"C:\Program Files (x86)\gsudo\gsudo.exe",
            r"C:\Users\u\AppData\Local\Microsoft\WinGet\Links\gsudo.exe",
            r"C:\Users\u\scoop\shims\gsudo.exe",
            r"C:\ProgramData\chocolatey\bin\gsudo.exe",
        ] {
            assert!(
                candidates.contains(&PathBuf::from(expected)),
                "falta {expected} en {candidates:?}"
            );
        }
        // La carpeta propia va primero: es donde la instala WTerminal.
        assert_eq!(
            candidates[0],
            PathBuf::from(r"D:\entornos\programas\gerardog.gsudo\Current\gsudo.exe")
        );
    }

    #[test]
    fn sin_la_union_current_vale_la_version_mas_alta_de_su_carpeta() {
        let dir = tempfile::tempdir().unwrap();
        let programs = dir.path().join("programas");
        for version in ["2.5.0", "2.6.1", "2.10.0"] {
            let folder = programs.join("gerardog.gsudo").join(version);
            std::fs::create_dir_all(&folder).unwrap();
            if version != "2.10.0" {
                std::fs::write(folder.join("gsudo.exe"), b"").unwrap();
            }
        }
        // Una carpeta que no es una versión no cuenta.
        std::fs::create_dir_all(programs.join("gerardog.gsudo").join("viejo")).unwrap();
        std::fs::write(
            programs
                .join("gerardog.gsudo")
                .join("viejo")
                .join("gsudo.exe"),
            b"",
        )
        .unwrap();
        let roots = GsudoRoots {
            programs: vec![programs.clone()],
            program_files: None,
            program_files_x86: None,
            local_app_data: None,
            user_profile: None,
            program_data: None,
        };
        // 2.10.0 no tiene gsudo.exe: gana 2.6.1, comparando por número.
        assert_eq!(
            gsudo_in_version_folder(&roots),
            Some(
                programs
                    .join("gerardog.gsudo")
                    .join("2.6.1")
                    .join("gsudo.exe")
            )
        );
    }
}
