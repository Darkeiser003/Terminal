//! El programa que hace de WTerminal en las pruebas del Explorador: este mismo
//! ejecutable con otro nombre. Apunta con qué argumentos y en qué carpeta lo
//! abren, y termina.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Lo que lleva el nombre de los ejecutables y de las claves de estas pruebas.
pub const MARK: &str = "wtprueba";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Call {
    pub args: Vec<String>,
    pub cwd: PathBuf,
}

pub struct StandIn {
    dir: tempfile::TempDir,
    exe: PathBuf,
}

impl StandIn {
    /// Un programa con ese nombre (sin `.exe`), en su propia carpeta.
    pub fn new(name: &str) -> StandIn {
        assert!(name.contains(MARK), "{name} no es de las pruebas");
        let dir = tempfile::tempdir().expect("carpeta de pruebas");
        let exe = dir.path().join(format!("{name}.exe"));
        let mut image = std::fs::read(std::env::current_exe().expect("ejecutable de pruebas"))
            .expect("ejecutable de pruebas");
        // Una aplicación de ventana, como WTerminal: no saca una consola.
        let header = u32::from_le_bytes(image[0x3c..0x40].try_into().unwrap()) as usize;
        image[header + 0x5c] = 2;
        std::fs::write(&exe, image).expect("programa de pruebas");
        std::fs::create_dir(calls_dir(&exe)).expect("carpeta de llamadas");
        StandIn { dir, exe }
    }

    pub fn exe(&self) -> String {
        self.exe.to_string_lossy().into_owned()
    }

    /// Lo borra, como un antivirus o quien borra un portable.
    pub fn delete(&self) {
        std::fs::remove_file(&self.exe).expect("borrar el programa de pruebas");
    }

    /// Las llamadas que ha recibido desde la última vez, cuando ya son `count`;
    /// en el orden de sus argumentos.
    pub fn calls(&self, count: usize) -> Vec<Call> {
        let started = Instant::now();
        loop {
            let found = self.recorded();
            if found.len() >= count || started.elapsed() > Duration::from_secs(15) {
                let mut calls: Vec<Call> = found
                    .iter()
                    .map(|path| {
                        let text = std::fs::read_to_string(path).expect("llamada apuntada");
                        std::fs::remove_file(path).expect("llamada apuntada");
                        serde_json::from_str(&text).expect("llamada apuntada")
                    })
                    .collect();
                calls.sort_by(|a, b| a.args.cmp(&b.args));
                return calls;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// La única llamada que tiene que haber recibido.
    pub fn call(&self) -> Call {
        let mut calls = self.calls(1);
        assert_eq!(calls.len(), 1, "llamadas a {}: {calls:?}", self.exe());
        calls.remove(0)
    }

    /// Que no lo haya llamado nadie, tras darle tiempo.
    pub fn assert_unused(&self) {
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(self.recorded(), Vec::<PathBuf>::new(), "{}", self.exe());
    }

    pub fn used(&self) -> bool {
        !self.recorded().is_empty()
    }

    fn recorded(&self) -> Vec<PathBuf> {
        std::fs::read_dir(calls_dir(&self.exe))
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .collect()
    }

    pub fn folder(&self) -> &Path {
        self.dir.path()
    }
}

fn calls_dir(exe: &Path) -> PathBuf {
    exe.with_file_name("llamadas")
}

/// Corre antes que `main`: con el nombre de un programa de las pruebas, apunta
/// la llamada y termina; con el suyo, sigue a pasar pruebas.
extern "C" fn record_call() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    if !exe
        .file_name()
        .is_some_and(|name| name.to_string_lossy().contains(MARK))
    {
        return;
    }
    let call = Call {
        args: std::env::args_os()
            .skip(1)
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect(),
        cwd: std::env::current_dir().unwrap_or_default(),
    };
    let part = calls_dir(&exe).join(format!("{}.part", std::process::id()));
    if let Ok(text) = serde_json::to_string(&call) {
        // Con su nombre final cuando ya está entera.
        let _ = std::fs::write(&part, text);
        let _ = std::fs::rename(&part, part.with_extension("json"));
    }
    std::process::exit(0);
}

#[used]
#[link_section = ".CRT$XCU"]
static RECORD_CALL: extern "C" fn() = record_call;
