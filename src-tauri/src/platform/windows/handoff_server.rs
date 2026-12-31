//! El servidor de traspaso de consolas (15-12): WTerminal como terminal
//! predeterminada de Windows.
//!
//! Cuando un programa de consola arranca sin terminal, conhost se lo pasa a
//! OpenConsole (`DelegationConsole`), y este crea por COM el
//! `DelegationTerminal` y le llama a `ITerminalHandoff3::EstablishPtyHandoff`.
//! Ese servidor es `wterminal.exe handoff-server` (COM añade `-Embedding`):
//! crea las dos tuberías VT, le pasa la consola a WTerminal con
//! `wterminal adopt --start` (con `signal` y `reference` heredados) y se las
//! devuelve a OpenConsole. Si el programa es una shell, escribe el banner en su
//! consola antes de que empiece (`handoff_banner`). No se queda en medio: en
//! cuanto COM suelta el objeto, el proceso termina.
//!
//! - Programas lanzados ocultos (`SW_HIDE`) no se traspasan.
//! - Una consola elevada solo va a una WTerminal elevada: COM arranca el
//!   servidor con el nivel de quien lo pide (registrado en HKLM para los
//!   elevados, `default_terminal`), y todo lo que lanza lo hereda; el
//!   `adopt` elevado habla con la tubería `.admin` o abre una WTerminal
//!   elevada sin otro UAC. Si los niveles no coinciden, no se traspasa.
//! - Si algo falla se devuelve un error y Windows sigue con su consola.
//!
//! Las interfaces son las de microsoft/terminal (src/host/proxy, MIT); su
//! proxy COM es `WTerminalHandoffProxy.dll` (`src-tauri/handoff/`).

// Los nombres y la firma de la interfaz COM son los de Microsoft
// (`EstablishPtyHandoff`, con sus ocho argumentos).
#![allow(non_snake_case, clippy::too_many_arguments)]

use std::ffi::c_void;
use std::os::windows::io::IntoRawHandle;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use crate::platform::handoff_banner;

use windows::Win32::Foundation::{
    CloseHandle, DuplicateHandle, CLASS_E_NOAGGREGATION, DUPLICATE_SAME_ACCESS,
    ERROR_PIPE_CONNECTED, E_FAIL, E_POINTER, HANDLE, S_OK,
};
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::Com::{
    CoInitializeEx, CoRegisterClassObject, CoRevokeClassObject, CoUninitialize, IClassFactory,
    IClassFactory_Impl, CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED, REGCLS_SINGLEUSE,
};
use windows::Win32::System::Pipes::ConnectNamedPipe;
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessId, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, STARTF_USESHOWWINDOW,
};
use windows_core::{
    implement, interface, IUnknown, IUnknown_Vtbl, Interface, Ref, BOOL, GUID, HRESULT, PWSTR,
};

/// CLSID del servidor (`default_terminal::SERVER_CLSID` en texto).
pub const SERVER_CLSID: GUID = GUID::from_u128(0xFB6CF8B7_76B0_4848_84AC_E1F9FA8EF834);

/// Lo más largo que acepta WTerminal como título.
const MAX_TITLE: usize = 120;
/// Lo que espera OpenConsole (y el programa) a que WTerminal abra la consola.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

/// `TERMINAL_STARTUP_INFO` de ITerminalHandoff.idl. Los BSTR son de quien
/// llama: se leen, no se liberan.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TerminalStartupInfo {
    pub title: *const u16,
    pub icon_path: *const u16,
    pub icon_index: i32,
    pub x: u32,
    pub y: u32,
    pub x_size: u32,
    pub y_size: u32,
    pub x_count_chars: u32,
    pub y_count_chars: u32,
    pub fill_attribute: u32,
    pub flags: u32,
    pub show_window: u16,
}

#[interface("6F23DA90-15C5-4203-9DB0-64E73F1B1B00")]
pub unsafe trait ITerminalHandoff3: IUnknown {
    fn EstablishPtyHandoff(
        &self,
        input: *mut HANDLE,
        output: *mut HANDLE,
        signal: HANDLE,
        reference: HANDLE,
        server: HANDLE,
        client: HANDLE,
        startup: *const TerminalStartupInfo,
    ) -> HRESULT;
}

struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_invalid() && !self.0 .0.is_null() {
            // SAFETY: handle propio, se cierra una vez.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// Si el proceso `pid` está elevado; `None` si no se puede saber.
pub fn process_elevated(pid: u32) -> Option<bool> {
    // SAFETY: handles propios, cerrados por `Owned`; búfer del tamaño pedido.
    unsafe {
        let process = Owned(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
        let mut token = HANDLE::default();
        OpenProcessToken(process.0, TOKEN_QUERY, &mut token).ok()?;
        let token = Owned(token);
        let mut elevation = TOKEN_ELEVATION::default();
        let mut size = 0u32;
        GetTokenInformation(
            token.0,
            TokenElevation,
            Some((&mut elevation as *mut TOKEN_ELEVATION).cast()),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        )
        .ok()?;
        Some(elevation.TokenIsElevated != 0)
    }
}

/// Texto de un BSTR (o cadena terminada en cero) sin liberarlo.
unsafe fn read_wide(pointer: *const u16) -> Option<String> {
    if pointer.is_null() {
        return None;
    }
    let mut length = 0usize;
    while length < 32_768 && *pointer.add(length) != 0 {
        length += 1;
    }
    Some(String::from_utf16_lossy(std::slice::from_raw_parts(
        pointer, length,
    )))
}

fn process_name(process: HANDLE) -> Option<String> {
    let mut buffer = vec![0u16; 1024];
    let mut size = buffer.len() as u32;
    // SAFETY: búfer propio con su tamaño.
    unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut size,
        )
        .ok()?;
    }
    let path = String::from_utf16_lossy(&buffer[..size as usize]);
    Path::new(&path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
}

/// El título de la pestaña: conhost manda la ruta entera del ejecutable; basta
/// su nombre. Puro, para probarlo.
pub fn tab_title(startup_title: Option<&str>, process_name: Option<&str>) -> String {
    let from_startup = startup_title
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .map(|title| {
            let path = Path::new(title);
            if path.is_absolute() && path.extension().is_some() {
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| title.to_string())
            } else {
                title.to_string()
            }
        });
    from_startup
        .or_else(|| process_name.map(str::to_string))
        .unwrap_or_else(|| "Consola".to_string())
        .chars()
        .take(MAX_TITLE)
        .collect()
}

/// Si un programa lanzado así se traspasa: los ocultos (`SW_HIDE` con
/// `STARTF_USESHOWWINDOW`) no. Puro, para probarlo.
pub fn should_hand_off(flags: u32, show_window: u16) -> bool {
    !(flags & STARTF_USESHOWWINDOW.0 != 0 && show_window == 0)
}

/// Copia heredable en este proceso: el `adopt --start` la recibe con el mismo
/// número.
unsafe fn inheritable(handle: HANDLE) -> Result<Owned, String> {
    if handle.is_invalid() || handle.0.is_null() {
        return Ok(Owned(HANDLE::default()));
    }
    let mut copy = HANDLE::default();
    DuplicateHandle(
        GetCurrentProcess(),
        handle,
        GetCurrentProcess(),
        &mut copy,
        0,
        true,
        DUPLICATE_SAME_ACCESS,
    )
    .map_err(|error| format!("DuplicateHandle: {error}"))?;
    Ok(Owned(copy))
}

fn connect(handle: usize) -> Result<(), String> {
    // SAFETY: handle de servidor de tubería válido mientras vive el traspaso.
    match unsafe { ConnectNamedPipe(HANDLE(handle as *mut c_void), None) } {
        Ok(()) => Ok(()),
        Err(error) if error.code() == ERROR_PIPE_CONNECTED.to_hresult() => Ok(()),
        Err(error) => Err(format!("ConnectNamedPipe: {error}")),
    }
}

/// Lo que se escribe en la consola en cuanto OpenConsole suelta el programa.
/// `serve` lo espera antes de terminar.
static GREETING: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

/// El banner, si el programa es una shell: se prepara mientras WTerminal abre la
/// pestaña.
fn prepare_banner(process: Option<&str>) -> Option<JoinHandle<handoff_banner::Banner>> {
    let label = handoff_banner::wanted(process)?;
    crate::system_info::prewarm_hardware_info();
    std::thread::Builder::new()
        .name("handoff-banner-data".into())
        .spawn(move || handoff_banner::Banner::prepare(label))
        .ok()
}

/// Lo escribe en cuanto OpenConsole suelta la shell, que es al volver de
/// `EstablishPtyHandoff`: el hilo ya está esperando a que se conecte.
fn greet_soon(client_pid: u32, banner: handoff_banner::Banner) {
    *GREETING.lock() = std::thread::Builder::new()
        .name("handoff-banner".into())
        .spawn(move || match banner.greet(client_pid) {
            Ok(remade) => log_info!(
                "Banner de una consola traspasada",
                serde_json::json!({ "clientPid": client_pid, "written": remade.is_some(), "remade": remade })
            ),
            Err(error) => log_warn!(
                "No se pudo escribir el banner en la consola traspasada",
                serde_json::json!({ "clientPid": client_pid, "error": error })
            ),
        })
        .ok();
}

/// Todo el traspaso. Devuelve las tuberías para OpenConsole (in, out).
unsafe fn hand_off(
    signal: HANDLE,
    reference: HANDLE,
    client: HANDLE,
    startup: Option<&TerminalStartupInfo>,
) -> Result<(HANDLE, HANDLE), String> {
    if let Some(info) = startup {
        if !should_hand_off(info.flags, info.show_window) {
            return Err("el programa se lanzó oculto".into());
        }
    }
    let client_pid = GetProcessId(client);
    let process = process_name(client);
    let banner = prepare_banner(process.as_deref());
    let client_elevated = process_elevated(client_pid)
        .ok_or_else(|| format!("no se pudo saber si el cliente {client_pid} está elevado"))?;
    let server_elevated = crate::platform::is_process_elevated();
    if client_elevated != server_elevated {
        return Err(format!(
            "el cliente {client_pid} {} elevado y el servidor {}: no se mezclan niveles",
            if client_elevated { "está" } else { "no está" },
            if server_elevated { "sí" } else { "no" }
        ));
    }
    let title = tab_title(
        startup.and_then(|info| read_wide(info.title)).as_deref(),
        process.as_deref(),
    );
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;

    // Las tuberías "in" y "out": de un solo uso, solo del usuario y locales.
    let pipes = crate::terminal::handoff::HandoffPipes::unique("srv");
    let control = crate::platform::control_pipe::create_handoff_pipe;
    let input = control(&pipes.input, true).map_err(|error| error.to_string())?;
    let output = control(&pipes.output, false).map_err(|error| error.to_string())?;

    // `adopt --start`: con WTerminal abierta le pasa la consola (y le copia
    // signal/reference); sin ninguna, abre la ventana con la consola como
    // única pestaña.
    let signal = inheritable(signal)?;
    let reference = inheritable(reference)?;
    let mut args: Vec<String> = vec![
        "adopt".into(),
        "--start".into(),
        "--input".into(),
        pipes.input.clone(),
        "--output".into(),
        pipes.output.clone(),
    ];
    if !signal.0 .0.is_null() {
        args.extend([
            "--signal".into(),
            format!("handle:{}", signal.0 .0 as usize),
        ]);
    }
    if !reference.0 .0.is_null() {
        args.extend([
            "--reference".into(),
            format!("handle:{}", reference.0 .0 as usize),
        ]);
    }
    if client_pid != 0 {
        args.extend(["--client-pid".into(), client_pid.to_string()]);
    }
    args.extend(["--title".into(), title.clone()]);
    let mut child = Command::new(&exe)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("no se pudo lanzar {}: {error}", exe.display()))?;
    // Ya las tiene el hijo.
    drop((signal, reference));

    // WTerminal abre sus extremos antes de contestar (o al crear su primera
    // pestaña, si arranca ahora).
    use std::os::windows::io::AsRawHandle;
    let (sender, receiver) = mpsc::channel();
    let (input_raw, output_raw) = (
        input.as_raw_handle() as usize,
        output.as_raw_handle() as usize,
    );
    let _ = std::thread::Builder::new()
        .name("handoff-connect".into())
        .spawn(move || {
            let _ = sender.send(connect(input_raw).and_then(|()| connect(output_raw)));
        });
    let started = Instant::now();
    let mut exited: Option<i32> = None;
    loop {
        match receiver.recv_timeout(Duration::from_millis(100)) {
            Ok(Ok(())) => break,
            Ok(Err(error)) => return Err(error),
            Err(_) => {}
        }
        if exited.is_none() {
            if let Ok(Some(status)) = child.try_wait() {
                exited = Some(status.code().unwrap_or(1));
            }
        }
        match exited {
            Some(code) if code != 0 => {
                return Err(format!(
                    "wterminal adopt --start terminó con el código {code}"
                ))
            }
            Some(_) if started.elapsed() > Duration::from_secs(5) => {
                return Err("WTerminal aceptó la consola, pero no abrió sus tuberías".into())
            }
            _ if started.elapsed() > CONNECT_TIMEOUT => {
                return Err("WTerminal no abrió la consola a tiempo".into())
            }
            _ => {}
        }
    }
    log_info!(
        "Consola traspasada a WTerminal",
        serde_json::json!({
            "title": title,
            "clientPid": client_pid,
            "elevated": server_elevated,
            "ms": started.elapsed().as_millis()
        })
    );
    if let Some(banner) = banner.and_then(|preparing| preparing.join().ok()) {
        greet_soon(client_pid, banner);
    }
    // Pasan a OpenConsole: COM los lleva al volver y el proceso termina
    // enseguida.
    Ok((
        HANDLE(input.into_raw_handle()),
        HANDLE(output.into_raw_handle()),
    ))
}

#[implement(ITerminalHandoff3)]
struct Handoff {
    released: mpsc::Sender<()>,
}

impl Drop for Handoff {
    fn drop(&mut self) {
        let _ = self.released.send(());
    }
}

impl ITerminalHandoff3_Impl for Handoff_Impl {
    unsafe fn EstablishPtyHandoff(
        &self,
        input: *mut HANDLE,
        output: *mut HANDLE,
        signal: HANDLE,
        reference: HANDLE,
        _server: HANDLE,
        client: HANDLE,
        startup: *const TerminalStartupInfo,
    ) -> HRESULT {
        if input.is_null() || output.is_null() {
            return E_POINTER;
        }
        match hand_off(signal, reference, client, startup.as_ref()) {
            Ok((read, write)) => {
                *input = read;
                *output = write;
                S_OK
            }
            Err(error) => {
                log_warn!(
                    "Consola no traspasada: sigue la de Windows",
                    serde_json::json!({ "reason": error })
                );
                E_FAIL
            }
        }
    }
}

#[implement(IClassFactory)]
struct Factory {
    released: mpsc::Sender<()>,
}

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<'_, IUnknown>,
        iid: *const GUID,
        object: *mut *mut c_void,
    ) -> windows_core::Result<()> {
        // SAFETY: COM pasa un puntero de salida válido.
        unsafe { *object = std::ptr::null_mut() };
        if !outer.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let handoff: IUnknown = Handoff {
            released: self.released.clone(),
        }
        .into();
        // SAFETY: `iid` y `object` vienen de COM.
        unsafe { handoff.query(iid, object).ok() }
    }

    fn LockServer(&self, _lock: BOOL) -> windows_core::Result<()> {
        Ok(())
    }
}

/// `wterminal.exe handoff-server -Embedding`: atiende un traspaso y termina.
pub fn serve() -> i32 {
    // SAFETY: inicio y cierre de COM en este hilo.
    if let Err(error) = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok() } {
        log_warn!(
            "El servidor de traspaso no pudo iniciar COM",
            serde_json::json!({ "error": error.to_string() })
        );
        return 1;
    }
    let (sender, receiver) = mpsc::channel();
    let factory: IClassFactory = Factory { released: sender }.into();
    // Un solo uso: un proceso por consola, como pide COM al arrancarlo.
    let cookie = match unsafe {
        CoRegisterClassObject(
            &SERVER_CLSID,
            &factory,
            CLSCTX_LOCAL_SERVER,
            REGCLS_SINGLEUSE,
        )
    } {
        Ok(cookie) => cookie,
        Err(error) => {
            log_warn!(
                "El servidor de traspaso no se pudo registrar en COM",
                serde_json::json!({ "error": error.to_string() })
            );
            unsafe { CoUninitialize() };
            return 1;
        }
    };
    // Espera a que COM suelte el objeto (o a que nadie lo pida).
    let _ = receiver.recv_timeout(Duration::from_secs(120));
    if let Some(greeting) = GREETING.lock().take() {
        let _ = greeting.join();
    }
    // SAFETY: cookie de arriba; COM sigue iniciado en este hilo.
    unsafe {
        let _ = CoRevokeClassObject(cookie);
    }
    drop(factory);
    std::thread::sleep(Duration::from_millis(200));
    unsafe { CoUninitialize() };
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_titulo_es_el_nombre_del_programa() {
        assert_eq!(
            tab_title(Some(r"C:\Windows\system32\cmd.exe"), None),
            "cmd.exe"
        );
        assert_eq!(tab_title(Some("Mi título"), Some("x.exe")), "Mi título");
        assert_eq!(tab_title(Some("  "), Some("python.exe")), "python.exe");
        assert_eq!(tab_title(None, None), "Consola");
        assert_eq!(
            tab_title(Some(&"a".repeat(300)), None).chars().count(),
            MAX_TITLE
        );
    }

    #[test]
    fn los_programas_ocultos_no_se_traspasan() {
        let show = STARTF_USESHOWWINDOW.0;
        assert!(!should_hand_off(show, 0));
        assert!(should_hand_off(show, 1));
        // Sin STARTF_USESHOWWINDOW, wShowWindow no cuenta.
        assert!(should_hand_off(0, 0));
    }

    #[test]
    fn el_clsid_del_servidor_coincide_con_el_del_registro() {
        assert_eq!(
            format!("{{{SERVER_CLSID:?}}}"),
            crate::platform::default_terminal::SERVER_CLSID
        );
    }
}
