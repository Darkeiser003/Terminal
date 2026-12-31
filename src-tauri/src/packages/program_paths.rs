//! Programas que su instalador deja fuera del PATH.
//!
//! WinGet instala MariaDB, PostgreSQL, R, OpenVPN, QEMU, MySQL, Make,
//! Maxima, SWI-Prolog, 7-Zip, GNU Octave, LLVM o SuperCollider con su
//! instalador de siempre, y ninguno añade su carpeta `bin` al PATH. Con la carpeta propia acaban en
//! `<carpeta propia>\programas\<id>` y sin ella en Program Files, pero en los
//! dos casos `mariadb`, `psql` o `R` no se encontraban: «Ver versión» daba
//! «no se reconoce», sus entornos (`lang:mariadb`, `lang:r`…) no salían y la
//! sonda de la build los daba por no instalados (06-12, tras la build 110;
//! la instalación real del catálogo los había instalado con ✔ el 29-11).
//!
//! WTerminal añade esas carpetas DETRÁS del PATH de todo lo que lanza
//! (`process::set_extra_path_tail`): no tapan nada de lo que el PATH ya
//! encuentra y no se escriben en el PATH del sistema, como dejan sus
//! instaladores. Cada programa se busca por la carpeta que registró su
//! instalador («Aplicaciones instaladas»), por su sitio en la carpeta propia y
//! por su carpeta de siempre, y solo entra si su ejecutable está ahí.

use std::path::{Path, PathBuf};

/// Un programa que su instalador deja fuera del PATH.
pub struct ProgramBin {
    /// Cómo empieza su nombre en «Aplicaciones instaladas».
    pub display_prefix: &'static str,
    /// Su carpeta dentro de `programas` de la carpeta propia (el id de WinGet).
    pub store_dir: &'static str,
    /// Su carpeta de siempre, dentro de Program Files.
    pub program_files_dir: Option<&'static str>,
    /// Dónde están sus ejecutables dentro de su carpeta (`""`: en la raíz).
    pub sub: &'static str,
    /// El ejecutable que confirma que la carpeta es la buena.
    pub exe: &'static str,
}

pub const PROGRAM_BINS: &[ProgramBin] = &[
    ProgramBin {
        display_prefix: "MariaDB ",
        store_dir: "MariaDB.Server",
        program_files_dir: None,
        sub: "bin",
        exe: "mariadb.exe",
    },
    ProgramBin {
        display_prefix: "PostgreSQL ",
        store_dir: "PostgreSQL.PostgreSQL.18",
        program_files_dir: None,
        sub: "bin",
        exe: "psql.exe",
    },
    ProgramBin {
        display_prefix: "R for Windows",
        store_dir: "RProject.R",
        program_files_dir: None,
        sub: "bin",
        exe: "R.exe",
    },
    ProgramBin {
        display_prefix: "OpenVPN",
        store_dir: "OpenVPNTechnologies.OpenVPN",
        program_files_dir: Some("OpenVPN"),
        sub: "bin",
        exe: "openvpn.exe",
    },
    ProgramBin {
        display_prefix: "QEMU",
        store_dir: "SoftwareFreedomConservancy.QEMU",
        program_files_dir: Some("qemu"),
        sub: "",
        exe: "qemu-system-x86_64.exe",
    },
    ProgramBin {
        display_prefix: "MySQL Server ",
        store_dir: "Oracle.MySQL",
        program_files_dir: None,
        sub: "bin",
        exe: "mysql.exe",
    },
    ProgramBin {
        display_prefix: "GnuWin32: Make",
        store_dir: "GnuWin32.Make",
        program_files_dir: Some("GnuWin32"),
        sub: "bin",
        exe: "make.exe",
    },
    ProgramBin {
        display_prefix: "Maxima",
        store_dir: "MaximaTeam.Maxima",
        program_files_dir: None,
        sub: "bin",
        exe: "maxima.bat",
    },
    ProgramBin {
        display_prefix: "SWI-Prolog",
        store_dir: "SWI-Prolog.SWI-Prolog",
        program_files_dir: Some("swipl"),
        sub: "bin",
        exe: "swipl.exe",
    },
    ProgramBin {
        display_prefix: "7-Zip",
        store_dir: "7zip.7zip",
        program_files_dir: Some("7-Zip"),
        sub: "",
        exe: "7z.exe",
    },
    // 20-12, instalación real: «Ver versión» de Octave daba «no se reconoce».
    // Se registra como «Octave 11.3.0 (Local)» con su carpeta versionada en
    // `InstallLocation`; sus ejecutables están en `mingw64\bin`.
    ProgramBin {
        display_prefix: "Octave ",
        store_dir: "GNU.Octave",
        program_files_dir: None,
        sub: "mingw64\\bin",
        exe: "octave.exe",
    },
    ProgramBin {
        display_prefix: "AutoHotkey",
        store_dir: "AutoHotkey.AutoHotkey",
        program_files_dir: Some("AutoHotkey"),
        sub: "v2",
        exe: "AutoHotkey64.exe",
    },
    ProgramBin {
        display_prefix: "Oracle VirtualBox",
        store_dir: "Oracle.VirtualBox",
        program_files_dir: Some("Oracle\\VirtualBox"),
        sub: "",
        exe: "VBoxManage.exe",
    },
    // Git solo deja `git` en el PATH. Su `sh` hace falta para lo que lo busca
    // por su nombre, como las recetas de `just` (25-12).
    ProgramBin {
        display_prefix: "Git",
        store_dir: "Git.Git",
        program_files_dir: Some("Git"),
        sub: "bin",
        exe: "sh.exe",
    },
    // Su carpeta lleva la versión; se registra solo con el icono, que es sclang.
    ProgramBin {
        display_prefix: "SuperCollider",
        store_dir: "SuperCollider.SuperCollider",
        program_files_dir: None,
        sub: "",
        exe: "sclang.exe",
    },
    // LLVM, en silencio, no se añade al PATH (su instalador lo pregunta).
    ProgramBin {
        display_prefix: "LLVM",
        store_dir: "LLVM.LLVM",
        program_files_dir: Some("LLVM"),
        sub: "bin",
        exe: "clang.exe",
    },
];

/// Los que en «Aplicaciones instaladas» no dicen su carpeta ni su icono, y la
/// clave propia (en `HKLM\Software`) y el valor donde la dejan. Sin esto, al
/// cambiar o restablecer la carpeta propia dejaban de encontrarse (27-12).
#[cfg(any(windows, test))]
#[cfg_attr(not(windows), allow(dead_code))]
const OWN_KEYS: &[(&str, &str, &str)] = &[
    ("OpenVPN", "OpenVPN", ""),
    ("7-Zip", "7-Zip", "Path"),
    ("Oracle VirtualBox", r"Oracle\VirtualBox", "InstallDir"),
];

/// La carpeta de un programa: la que registró o, si no registró ninguna, la de
/// su clave propia, que lee `read(clave, valor)`.
#[cfg(any(windows, test))]
#[cfg_attr(not(windows), allow(dead_code))]
fn location_or_own_key(
    name: &str,
    location: String,
    read: &dyn Fn(&str, &str) -> Option<String>,
) -> String {
    if !location.trim().is_empty() {
        return location;
    }
    OWN_KEYS
        .iter()
        .find(|(prefix, _, _)| name.trim_start().starts_with(prefix))
        .and_then(|(_, key, value)| read(key, value))
        .unwrap_or_default()
}

/// Una entrada de «Aplicaciones instaladas»: nombre, `InstallLocation` y
/// `DisplayIcon` (sin el `,0` del final).
#[derive(Debug, Clone, Default)]
pub struct RegisteredProgram {
    pub name: String,
    pub location: String,
    pub icon: String,
}

/// Las carpetas que hay que añadir detrás del PATH, en el orden de
/// [`PROGRAM_BINS`] y sin repetir. `store_programs` es la carpeta `programas`
/// de la carpeta propia (si está activa) y `program_files` las de Program
/// Files. `is_file` se pasa para probarlo sin tocar el disco.
pub fn program_bin_dirs_from(
    registered: &[RegisteredProgram],
    store_programs: Option<&Path>,
    program_files: &[PathBuf],
    is_file: &dyn Fn(&Path) -> bool,
) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    for program in PROGRAM_BINS {
        let mut bases: Vec<PathBuf> = Vec::new();
        for entry in registered
            .iter()
            .filter(|entry| entry.name.trim_start().starts_with(program.display_prefix))
        {
            let location = entry
                .location
                .trim()
                .trim_matches('"')
                .trim_end_matches('\\');
            if !location.is_empty() {
                bases.push(PathBuf::from(location));
            }
            // Sin `InstallLocation` (OpenVPN, QEMU, SWI-Prolog, Maxima) queda
            // el icono: está en la raíz o en su `bin`.
            let icon = entry
                .icon
                .split(',')
                .next()
                .unwrap_or("")
                .trim()
                .trim_matches('"');
            if let Some(parent) = Path::new(icon).parent().filter(|_| !icon.is_empty()) {
                bases.push(parent.to_path_buf());
                if let Some(grand) = parent.parent() {
                    bases.push(grand.to_path_buf());
                }
            }
        }
        if let Some(store) = store_programs {
            bases.push(store.join(program.store_dir));
        }
        if let Some(name) = program.program_files_dir {
            bases.extend(program_files.iter().map(|base| base.join(name)));
        }
        let found = bases
            .into_iter()
            .map(|base| {
                if program.sub.is_empty() {
                    base
                } else {
                    base.join(program.sub)
                }
            })
            .find(|dir| is_file(&dir.join(program.exe)));
        if let Some(dir) = found {
            let key = dir
                .to_string_lossy()
                .trim_end_matches(['\\', '/'])
                .to_lowercase();
            if !dirs.iter().any(|known| {
                known
                    .to_string_lossy()
                    .trim_end_matches(['\\', '/'])
                    .to_lowercase()
                    == key
            }) {
                dirs.push(dir);
            }
        }
    }
    dirs
}

#[cfg(windows)]
fn registered_programs() -> Vec<RegisteredProgram> {
    use winreg::enums::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
    };
    use winreg::RegKey;
    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    let own_key = |key: &str, value: &str| {
        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(format!(r"Software\{key}"), KEY_READ | KEY_WOW64_64KEY)
            .and_then(|key| key.get_value::<String, _>(value))
            .ok()
    };
    let mut programs = Vec::new();
    for (hive, flags) in [
        (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_64KEY),
        (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_32KEY),
        (HKEY_CURRENT_USER, KEY_READ),
    ] {
        let Ok(uninstall) = RegKey::predef(hive).open_subkey_with_flags(UNINSTALL, flags) else {
            continue;
        };
        for name in uninstall.enum_keys().flatten() {
            let Ok(key) = uninstall.open_subkey_with_flags(&name, flags) else {
                continue;
            };
            let display: String = key.get_value("DisplayName").unwrap_or_default();
            if !PROGRAM_BINS
                .iter()
                .any(|program| display.trim_start().starts_with(program.display_prefix))
            {
                continue;
            }
            let location = key.get_value("InstallLocation").unwrap_or_default();
            programs.push(RegisteredProgram {
                location: location_or_own_key(&display, location, &own_key),
                name: display,
                icon: key.get_value("DisplayIcon").unwrap_or_default(),
            });
        }
    }
    programs
}

#[cfg(not(windows))]
fn registered_programs() -> Vec<RegisteredProgram> {
    Vec::new()
}

/// Recalcula las carpetas y las pone detrás del PATH de lo que lanza
/// WTerminal. Se llama al arrancar, al guardar Ajustes y cada vez que una
/// acción del panel instala o quita algo (`invalidate_detection_caches`).
pub fn refresh() {
    // Solo E2E: en un equipo que ya los tiene, la prueba de la cola necesita
    // programas que falten.
    let e2e_hidden = std::env::var("LTERMINAL_E2E_TESTING").as_deref() == Ok("1")
        && std::env::var("LTERMINAL_E2E_NO_PROGRAM_DIRS").as_deref() == Ok("1");
    if !cfg!(windows) || e2e_hidden {
        crate::process::set_extra_path_tail(Vec::new());
        return;
    }
    let store_programs = crate::process::extra_environment()
        .into_iter()
        .find(|(name, _)| name == "WTERMINAL_PROGRAMS")
        .map(|(_, value)| PathBuf::from(value));
    let program_files: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect();
    let dirs = program_bin_dirs_from(
        &registered_programs(),
        store_programs.as_deref(),
        &program_files,
        &|path: &Path| path.is_file(),
    );
    crate::process::set_extra_path_tail(
        dirs.iter()
            .map(|dir| dir.to_string_lossy().into_owned())
            .collect(),
    );
    crate::path_env::clear_which_cache();
}

// Las rutas de las pruebas son de Windows (barras invertidas, unidades).
#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn entry(name: &str, location: &str, icon: &str) -> RegisteredProgram {
        RegisteredProgram {
            name: name.into(),
            location: location.into(),
            icon: icon.into(),
        }
    }

    /// 20-12: Octave (carpeta versionada, registrada) y LLVM (por la carpeta
    /// propia) quedaban fuera del PATH y su «Ver versión» fallaba.
    #[test]
    fn octave_y_llvm_entran_por_su_registro_o_su_carpeta_propia() {
        let octave = r"C:\Users\u\AppData\Local\Programs\GNU Octave\Octave-11.3.0";
        let files = [
            format!(r"{octave}\mingw64\bin\octave.exe"),
            r"D:\wt\programas\LLVM.LLVM\bin\clang.exe".to_string(),
        ];
        let is_file = |path: &Path| files.iter().any(|file| Path::new(file) == path);
        let registered = vec![entry("Octave 11.3.0 (Local)", octave, "")];
        let dirs = program_bin_dirs_from(
            &registered,
            Some(Path::new(r"D:\wt\programas")),
            &[PathBuf::from(r"C:\Program Files")],
            &is_file,
        );
        assert_eq!(
            dirs,
            vec![
                PathBuf::from(format!(r"{octave}\mingw64\bin")),
                PathBuf::from(r"D:\wt\programas\LLVM.LLVM\bin"),
            ]
        );
    }

    #[test]
    fn encuentra_cada_programa_por_su_registro_su_carpeta_propia_o_program_files() {
        let files = [
            r"D:\wt\programas\MariaDB.Server\bin\mariadb.exe",
            r"D:\wt\programas\PostgreSQL.PostgreSQL.18\bin\psql.exe",
            r"D:\wt\programas\OpenVPNTechnologies.OpenVPN\bin\openvpn.exe",
            r"D:\wt\programas\SoftwareFreedomConservancy.QEMU\qemu-system-x86_64.exe",
            r"D:\wt\programas\SWI-Prolog.SWI-Prolog\bin\swipl.exe",
            r"C:\Program Files\MySQL\MySQL Server 8.4\bin\mysql.exe",
            r"C:\Program Files\7-Zip\7z.exe",
        ];
        let is_file = |path: &Path| files.iter().any(|file| Path::new(file) == path);
        let registered = vec![
            // Con `InstallLocation` y su barra final.
            entry("MariaDB 13.1 (x64)", r"D:\wt\programas\MariaDB.Server\", ""),
            // Sin `InstallLocation`: por el icono, que está en la raíz…
            entry(
                "QEMU",
                "",
                r"D:\wt\programas\SoftwareFreedomConservancy.QEMU\qemu-uninstall.exe",
            ),
            // …o en su `bin`.
            entry(
                "SWI-Prolog",
                "",
                r"D:\wt\programas\SWI-Prolog.SWI-Prolog\bin\swipl-win.exe",
            ),
            // En Program Files, fuera de la carpeta propia.
            entry(
                "MySQL Server 8.4",
                r"C:\Program Files\MySQL\MySQL Server 8.4\",
                "",
            ),
            // Un nombre que no es de la lista no entra.
            entry("MariaDB Connector", r"D:\otra\", ""),
        ];
        let dirs = program_bin_dirs_from(
            &registered,
            Some(Path::new(r"D:\wt\programas")),
            &[PathBuf::from(r"C:\Program Files")],
            &is_file,
        );
        let dirs: Vec<String> = dirs
            .iter()
            .map(|dir| dir.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            dirs,
            vec![
                r"D:\wt\programas\MariaDB.Server\bin",
                // PostgreSQL y OpenVPN sin entrada útil: por la carpeta propia.
                r"D:\wt\programas\PostgreSQL.PostgreSQL.18\bin",
                r"D:\wt\programas\OpenVPNTechnologies.OpenVPN\bin",
                r"D:\wt\programas\SoftwareFreedomConservancy.QEMU",
                r"C:\Program Files\MySQL\MySQL Server 8.4\bin",
                r"D:\wt\programas\SWI-Prolog.SWI-Prolog\bin",
                r"C:\Program Files\7-Zip",
            ]
        );
    }

    #[test]
    fn git_deja_su_sh_y_los_que_empiezan_igual_no() {
        let sh = r"C:\Program Files\Git\bin\sh.exe";
        let dirs = program_bin_dirs_from(
            &[
                entry("GitHub CLI", r"C:\Program Files\GitHub CLI", ""),
                entry("Git", r"C:\Program Files\Git\", ""),
            ],
            None,
            &[],
            &|path: &Path| path == Path::new(sh),
        );
        assert_eq!(dirs, vec![PathBuf::from(r"C:\Program Files\Git\bin")]);
    }

    #[test]
    fn supercollider_entra_por_el_icono_de_su_carpeta_con_version() {
        let dir = r"C:\Program Files\SuperCollider-3.14.1";
        let sclang = format!(r"{dir}\sclang.exe");
        let dirs = program_bin_dirs_from(
            &[entry("SuperCollider Version 3.14.1", "", &sclang)],
            Some(Path::new(r"D:\wt\programas")),
            &[PathBuf::from(r"C:\Program Files")],
            &|path: &Path| path == Path::new(&sclang),
        );
        assert_eq!(dirs, vec![PathBuf::from(dir)]);
    }

    #[test]
    fn el_que_no_registra_su_carpeta_la_dice_en_su_clave() {
        let read = |key: &str, value: &str| Some(format!(r"E:\p\{key}|{value}"));
        for (name, expected) in [
            ("OpenVPN", r"E:\p\OpenVPN|"),
            ("7-Zip 26.06 (x64 edition)", r"E:\p\7-Zip|Path"),
            (
                "Oracle VirtualBox 7.2.24",
                r"E:\p\Oracle\VirtualBox|InstallDir",
            ),
            ("QEMU", ""),
        ] {
            assert_eq!(location_or_own_key(name, String::new(), &read), expected);
        }
        // La que registró manda, y sin clave no hay nada que añadir.
        assert_eq!(
            location_or_own_key("OpenVPN", "D:\\a".into(), &read),
            "D:\\a"
        );
        assert_eq!(
            location_or_own_key("OpenVPN", String::new(), &|_, _| None),
            ""
        );
        for (prefix, _, _) in OWN_KEYS {
            assert!(PROGRAM_BINS
                .iter()
                .any(|program| program.display_prefix == *prefix));
        }
    }

    #[test]
    fn sin_su_ejecutable_una_carpeta_no_entra() {
        let registered = vec![entry(
            "R for Windows 4.6.2",
            r"D:\wt\programas\RProject.R\",
            "",
        )];
        let dirs = program_bin_dirs_from(
            &registered,
            Some(Path::new(r"D:\wt\programas")),
            &[],
            &|_: &Path| false,
        );
        assert!(dirs.is_empty());
    }
}
