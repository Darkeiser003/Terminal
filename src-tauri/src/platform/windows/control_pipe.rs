//! La tubería de control de WTerminal en Windows (11-12): por donde otro
//! programa, o el propio `wterminal.exe open …`, le pide pestañas a la
//! ventana que ya está abierta. El contrato (las líneas JSON) está en
//! `app/open_contract.rs`; aquí solo el transporte.
//!
//! - **Nombre:** `\\.\pipe\WTerminal.<SID del usuario>.<sesión>` y, para la
//!   copia elevada, el mismo con `.admin`. `WTERMINAL_PIPE` lo cambia (las
//!   pruebas, o el sistema para hablar con una copia concreta).
//! - **Quién puede:** la DACL solo deja entrar al propio usuario y a SYSTEM, y
//!   no se aceptan clientes remotos. La de la copia elevada lleva además la
//!   etiqueta de integridad alta: un proceso sin elevar no puede escribir en
//!   ella, así que nada sin el UAC llega a una ventana de administrador.
//! - **Quién la tiene:** la primera copia que abre la crea con
//!   `FILE_FLAG_FIRST_PIPE_INSTANCE`; las demás lo reintentan cada pocos
//!   segundos y la heredan cuando la primera se cierra.
//! - **Del lado del cliente:** se abre con `SECURITY_IDENTIFICATION` (el
//!   servidor no puede hacerse pasar por quien llama) y se comprueba que el
//!   servidor es del mismo usuario y no tiene menos integridad que él.

use std::ffi::c_void;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::time::{Duration, Instant};

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, LocalFree, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, INVALID_HANDLE_VALUE,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TokenIntegrityLevel,
    TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_MANDATORY_LABEL, TOKEN_QUERY,
    TOKEN_USER,
};
use windows::Win32::Storage::FileSystem::{
    FlushFileBuffers, FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeServerProcessId, WaitNamedPipeW,
    PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
    PIPE_WAIT,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION,
};

/// Variable que cambia el nombre de la tubería.
pub const PIPE_ENV: &str = "WTERMINAL_PIPE";
const PREFIX: &str = r"\\.\pipe\";
const BUFFER: u32 = 64 * 1024;
/// `SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION` para `CreateFileW`.
const SECURITY_IDENTIFICATION_QOS: u32 = 0x0010_0000 | (1 << 16);
/// RID de la integridad media (`SECURITY_MANDATORY_MEDIUM_RID`).
const MEDIUM_INTEGRITY: u32 = 0x2000;
/// Cada cuánto reintenta quedarse la tubería una copia que no es la dueña.
const CLAIM_RETRY: Duration = Duration::from_secs(3);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// El nombre completo de la tubería. Puro, para probarlo.
pub fn pipe_name_for(
    override_name: Option<&str>,
    sid: &str,
    session: u32,
    elevated: bool,
) -> String {
    let base = match override_name.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name)
            if name
                .to_ascii_lowercase()
                .starts_with(&PREFIX.to_ascii_lowercase()) =>
        {
            name.to_string()
        }
        Some(name) => format!("{PREFIX}{name}"),
        None => format!("{PREFIX}WTerminal.{sid}.{session}"),
    };
    if elevated {
        format!("{base}.admin")
    } else {
        base
    }
}

/// La SDDL de la tubería: el usuario y SYSTEM; la elevada, además, con
/// integridad alta.
pub fn security_sddl(sid: &str, elevated: bool) -> String {
    let mut sddl = format!("D:P(A;;GA;;;SY)(A;;GA;;;{sid})");
    if elevated {
        sddl.push_str("S:(ML;;NWNR;;;HI)");
    }
    sddl
}

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: el handle es propio y se cierra una sola vez.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn token_user_sid(token: HANDLE) -> Option<String> {
    let mut needed = 0u32;
    // SAFETY: primera llamada para saber el tamaño; falla a propósito.
    unsafe {
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut needed);
    }
    if needed == 0 {
        return None;
    }
    let mut buffer = vec![0u8; needed as usize];
    // SAFETY: búfer del tamaño pedido por el sistema.
    unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            needed,
            &mut needed,
        )
        .ok()?;
    }
    // SAFETY: el búfer contiene un TOKEN_USER válido mientras vive `buffer`.
    let user = unsafe { &*(buffer.as_ptr() as *const TOKEN_USER) };
    let mut text = PWSTR::null();
    // SAFETY: el SID es válido; el texto lo reserva el sistema y se libera.
    unsafe {
        ConvertSidToStringSidW(user.User.Sid, &mut text).ok()?;
        let sid = text.to_string().ok();
        let _ = LocalFree(Some(HLOCAL(text.0.cast())));
        sid
    }
}

fn token_integrity(token: HANDLE) -> Option<u32> {
    let mut needed = 0u32;
    // SAFETY: igual que `token_user_sid`.
    unsafe {
        let _ = GetTokenInformation(token, TokenIntegrityLevel, None, 0, &mut needed);
    }
    if needed == 0 {
        return None;
    }
    let mut buffer = vec![0u8; needed as usize];
    // SAFETY: búfer del tamaño pedido.
    unsafe {
        GetTokenInformation(
            token,
            TokenIntegrityLevel,
            Some(buffer.as_mut_ptr().cast()),
            needed,
            &mut needed,
        )
        .ok()?;
        let label = &*(buffer.as_ptr() as *const TOKEN_MANDATORY_LABEL);
        let count = *GetSidSubAuthorityCount(label.Label.Sid);
        if count == 0 {
            return None;
        }
        Some(*GetSidSubAuthority(label.Label.Sid, u32::from(count) - 1))
    }
}

fn process_token(process: HANDLE) -> Option<OwnedHandle> {
    let mut token = HANDLE::default();
    // SAFETY: proceso válido; el token se cierra con `OwnedHandle`.
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()? };
    Some(OwnedHandle(token))
}

/// El SID del usuario de este proceso, en texto (`S-1-5-21-…`).
pub fn current_user_sid() -> Option<String> {
    // SAFETY: la pseudo-handle del proceso actual no se cierra.
    let token = process_token(unsafe { GetCurrentProcess() })?;
    token_user_sid(token.0)
}

fn current_session_id() -> u32 {
    let mut session = 0u32;
    // SAFETY: puntero válido a un u32.
    unsafe {
        let _ = ProcessIdToSessionId(GetCurrentProcessId(), &mut session);
    }
    session
}

/// El nombre de la tubería de esta copia (o de la elevada, con `elevated`).
pub fn pipe_name(elevated: bool) -> Option<String> {
    let sid = current_user_sid()?;
    Some(pipe_name_for(
        std::env::var(PIPE_ENV).ok().as_deref(),
        &sid,
        current_session_id(),
        elevated,
    ))
}

struct SecurityDescriptor(PSECURITY_DESCRIPTOR);

impl Drop for SecurityDescriptor {
    fn drop(&mut self) {
        // SAFETY: lo reservó ConvertStringSecurityDescriptor… con LocalAlloc.
        unsafe {
            let _ = LocalFree(Some(HLOCAL(self.0 .0)));
        }
    }
}

// El descriptor no se modifica después de crearlo y solo se lee al crear
// instancias de la tubería.
unsafe impl Send for SecurityDescriptor {}

fn security_descriptor(sddl: &str) -> std::io::Result<SecurityDescriptor> {
    let text = wide(sddl);
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: SDDL terminada en cero; el descriptor se libera en Drop.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            PCWSTR(text.as_ptr()),
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )
    }
    .map_err(|error| std::io::Error::other(error.to_string()))?;
    Ok(SecurityDescriptor(descriptor))
}

fn create_instance(
    name: &[u16],
    descriptor: &SecurityDescriptor,
    first: bool,
) -> std::io::Result<HANDLE> {
    let attributes = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0 .0,
        bInheritHandle: false.into(),
    };
    let mut mode = PIPE_ACCESS_DUPLEX;
    if first {
        mode |= FILE_FLAG_FIRST_PIPE_INSTANCE;
    }
    // SAFETY: nombre terminado en cero y atributos válidos durante la llamada.
    let handle = unsafe {
        CreateNamedPipeW(
            PCWSTR(name.as_ptr()),
            mode,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            BUFFER,
            BUFFER,
            0,
            Some(&attributes),
        )
    };
    if handle == INVALID_HANDLE_VALUE || handle.is_invalid() {
        return Err(std::io::Error::last_os_error());
    }
    Ok(handle)
}

/// Lee una línea de como mucho `limit` bytes (sin el salto).
fn read_line_limited(reader: impl Read, limit: usize) -> std::io::Result<String> {
    let mut reader = BufReader::new(reader.take(limit as u64 + 1));
    let mut line = String::new();
    reader.read_line(&mut line)?;
    if line.len() > limit {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "línea demasiado larga",
        ));
    }
    Ok(line.trim_end_matches(['\r', '\n']).to_string())
}

fn serve_connection(handle: HANDLE, limit: usize, handler: &(dyn Fn(&str) -> String + Sync)) {
    // SAFETY: el handle es una instancia conectada que pasa a ser de `File`.
    let file = unsafe { File::from_raw_handle(handle.0) };
    let reply = match read_line_limited(&file, limit) {
        Ok(line) => handler(&line),
        Err(error) => crate::app::open_contract::ControlResponse::failure(
            crate::app::open_contract::codes::BAD_REQUEST,
            format!("No se pudo leer la petición: {error}"),
        )
        .to_json_line(),
    };
    let mut writer = &file;
    let _ = writer.write_all(reply.as_bytes());
    // Que el cliente lo lea entero antes de cerrar.
    // SAFETY: handle válido mientras vive `file`.
    unsafe {
        let _ = FlushFileBuffers(HANDLE(file.as_raw_handle()));
    }
}

/// Atiende la tubería en segundo plano. Si otra copia ya la tiene, lo
/// reintenta hasta quedársela. `on_claim` se llama al conseguirla.
pub fn spawn_server<H, C>(name: String, sddl: String, handler: H, on_claim: C)
where
    H: Fn(&str) -> String + Send + Sync + 'static,
    C: Fn(&str) + Send + 'static,
{
    let handler: std::sync::Arc<dyn Fn(&str) -> String + Send + Sync> =
        std::sync::Arc::new(handler);
    let _ = std::thread::Builder::new()
        .name("control-pipe".into())
        .spawn(move || {
            let descriptor = match security_descriptor(&sddl) {
                Ok(descriptor) => descriptor,
                Err(error) => {
                    crate::log_warn!(
                        "No se pudo preparar la seguridad de la tubería de control",
                        serde_json::json!({ "error": error.to_string() })
                    );
                    return;
                }
            };
            let wide_name = wide(&name);
            let mut announced_wait = false;
            let mut listening = loop {
                match create_instance(&wide_name, &descriptor, true) {
                    Ok(handle) => break handle,
                    Err(error) => {
                        if !announced_wait {
                            crate::log_info!(
                                "La tubería de control es de otra copia de WTerminal; se reintenta",
                                serde_json::json!({ "pipe": name, "error": error.to_string() })
                            );
                            announced_wait = true;
                        }
                        std::thread::sleep(CLAIM_RETRY);
                    }
                }
            };
            on_claim(&name);
            loop {
                // SAFETY: instancia propia recién creada.
                let connected = match unsafe { ConnectNamedPipe(listening, None) } {
                    Ok(()) => true,
                    Err(error) => error.code() == ERROR_PIPE_CONNECTED.to_hresult(),
                };
                // La siguiente se crea antes de soltar esta: así el nombre
                // nunca queda libre para otra copia mientras esta lo sirve.
                let next = loop {
                    match create_instance(&wide_name, &descriptor, false) {
                        Ok(handle) => break handle,
                        Err(error) => {
                            crate::log_warn!(
                                "No se pudo abrir otra instancia de la tubería de control",
                                serde_json::json!({ "error": error.to_string() })
                            );
                            std::thread::sleep(Duration::from_millis(500));
                        }
                    }
                };
                if connected {
                    let handler = std::sync::Arc::clone(&handler);
                    let raw = listening.0 as usize;
                    let _ = std::thread::Builder::new()
                        .name("control-pipe-client".into())
                        .spawn(move || {
                            serve_connection(
                                HANDLE(raw as *mut c_void),
                                crate::app::open_contract::MAX_REQUEST_BYTES,
                                handler.as_ref(),
                            )
                        });
                } else {
                    let _ = OwnedHandle(listening);
                }
                listening = next;
            }
        });
}

/// Una tubería de un solo uso para el traspaso de una consola
/// (`terminal/handoff.rs`): `inbound` = la lee quien la crea (la entrada de
/// la consola); si no, la escribe (su salida o sus señales). Solo el usuario.
pub fn create_handoff_pipe(name: &str, inbound: bool) -> std::io::Result<File> {
    let sid = current_user_sid().ok_or_else(|| std::io::Error::other("sin SID de usuario"))?;
    let descriptor = security_descriptor(&security_sddl(&sid, false))?;
    let attributes = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0 .0,
        bInheritHandle: false.into(),
    };
    let wide_name = wide(name);
    let access = if inbound {
        windows::Win32::Storage::FileSystem::PIPE_ACCESS_INBOUND
    } else {
        windows::Win32::Storage::FileSystem::PIPE_ACCESS_OUTBOUND
    };
    // SAFETY: nombre terminado en cero y atributos válidos durante la llamada.
    let handle = unsafe {
        CreateNamedPipeW(
            PCWSTR(wide_name.as_ptr()),
            access | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            BUFFER,
            BUFFER,
            0,
            Some(&attributes),
        )
    };
    if handle == INVALID_HANDLE_VALUE || handle.is_invalid() {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: handle propio y válido que pasa a ser de `File`.
    Ok(unsafe { File::from_raw_handle(handle.0) })
}

/// Espera a que el otro extremo abra la tubería (vuelve al momento si ya la
/// abrió).
pub fn wait_for_client(pipe: &File) -> std::io::Result<()> {
    // SAFETY: handle de servidor de tubería válido.
    match unsafe { ConnectNamedPipe(HANDLE(pipe.as_raw_handle()), None) } {
        Ok(()) => Ok(()),
        Err(error) if error.code() == ERROR_PIPE_CONNECTED.to_hresult() => Ok(()),
        Err(error) => Err(std::io::Error::other(error.to_string())),
    }
}

/// Comprueba que quien sirve la tubería es del mismo usuario y no tiene
/// menos integridad que este proceso.
fn verify_server(file: &File) -> std::io::Result<u32> {
    let mut pid = 0u32;
    // SAFETY: handle de cliente de tubería válido.
    unsafe { GetNamedPipeServerProcessId(HANDLE(file.as_raw_handle()), &mut pid) }
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    // SAFETY: OpenProcess con acceso mínimo; el handle se cierra en Drop.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        .map(OwnedHandle)
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    let server_token = process_token(process.0).ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "no se pudo comprobar quién sirve la tubería",
        )
    })?;
    // SAFETY: pseudo-handle del proceso actual.
    let own_token = process_token(unsafe { GetCurrentProcess() })
        .ok_or_else(|| std::io::Error::other("no se pudo leer el token de este proceso"))?;
    let same_user = token_user_sid(server_token.0).is_some()
        && token_user_sid(server_token.0) == token_user_sid(own_token.0);
    let server_level = token_integrity(server_token.0).unwrap_or(0);
    let own_level = token_integrity(own_token.0).unwrap_or(MEDIUM_INTEGRITY);
    if !same_user || server_level < own_level.min(MEDIUM_INTEGRITY) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "la tubería la sirve un proceso de otro usuario o con menos integridad",
        ));
    }
    Ok(pid)
}

/// Manda una línea a la tubería y devuelve la línea de respuesta. `NotFound`
/// si no hay ninguna copia escuchando.
pub fn request(name: &str, line: &str, timeout: Duration) -> std::io::Result<String> {
    let deadline = Instant::now() + timeout;
    let wide_name = wide(name);
    let file = loop {
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .security_qos_flags(SECURITY_IDENTIFICATION_QOS)
            .open(name)
        {
            Ok(file) => break file,
            // ERROR_PIPE_BUSY: todas las instancias ocupadas un momento.
            Err(error) if error.raw_os_error() == Some(231) && Instant::now() < deadline => {
                // SAFETY: nombre terminado en cero.
                unsafe {
                    let _ = WaitNamedPipeW(PCWSTR(wide_name.as_ptr()), 500);
                }
            }
            Err(error) => return Err(error),
        }
    };
    verify_server(&file)?;
    let mut writer = &file;
    let mut payload = line.to_string();
    if !payload.ends_with('\n') {
        payload.push('\n');
    }
    writer.write_all(payload.as_bytes())?;
    read_line_limited(&file, crate::app::open_contract::MAX_REQUEST_BYTES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_nombre_lleva_usuario_sesion_y_elevacion() {
        assert_eq!(
            pipe_name_for(None, "S-1-5-21-1", 2, false),
            r"\\.\pipe\WTerminal.S-1-5-21-1.2"
        );
        assert_eq!(
            pipe_name_for(None, "S-1-5-21-1", 2, true),
            r"\\.\pipe\WTerminal.S-1-5-21-1.2.admin"
        );
        assert_eq!(
            pipe_name_for(Some("wt-e2e-7"), "S", 1, false),
            r"\\.\pipe\wt-e2e-7"
        );
        assert_eq!(
            pipe_name_for(Some(r"\\.\PIPE\x"), "S", 1, true),
            r"\\.\PIPE\x.admin"
        );
        assert_eq!(
            pipe_name_for(Some("  "), "S", 1, false),
            r"\\.\pipe\WTerminal.S.1"
        );
    }

    #[test]
    fn solo_entran_el_usuario_y_system_y_la_elevada_es_de_integridad_alta() {
        assert_eq!(
            security_sddl("S-1-5-21-9", false),
            "D:P(A;;GA;;;SY)(A;;GA;;;S-1-5-21-9)"
        );
        assert!(security_sddl("S-1-5-21-9", true).ends_with("S:(ML;;NWNR;;;HI)"));
        assert!(security_descriptor(&security_sddl(&current_user_sid().unwrap(), false)).is_ok());
    }

    #[test]
    fn una_peticion_va_y_vuelve_por_una_tuberia_de_verdad() {
        let sid = current_user_sid().expect("el SID del usuario");
        assert!(sid.starts_with("S-1-"), "{sid}");
        let name = pipe_name_for(
            Some(&format!(
                "wterminal-test-{}-{}",
                std::process::id(),
                line!()
            )),
            &sid,
            0,
            false,
        );
        let (claimed_tx, claimed_rx) = std::sync::mpsc::channel();
        spawn_server(
            name.clone(),
            security_sddl(&sid, false),
            |line| format!("eco:{line}\n"),
            move |claimed| {
                let _ = claimed_tx.send(claimed.to_string());
            },
        );
        assert_eq!(
            claimed_rx.recv_timeout(Duration::from_secs(10)).unwrap(),
            name
        );
        // Varias seguidas y a la vez: cada una con su instancia.
        let replies: Vec<String> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..4)
                .map(|index| {
                    let name = name.clone();
                    scope.spawn(move || {
                        request(&name, &format!("hola {index}"), Duration::from_secs(10)).unwrap()
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().unwrap())
                .collect()
        });
        for (index, reply) in replies.iter().enumerate() {
            assert_eq!(reply, &format!("eco:hola {index}"));
        }
        // Una línea enorme no tumba el servidor.
        let big = "x".repeat(crate::app::open_contract::MAX_REQUEST_BYTES + 10);
        let reply = request(&name, &big, Duration::from_secs(10)).unwrap();
        assert!(reply.contains("bad-request"), "{reply}");
        assert_eq!(
            request(&name, "otra", Duration::from_secs(10)).unwrap(),
            "eco:otra"
        );
        // Sin nadie escuchando: NotFound, al momento.
        let missing = format!(r"\\.\pipe\wterminal-test-nadie-{}", std::process::id());
        let error = request(&missing, "x", Duration::from_secs(1)).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    }
}
