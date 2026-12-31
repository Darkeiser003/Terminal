//! El traspaso de consolas (handoff, 11-12): WTerminal como terminal
//! predeterminada.
//!
//! En Windows 11, cuando un programa de consola arranca sin terminal, el
//! host de consola (conhost u OpenConsole) puede pasarle la sesión a otra
//! terminal: la llama por COM (`ITerminalHandoff::EstablishPtyHandoff`) con
//! las tuberías VT de esa consola (entrada, salida y señales), un handle de
//! referencia y el proceso cliente. La terminal solo tiene que pintar lo que
//! sale, escribir lo que se teclea y avisar del tamaño. Eso es lo que hace
//! aquí WTerminal, sea quien sea el que le traspasa la consola:
//!
//! - [`open_console`] abre las tuberías que llegan por la tubería de control
//!   (`wterminal adopt`, acción `adopt`): por nombre o como handles ya
//!   duplicados dentro de WTerminal;
//! - `pty::adopt` las convierte en la sesión de una pestaña, como ConPTY;
//! - [`resize_signal`] escribe el cambio de tamaño con el mismo formato que
//!   `ResizePseudoConsole` usa con conhost (`PTY_SIGNAL_RESIZE_WINDOW`);
//! - [`launch`] (`wterminal handoff-launch -- <orden>`) es el lado del
//!   sistema hecho en pequeño: crea una pseudoconsola, arranca la orden en
//!   ella y se la traspasa a WTerminal. Sirve de ejemplo exacto para la parte
//!   de Windows (WinSlim) y de prueba de extremo a extremo.
//!
//! Lo que NO hace WTerminal es registrarse como servidor COM de
//! `ITerminalHandoff`: hace falta el proxy/stub MIDL de esa interfaz y el
//! registro de la delegación de conhost, que es la parte del sistema.
//! documentacion/sistema/integracion-con-windows/ dice cómo se conecta.

use std::fs::File;

use crate::app::open_contract::AdoptRequest;
#[cfg(windows)]
use crate::app::open_contract::PipeEndpoint;
use crate::environments::{Environment, ShellKind, Transport};

/// `PTY_SIGNAL_RESIZE_WINDOW` de conpty: el código y luego ancho y alto,
/// tres `u16` en little-endian.
pub const PTY_SIGNAL_RESIZE_WINDOW: u16 = 8;
/// El id con el que se ve una consola traspasada en el selector.
pub const ADOPTED_ENV_ID: &str = "handoff";

/// El paquete de cambio de tamaño de la tubería de señales.
pub fn resize_signal(cols: u16, rows: u16) -> [u8; 6] {
    let mut packet = [0u8; 6];
    packet[0..2].copy_from_slice(&PTY_SIGNAL_RESIZE_WINDOW.to_le_bytes());
    packet[2..4].copy_from_slice(&cols.to_le_bytes());
    packet[4..6].copy_from_slice(&rows.to_le_bytes());
    packet
}

/// Lee un paquete de señales (para el lado que tiene la pseudoconsola).
pub fn parse_resize_signal(packet: &[u8; 6]) -> Option<(u16, u16)> {
    let code = u16::from_le_bytes([packet[0], packet[1]]);
    (code == PTY_SIGNAL_RESIZE_WINDOW).then(|| {
        (
            u16::from_le_bytes([packet[2], packet[3]]),
            u16::from_le_bytes([packet[4], packet[5]]),
        )
    })
}

/// La pestaña de una consola traspasada: no es una shell de WTerminal (sin
/// alias, banner ni script de inicio), así que va como un programa.
pub fn adopted_environment(title: &str) -> Environment {
    Environment {
        id: ADOPTED_ENV_ID.to_string(),
        label: title.to_string(),
        kind: ShellKind::Repl,
        transport: Transport::Native,
        no_auto_select: true,
        ..Environment::default()
    }
}

/// Las tuberías ya abiertas de una consola traspasada.
pub struct AdoptedConsole {
    pub input: File,
    pub output: File,
    pub signal: Option<File>,
    pub reference: Option<File>,
    pub client_pid: Option<u32>,
}

#[cfg(windows)]
fn open_endpoint(endpoint: &PipeEndpoint, write: bool) -> std::io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::FromRawHandle;
    match endpoint {
        PipeEndpoint::Pipe(name) => std::fs::OpenOptions::new()
            .read(!write)
            .write(write)
            // SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION.
            .security_qos_flags(0x0010_0000 | (1 << 16))
            .open(name),
        // El sistema lo duplicó dentro de este proceso: pasa a ser nuestro.
        // SAFETY: el contrato dice que el handle es de WTerminal y no se usa
        // en otro sitio; si no es válido, la primera lectura o escritura falla.
        PipeEndpoint::Handle(value) => {
            let raw = *value as usize as *mut std::ffi::c_void;
            // Si llegó heredado (`adopt --start`), deja de ser heredable: si no,
            // pasaría a cada shell que abra WTerminal y la consola no se
            // cerraría al cerrar su pestaña.
            // SAFETY: handle propio (el contrato dice que es de WTerminal).
            unsafe {
                let _ = windows::Win32::Foundation::SetHandleInformation(
                    windows::Win32::Foundation::HANDLE(raw),
                    windows::Win32::Foundation::HANDLE_FLAG_INHERIT.0,
                    windows::Win32::Foundation::HANDLE_FLAGS(0),
                );
            }
            Ok(unsafe { File::from_raw_handle(raw) })
        }
    }
}

/// Abre lo que manda el sistema para traspasar una consola.
#[cfg(windows)]
pub fn open_console(request: &AdoptRequest) -> std::io::Result<AdoptedConsole> {
    let parse = |value: &str| {
        PipeEndpoint::parse(value)
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidInput, error))
    };
    let input = open_endpoint(&parse(&request.input)?, true)?;
    let output = open_endpoint(&parse(&request.output)?, false)?;
    let signal = match &request.signal {
        Some(value) => Some(open_endpoint(&parse(value)?, true)?),
        None => None,
    };
    let reference = match &request.reference {
        Some(value) => Some(open_endpoint(&parse(value)?, false)?),
        None => None,
    };
    Ok(AdoptedConsole {
        input,
        output,
        signal,
        reference,
        client_pid: request.client_pid,
    })
}

#[cfg(not(windows))]
pub fn open_console(_request: &AdoptRequest) -> std::io::Result<AdoptedConsole> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "El traspaso de consolas solo existe en Windows.",
    ))
}

/// Espera a que termine el proceso cliente y devuelve su código.
#[cfg(windows)]
pub fn wait_for_process(pid: u32) -> Option<i32> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, WaitForSingleObject, INFINITE,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    };
    // SAFETY: acceso mínimo; el handle se cierra al final.
    let process = unsafe {
        OpenProcess(
            PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
            false,
            pid,
        )
    }
    .ok()?;
    let mut code = 0u32;
    // SAFETY: handle válido hasta el CloseHandle.
    unsafe {
        WaitForSingleObject(process, INFINITE);
        let result = GetExitCodeProcess(process, &mut code);
        let _ = CloseHandle(process);
        result.ok()?;
    }
    Some(code as i32)
}

#[cfg(not(windows))]
pub fn wait_for_process(_pid: u32) -> Option<i32> {
    None
}

/// La ruta del ejecutable de un proceso vivo.
#[cfg(windows)]
pub fn process_exe(pid: u32) -> Option<std::path::PathBuf> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    let mut buffer = vec![0u16; 1024];
    let mut size = buffer.len() as u32;
    // SAFETY: acceso mínimo, búfer propio con su tamaño y handle cerrado.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let result = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(process);
        result.ok()?;
    }
    Some(String::from_utf16_lossy(&buffer[..size as usize]).into())
}

#[cfg(not(windows))]
pub fn process_exe(_pid: u32) -> Option<std::path::PathBuf> {
    None
}

// ------------------------------------------------ el lado del sistema ----

/// Los nombres de las tuberías de un traspaso hecho por [`launch`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandoffPipes {
    pub input: String,
    pub output: String,
    pub signal: String,
}

impl HandoffPipes {
    /// Nombres únicos por proceso y por traspaso.
    pub fn unique(tag: &str) -> HandoffPipes {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let base = format!(
            r"\\.\pipe\wterminal-handoff-{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            tag
        );
        HandoffPipes {
            input: format!("{base}-in"),
            output: format!("{base}-out"),
            signal: format!("{base}-signal"),
        }
    }

    /// La petición `adopt` que le corresponde.
    pub fn adopt_request(&self, title: Option<String>, cwd: Option<String>) -> AdoptRequest {
        AdoptRequest {
            input: self.input.clone(),
            output: self.output.clone(),
            signal: Some(self.signal.clone()),
            reference: None,
            client_pid: None,
            title,
            cwd,
        }
    }
}

#[cfg(windows)]
pub use system_side::{launch, PseudoConsoleHost};

#[cfg(windows)]
mod system_side {
    use super::*;
    use std::io::{Read, Write};
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;
    use std::sync::Arc;

    use parking_lot::Mutex;
    use windows::core::{HRESULT, PCSTR, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE, INVALID_HANDLE_VALUE};
    use windows::Win32::System::Console::{COORD, HPCON};
    use windows::Win32::System::LibraryLoader::{
        GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_WITH_ALTERED_SEARCH_PATH,
    };
    use windows::Win32::System::Threading::{
        CreateProcessW, DeleteProcThreadAttributeList, GetExitCodeProcess,
        InitializeProcThreadAttributeList, UpdateProcThreadAttribute, WaitForSingleObject,
        EXTENDED_STARTUPINFO_PRESENT, INFINITE, LPPROC_THREAD_ATTRIBUTE_LIST, PROCESS_INFORMATION,
        STARTF_USESTDHANDLES, STARTUPINFOEXW,
    };

    const PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE: usize = 0x0002_0016;

    type CreateFn = unsafe extern "system" fn(COORD, HANDLE, HANDLE, u32, *mut HPCON) -> HRESULT;
    type ResizeFn = unsafe extern "system" fn(HPCON, COORD) -> HRESULT;
    type CloseFn = unsafe extern "system" fn(HPCON);
    /// Lo que devuelve `GetProcAddress`.
    type RawProc = unsafe extern "system" fn() -> isize;

    /// Las tres funciones de pseudoconsola: las de la `conpty.dll` de
    /// WTerminal si está (como las pestañas: el ConPTY del sistema falla en
    /// los Windows recortados) y si no, las de kernel32.
    #[derive(Clone, Copy)]
    struct ConPtyApi {
        create: CreateFn,
        resize: ResizeFn,
        close: CloseFn,
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    fn load_api(dll: Option<&Path>) -> Option<ConPtyApi> {
        // SAFETY: cargar un módulo y leer tres exportaciones con firmas
        // documentadas; el módulo no se descarga nunca.
        unsafe {
            let module: HMODULE = match dll.filter(|path| path.is_file()) {
                Some(path) => {
                    let name = wide(&path.to_string_lossy());
                    LoadLibraryExW(PCWSTR(name.as_ptr()), None, LOAD_WITH_ALTERED_SEARCH_PATH)
                        .ok()?
                }
                None => {
                    let name = wide("kernel32.dll");
                    GetModuleHandleW(PCWSTR(name.as_ptr())).ok()?
                }
            };
            let create = GetProcAddress(module, PCSTR(c"CreatePseudoConsole".as_ptr().cast()))?;
            let resize = GetProcAddress(module, PCSTR(c"ResizePseudoConsole".as_ptr().cast()))?;
            let close = GetProcAddress(module, PCSTR(c"ClosePseudoConsole".as_ptr().cast()))?;
            Some(ConPtyApi {
                create: std::mem::transmute::<RawProc, CreateFn>(create),
                resize: std::mem::transmute::<RawProc, ResizeFn>(resize),
                close: std::mem::transmute::<RawProc, CloseFn>(close),
            })
        }
    }

    fn sideloaded_dll() -> Option<std::path::PathBuf> {
        crate::platform::host().sideloaded_conpty().or_else(|| {
            // En los tests, la copia de `vendor/conpty`.
            let vendored = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("vendor")
                .join("conpty")
                .join("conpty.dll");
            (cfg!(test) && vendored.is_file()).then_some(vendored)
        })
    }

    use crate::platform::traits::ProcessPlatform;

    /// Una pseudoconsola que tiene este proceso, con un programa dentro, y
    /// cuyas tuberías VT son con nombre para traspasárselas a WTerminal.
    pub struct PseudoConsoleHost {
        api: ConPtyApi,
        console: Arc<Mutex<Option<HPCON>>>,
        process: HANDLE,
        thread: HANDLE,
        pub pid: u32,
        // Los extremos del sistema: se cierran al cerrar la consola.
        _input: File,
        _output: File,
    }

    // Los handles se usan desde un solo hilo salvo `console`, que va con su
    // propio cerrojo.
    unsafe impl Send for PseudoConsoleHost {}

    impl PseudoConsoleHost {
        /// Paso 1: crea las tuberías (el sistema es su servidor).
        pub fn prepare(pipes: &HandoffPipes) -> std::io::Result<(File, File, File)> {
            use crate::platform::control_pipe::create_handoff_pipe;
            let input = create_handoff_pipe(&pipes.input, true)?;
            let output = create_handoff_pipe(&pipes.output, false)?;
            let signal = create_handoff_pipe(&pipes.signal, true)?;
            Ok((input, output, signal))
        }

        /// Paso 3, cuando WTerminal ya abrió sus extremos: crea la
        /// pseudoconsola sobre ellas y arranca `command` dentro.
        pub fn start(
            pipes: (File, File, File),
            command: &[String],
            cwd: Option<&Path>,
            size: (u16, u16),
        ) -> std::io::Result<PseudoConsoleHost> {
            use crate::platform::control_pipe::wait_for_client;
            let (input, output, signal) = pipes;
            wait_for_client(&input)?;
            wait_for_client(&output)?;
            wait_for_client(&signal)?;
            let api = load_api(sideloaded_dll().as_deref())
                .or_else(|| load_api(None))
                .ok_or_else(|| std::io::Error::other("no hay pseudoconsola en este Windows"))?;
            let mut console = HPCON::default();
            let coord = COORD {
                X: size.0.max(1) as i16,
                Y: size.1.max(1) as i16,
            };
            // SAFETY: tuberías válidas; la consola se cierra en Drop.
            unsafe {
                (api.create)(
                    coord,
                    HANDLE(input.as_raw_handle()),
                    HANDLE(output.as_raw_handle()),
                    0,
                    &mut console,
                )
            }
            .ok()
            .map_err(|error| std::io::Error::other(format!("CreatePseudoConsole: {error}")))?;
            let console = Arc::new(Mutex::new(Some(console)));
            // Las señales de WTerminal (cambio de tamaño) se aplican a la
            // pseudoconsola, como haría conhost con las de ConPTY.
            {
                let console = Arc::clone(&console);
                let mut signal = signal;
                let _ = std::thread::Builder::new()
                    .name("handoff-signal".into())
                    .spawn(move || {
                        let mut packet = [0u8; 6];
                        while signal.read_exact(&mut packet).is_ok() {
                            let Some((cols, rows)) = parse_resize_signal(&packet) else {
                                continue;
                            };
                            if let Some(console) = *console.lock() {
                                // SAFETY: consola viva mientras el cerrojo lo diga.
                                let _ = unsafe {
                                    (api.resize)(
                                        console,
                                        COORD {
                                            X: cols.max(1) as i16,
                                            Y: rows.max(1) as i16,
                                        },
                                    )
                                };
                            }
                        }
                    });
            }
            let mut size_needed = 0usize;
            // SAFETY: primera llamada para el tamaño de la lista.
            unsafe {
                let _ = InitializeProcThreadAttributeList(None, 1, None, &mut size_needed);
            }
            let mut list_buffer = vec![0u8; size_needed];
            let list = LPPROC_THREAD_ATTRIBUTE_LIST(list_buffer.as_mut_ptr().cast());
            let hpcon = console.lock().unwrap_or_default();
            // SAFETY: búfer del tamaño pedido; el atributo apunta a la consola.
            unsafe {
                InitializeProcThreadAttributeList(Some(list), 1, None, &mut size_needed)
                    .map_err(|error| std::io::Error::other(error.to_string()))?;
                UpdateProcThreadAttribute(
                    list,
                    0,
                    PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE,
                    Some(hpcon.0 as *const std::ffi::c_void),
                    std::mem::size_of::<HPCON>(),
                    None,
                    None,
                )
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            }
            let mut startup = STARTUPINFOEXW::default();
            startup.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
            startup.lpAttributeList = list;
            // Como portable-pty: sin esto, si quien lanza tiene la salida
            // redirigida (un servicio, una prueba), el programa la hereda y
            // escribe ahí en vez de en la pseudoconsola.
            startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
            startup.StartupInfo.hStdInput = INVALID_HANDLE_VALUE;
            startup.StartupInfo.hStdOutput = INVALID_HANDLE_VALUE;
            startup.StartupInfo.hStdError = INVALID_HANDLE_VALUE;
            let line = command
                .iter()
                .map(|argument| crate::platform::quote_windows_arg(argument))
                .collect::<Vec<_>>()
                .join(" ");
            let mut line = wide(&line);
            let directory = cwd.map(|path| wide(&path.to_string_lossy()));
            let mut info = PROCESS_INFORMATION::default();
            // SAFETY: línea de órdenes mutable y terminada en cero; el resto
            // de punteros viven durante la llamada.
            let created = unsafe {
                CreateProcessW(
                    PCWSTR::null(),
                    Some(PWSTR(line.as_mut_ptr())),
                    None,
                    None,
                    false,
                    EXTENDED_STARTUPINFO_PRESENT,
                    None,
                    directory
                        .as_ref()
                        .map_or(PCWSTR::null(), |dir| PCWSTR(dir.as_ptr())),
                    &startup.StartupInfo,
                    &mut info,
                )
            };
            // SAFETY: la lista se inicializó arriba.
            unsafe { DeleteProcThreadAttributeList(list) };
            if let Err(error) = created {
                if let Some(console) = console.lock().take() {
                    // SAFETY: consola creada arriba.
                    unsafe { (api.close)(console) };
                }
                return Err(std::io::Error::other(format!("CreateProcessW: {error}")));
            }
            Ok(PseudoConsoleHost {
                api,
                console,
                process: info.hProcess,
                thread: info.hThread,
                pid: info.dwProcessId,
                _input: input,
                _output: output,
            })
        }

        /// Espera al programa y devuelve su código.
        pub fn wait(&self) -> i32 {
            let mut code = 1u32;
            // SAFETY: handle de proceso propio y válido.
            unsafe {
                WaitForSingleObject(self.process, INFINITE);
                let _ = GetExitCodeProcess(self.process, &mut code);
            }
            code as i32
        }
    }

    impl Drop for PseudoConsoleHost {
        fn drop(&mut self) {
            if let Some(console) = self.console.lock().take() {
                // SAFETY: la consola es propia y se cierra una vez.
                unsafe { (self.api.close)(console) };
            }
            // SAFETY: handles propios.
            unsafe {
                let _ = CloseHandle(self.thread);
                let _ = CloseHandle(self.process);
            }
        }
    }

    /// `wterminal handoff-launch -- <orden>`: lo que haría el sistema. Crea
    /// las tuberías, le pide a la WTerminal abierta que las adopte
    /// (`adopt`), arranca la orden en una pseudoconsola sobre ellas y espera.
    /// Devuelve el código de salida de la orden (o el del contrato si no se
    /// pudo traspasar).
    pub fn launch(
        command: &[String],
        title: Option<String>,
        cwd: Option<String>,
        json: bool,
    ) -> i32 {
        use crate::app::open_contract::{codes, ControlRequest, ControlResponse, EXIT_FAILED};
        let pipes = HandoffPipes::unique("cli");
        let prepared = match PseudoConsoleHost::prepare(&pipes) {
            Ok(prepared) => prepared,
            Err(error) => {
                eprintln!("No se pudieron crear las tuberías del traspaso: {error}");
                return EXIT_FAILED;
            }
        };
        let title = title.or_else(|| command.first().cloned());
        let request = ControlRequest::Adopt(pipes.adopt_request(title, cwd.clone()));
        let response = crate::app::external_open::send_to_running(&request, false);
        if json {
            let mut out = std::io::stdout();
            let _ = out.write_all(response.to_json_line().as_bytes());
        }
        if !response.ok {
            if !json {
                eprintln!(
                    "WTerminal no adoptó la consola ({}): {}",
                    response.code,
                    response.error.clone().unwrap_or_default()
                );
            }
            return response.exit_code();
        }
        let host = match PseudoConsoleHost::start(
            prepared,
            command,
            cwd.as_deref().map(Path::new),
            (120, 30),
        ) {
            Ok(host) => host,
            Err(error) => {
                eprintln!("No se pudo arrancar «{}»: {error}", command.join(" "));
                let _ = ControlResponse::failure(codes::FAILED, error.to_string());
                return EXIT_FAILED;
            }
        };
        host.wait()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_senal_de_tamano_es_la_de_conpty() {
        assert_eq!(resize_signal(120, 30), [8, 0, 120, 0, 30, 0]);
        assert_eq!(resize_signal(300, 1), [8, 0, 44, 1, 1, 0]);
        assert_eq!(
            parse_resize_signal(&resize_signal(1024, 51)),
            Some((1024, 51))
        );
        assert_eq!(
            parse_resize_signal(&[2, 0, 0, 0, 0, 0]),
            None,
            "otra señal (limpiar)"
        );
    }

    #[test]
    fn la_consola_traspasada_es_un_programa_y_no_una_shell() {
        let env = adopted_environment("python.exe");
        assert_eq!(env.id, ADOPTED_ENV_ID);
        assert_eq!(env.label, "python.exe");
        assert_eq!(env.kind, ShellKind::Repl);
        assert!(env.no_auto_select && env.available);
    }

    /// De extremo a extremo, sin la ventana: el «sistema» crea una
    /// pseudoconsola de verdad con cmd dentro, WTerminal abre sus tuberías
    /// como haría con `adopt`, escribe, lee, cambia el tamaño y ve el final.
    #[cfg(windows)]
    #[test]
    fn una_consola_de_verdad_se_traspasa_a_una_sesion_de_pestana() {
        use crate::stream::PtyEvent;
        use std::sync::mpsc;
        use std::time::{Duration, Instant};

        let pipes = HandoffPipes::unique("test");
        let prepared = PseudoConsoleHost::prepare(&pipes).expect("tuberías del sistema");
        // Lo que hace WTerminal al recibir `adopt`.
        let console = open_console(&pipes.adopt_request(Some("cmd".into()), None))
            .expect("WTerminal abre las tuberías");
        let (data_tx, data_rx) = mpsc::channel::<String>();
        let (exit_tx, exit_rx) = mpsc::channel::<Option<i32>>();
        let session = crate::pty::adopt(
            console,
            crate::pty::Viewport {
                cols: 100,
                rows: 30,
            },
            move |event| {
                if let PtyEvent::Data(text) = event {
                    let _ = data_tx.send(text);
                }
            },
            move |code| {
                let _ = exit_tx.send(code);
            },
        )
        .expect("sesión adoptada");
        let command: Vec<String> = ["cmd.exe", "/d", "/k", "prompt", "WT$G"]
            .iter()
            .map(|part| part.to_string())
            .collect();
        let host = PseudoConsoleHost::start(prepared, &command, None, (100, 30))
            .expect("cmd arranca en la pseudoconsola");
        let wait_for = |marker: &str, seen: &mut String| {
            let deadline = Instant::now() + Duration::from_secs(30);
            while !seen.contains(marker) && Instant::now() < deadline {
                if let Ok(text) = data_rx.recv_timeout(Duration::from_millis(200)) {
                    seen.push_str(&text);
                }
            }
            seen.contains(marker)
        };
        let mut seen = String::new();
        // OpenConsole pregunta los atributos del terminal (DA1) y no pinta
        // hasta que contesta; en una pestaña lo contesta `tabs.rs`
        // (`take_startup_probes`). Aquí la prueba hace de terminal.
        assert!(wait_for("\x1b[c", &mut seen), "sin consulta DA1: {seen:?}");
        session.write("\x1b[?1;2c").expect("respuesta DA1");
        assert!(wait_for("WT>", &mut seen), "sin prompt: {seen:?}");
        session
            .resize(crate::pty::Viewport { cols: 90, rows: 20 })
            .expect("el tamaño va por la tubería de señales");
        session
            .write("echo WT_HANDOFF_%USERNAME:~0,0%OK\r")
            .expect("se escribe en la consola");
        assert!(
            wait_for("WT_HANDOFF_OK", &mut seen),
            "la orden no llegó: {seen:?}"
        );
        session.write("exit 7\r").expect("exit");
        assert_eq!(host.wait(), 7, "el código del programa traspasado");
        drop(host);
        assert_eq!(
            exit_rx
                .recv_timeout(Duration::from_secs(30))
                .expect("fin de la sesión"),
            Some(0),
            "sin cliente conocido, la sesión acaba al cerrarse la salida"
        );
    }

    #[test]
    fn cada_traspaso_tiene_sus_tuberias() {
        let a = HandoffPipes::unique("x");
        let b = HandoffPipes::unique("x");
        assert_ne!(a, b);
        assert!(a.input.starts_with(r"\\.\pipe\wterminal-handoff-") && a.input.ends_with("-in"));
        let request = a.adopt_request(Some("t".into()), None);
        assert!(request.validate().is_ok());
        assert_eq!(request.signal.as_deref(), Some(a.signal.as_str()));
    }
}
