use std::path::{Path, PathBuf};

use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY};
use winreg::RegKey;

const REGISTRY_PATH_KEYS: [&str; 2] = [
    r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
    r"HKCU\Environment",
];

pub(super) fn find_executable(command: &str, path_value: &str) -> Option<PathBuf> {
    if command.is_empty() || command.contains(['\0', '\r', '\n']) {
        return None;
    }
    let command_path = Path::new(command);
    let explicit = command.contains('\\') || command.contains('/') || command_path.is_absolute();
    let directories: Vec<PathBuf> = if explicit {
        vec![PathBuf::new()]
    } else {
        std::iter::once(PathBuf::from("."))
            .chain(
                path_value
                    .split(';')
                    .filter(|entry| !entry.trim().is_empty())
                    .map(|entry| PathBuf::from(entry.trim().trim_matches('"'))),
            )
            .collect()
    };
    let has_extension = command_path.extension().is_some();
    let pathext = std::env::var("PATHEXT")
        .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD;.VBS;.VBE;.JS;.JSE;.WSF;.WSH;.MSC".into());
    let extensions: Vec<&str> = if has_extension {
        vec![""]
    } else {
        pathext
            .split(';')
            .filter(|extension| !extension.trim().is_empty())
            .collect()
    };
    for directory in directories {
        let base = if explicit {
            command_path.to_path_buf()
        } else {
            directory.join(command)
        };
        if has_extension && base.is_file() {
            return Some(base);
        }
        if !has_extension {
            for extension in &extensions {
                let candidate = base.with_extension(extension.trim_start_matches('.'));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod executable_tests {
    use super::*;

    #[test]
    fn busca_en_el_path_sin_lanzar_where() {
        let dir = tempfile::tempdir().unwrap();
        let executable = dir.path().join("winslim-probe.cmd");
        std::fs::write(&executable, "@echo off").unwrap();
        let path = dir.path().to_string_lossy().into_owned();
        assert_eq!(
            find_executable("winslim-probe", &path)
                .map(|path| path.to_string_lossy().to_ascii_lowercase()),
            Some(executable.to_string_lossy().to_ascii_lowercase())
        );
    }

    #[test]
    fn rechaza_nombres_con_saltos_de_linea() {
        assert!(find_executable("bad\nname", "C:\\Windows\\System32").is_none());
    }
}

pub(super) fn persistent_path_entries() -> Vec<String> {
    let mut entries: Vec<String> = REGISTRY_PATH_KEYS
        .iter()
        .filter_map(|key| query_registry_path(key))
        .flat_map(|value| {
            expand_env_vars(&value)
                .split(';')
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .map(|entry| entry.trim().to_string())
        .filter(|entry| !entry.is_empty())
        .collect();

    // App Installer (winget) y muchos alias de ejecución de Microsoft Store
    // viven aquí aunque Windows no lo haya incluido en el PATH persistente
    // de la sesión que lanzó la aplicación. Incorporarlo al PATH del proceso
    // permite que las sondas y las acciones de instalación usen el mismo
    // ejecutable que el usuario tiene instalado.
    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
        let windows_apps = PathBuf::from(local_app_data).join("Microsoft\\WindowsApps");
        if windows_apps.is_dir() {
            entries.push(windows_apps.to_string_lossy().into_owned());
        }
    }
    entries
}

/// Las variables de máquina y de usuario (en ese orden: la de usuario gana)
/// que el proceso aún no tiene. 20-12: el instalador de Swift crea
/// `MIMALLOC_DISABLE_REDIRECT` en el usuario y, sin ella, `swift` no
/// arranca; las pestañas nuevas no la veían hasta reiniciar WTerminal.
pub(super) fn persistent_new_variables() -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for key in REGISTRY_PATH_KEYS {
        let (root, relative) = match key.strip_prefix("HKLM\\") {
            Some(relative) => (RegKey::predef(HKEY_LOCAL_MACHINE), relative),
            None => (
                RegKey::predef(HKEY_CURRENT_USER),
                key.trim_start_matches("HKCU\\"),
            ),
        };
        let Ok(subkey) = root.open_subkey_with_flags(relative, KEY_READ | KEY_WOW64_64KEY) else {
            continue;
        };
        for (name, _) in subkey.enum_values().flatten() {
            if name.is_empty()
                || name.eq_ignore_ascii_case("Path")
                || lookup_env_ignore_case(&name).is_some()
            {
                continue;
            }
            let Ok(raw) = subkey.get_value::<String, _>(&name) else {
                continue;
            };
            let value = expand_env_vars(&raw);
            if value.is_empty() || value.contains(['\0', '\r', '\n']) {
                continue;
            }
            found.retain(|(known, _)| !known.eq_ignore_ascii_case(&name));
            found.push((name, value));
        }
    }
    found
}

fn query_registry_path(key: &str) -> Option<String> {
    let (root, relative) = if let Some(relative) = key.strip_prefix("HKLM\\") {
        (RegKey::predef(HKEY_LOCAL_MACHINE), relative)
    } else {
        let relative = key.strip_prefix("HKCU\\")?;
        (RegKey::predef(HKEY_CURRENT_USER), relative)
    };
    let subkey = root
        .open_subkey_with_flags(relative, KEY_READ | KEY_WOW64_64KEY)
        .ok()?;
    subkey.get_value::<String, _>("Path").ok()
}

/// Cambia los `%NOMBRE%` de un texto por su valor.
pub(crate) fn expand_env_vars(value: &str) -> String {
    expand_env_vars_with(value, &|name| lookup_env(name, 2))
}

/// Una variable del proceso o, si no está, la del registro: la que Windows
/// da a los procesos nuevos. El instalador de Haxe pone `%HAXEPATH%` en el
/// PATH de máquina y crea `HAXEPATH` después de arrancar WTerminal; sin el
/// registro la entrada quedaba literal y `haxe` no se encontraba nunca
/// (28-11, VM nueva). Un valor del registro puede llevar otras `%VAR%`: se
/// expanden también, con un límite para que dos que se nombran no se repitan.
fn lookup_env(name: &str, depth: u8) -> Option<String> {
    lookup_env_ignore_case(name).or_else(|| {
        let raw = registry_env(name)?;
        Some(if depth > 0 && raw.contains('%') {
            expand_env_vars_with(&raw, &|inner| lookup_env(inner, depth - 1))
        } else {
            raw
        })
    })
}

/// Primero la del usuario y luego la del equipo, como Windows.
fn registry_env(name: &str) -> Option<String> {
    if name.is_empty() {
        return None;
    }
    [
        (HKEY_CURRENT_USER, "Environment"),
        (
            HKEY_LOCAL_MACHINE,
            r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
        ),
    ]
    .into_iter()
    .find_map(|(root, path)| {
        RegKey::predef(root)
            .open_subkey_with_flags(path, KEY_READ | KEY_WOW64_64KEY)
            .ok()?
            .get_value::<String, _>(name)
            .ok()
            .filter(|value| !value.is_empty())
    })
}

fn expand_env_vars_with(value: &str, lookup: &dyn Fn(&str) -> Option<String>) -> String {
    let mut output = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find('%') {
        output.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) => {
                let name = &after[..end];
                match lookup(name) {
                    Some(resolved) => output.push_str(&resolved),
                    None => {
                        output.push('%');
                        output.push_str(name);
                        output.push('%');
                    }
                }
                rest = &after[end + 1..];
            }
            None => {
                output.push('%');
                output.push_str(after);
                return output;
            }
        }
    }
    output.push_str(rest);
    output
}

fn lookup_env_ignore_case(name: &str) -> Option<String> {
    std::env::vars()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conserva_variables_desconocidas() {
        std::env::set_var("WINSLIM_TEST_ROOT", r"C:\Test");
        assert_eq!(
            expand_env_vars(r"%WINSLIM_TEST_ROOT%\bin;%NO_EXISTE_SEGURO%\y"),
            r"C:\Test\bin;%NO_EXISTE_SEGURO%\y"
        );
        std::env::remove_var("WINSLIM_TEST_ROOT");
    }

    #[test]
    fn un_porcentaje_suelto_no_rompe_la_expansion() {
        assert_eq!(expand_env_vars(r"C:\100%"), r"C:\100%");
    }

    #[test]
    fn una_variable_del_registro_entra_en_el_path_aunque_el_proceso_no_la_tenga() {
        // 28-11: `%HAXEPATH%` en el PATH de máquina, con HAXEPATH creada tras
        // arrancar la app. El buscador simula el registro.
        let registry = |name: &str| match name.to_ascii_uppercase().as_str() {
            "HAXEPATH" => Some(r"D:\entornos\programas\HaxeFoundation.Haxe\haxe".to_string()),
            _ => None,
        };
        assert_eq!(
            expand_env_vars_with(r"C:\x;%HAXEPATH%;%NO_EXISTE_SEGURO%", &registry),
            r"C:\x;D:\entornos\programas\HaxeFoundation.Haxe\haxe;%NO_EXISTE_SEGURO%"
        );
        // Una variable que no está en ningún sitio sigue igual.
        assert_eq!(registry_env("WTERMINAL_VARIABLE_QUE_NO_EXISTE_2811"), None);
        assert_eq!(lookup_env("WTERMINAL_VARIABLE_QUE_NO_EXISTE_2811", 2), None);
        // Las del equipo de siempre se encuentran (SystemRoot está en ambos).
        assert!(lookup_env("SystemRoot", 2).is_some());
    }
}
