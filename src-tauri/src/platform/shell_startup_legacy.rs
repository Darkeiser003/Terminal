//! Lo que las versiones anteriores añadían al arranque de las shells para
//! pintar el banner en las consolas traspasadas (un bloque entre marcas en sus
//! archivos y un paso en el AutoRun de cmd), y cómo se quita. Ahora lo escribe el
//! servidor de traspaso (`handoff_banner`) y las shells no se tocan.

/// Comienzo y fin del bloque.
const BLOCK_START: &str = "# >>> WTerminal: banner en consolas traspasadas (no editar) >>>";
const BLOCK_END: &str = "# <<< WTerminal: banner <<<";
/// Comienzo y fin del paso del AutoRun, que es de una sola línea.
const STEP_START: &str = "(if exist ";
const STEP_END: &str = "banner --if-adopted --label cmd.exe)";

/// El texto sin el bloque, como estaba.
pub fn without_block(text: &str) -> String {
    let Some(start) = text.find(BLOCK_START) else {
        return text.to_string();
    };
    let Some(length) = text[start..].find(BLOCK_END) else {
        return text.to_string();
    };
    let after = &text[start + length + BLOCK_END.len()..];
    let after = after
        .strip_prefix("\r\n")
        .or_else(|| after.strip_prefix('\n'))
        .unwrap_or(after);
    let before = text[..start].trim_end_matches(['\r', '\n', ' ']);
    if before.is_empty() {
        return after.to_string();
    }
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let after = if after.trim().is_empty() { "" } else { after };
    format!("{before}{newline}{after}")
}

/// El AutoRun sin el paso, como estaba.
pub fn autorun_without(value: &str) -> String {
    let Some(end) = value.find(STEP_END) else {
        return value.to_string();
    };
    let Some(start) = value[..end].rfind(STEP_START) else {
        return value.to_string();
    };
    let before = value[..start].trim_end();
    let before = before.strip_suffix('&').unwrap_or(before).trim_end();
    let after = value[end + STEP_END.len()..].trim_start();
    let after = after.strip_prefix('&').unwrap_or(after).trim_start();
    match (before.is_empty(), after.is_empty()) {
        (true, _) => after.to_string(),
        (false, true) => before.to_string(),
        (false, false) => format!("{before} & {after}"),
    }
}

#[cfg(windows)]
pub use system::*;

#[cfg(windows)]
mod system {
    use super::*;
    use crate::platform::registry_hive::Hive;
    use std::io::ErrorKind;
    use std::path::{Component, Path, PathBuf, Prefix};
    use std::time::Duration;

    const AUTORUN_KEY: &str = r"Software\Microsoft\Command Processor";
    const AUTORUN: &str = "AutoRun";
    /// Los archivos con el bloque: cada uno, con `creado|…` si lo creó WTerminal.
    const FILES: &str = r"Software\WTerminal\Handoff\BannerFiles";
    /// Las distribuciones de WSL del usuario.
    const DISTROS: &str = r"Software\Microsoft\Windows\CurrentVersion\Lxss";
    /// Lo que se espera a un archivo: abrir uno de WSL arranca su distribución.
    const PATIENCE: Duration = Duration::from_secs(20);

    /// Las marcas que dejaba cada consola adoptada.
    fn markers() -> PathBuf {
        dirs::data_local_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("WTerminal")
            .join("handoff")
    }

    /// Al arrancar y al desinstalar. Un archivo al que ahora no se llega (una
    /// distribución de WSL que no arranca) se queda apuntado para la próxima.
    pub fn undo_at_startup() {
        undo(&Hive::system(), PATIENCE);
        let _ = std::fs::remove_dir_all(markers());
    }

    /// Quita el paso de cmd y el bloque de cada archivo apuntado.
    pub fn undo(hive: &Hive, patience: Duration) {
        if let Some(current) = hive.user_value(AUTORUN_KEY, AUTORUN) {
            let clean = autorun_without(&current);
            if clean.trim().is_empty() && clean != current {
                hive.delete_value(AUTORUN_KEY, AUTORUN);
            } else if clean != current {
                if let Err(error) = hive.replace_text(AUTORUN_KEY, AUTORUN, &clean) {
                    log_warn!(
                        "No se pudo quitar el paso del banner del AutoRun de cmd",
                        serde_json::json!({ "error": error })
                    );
                }
            }
        }
        for file in hive.value_names(FILES) {
            let created = hive
                .user_value(FILES, &file)
                .is_some_and(|state| state.starts_with("creado"));
            let path = PathBuf::from(&file);
            if distro_removed(hive, &path) || clean_in_time(path, created, patience) {
                hive.delete_value(FILES, &file);
                log_info!(
                    "Quitado el paso del banner del arranque de una shell",
                    serde_json::json!({ "file": file })
                );
            }
        }
        hive.prune(r"Software\WTerminal", r"Handoff\BannerFiles");
    }

    fn clean_in_time(file: PathBuf, created: bool, patience: Duration) -> bool {
        let (sender, receiver) = std::sync::mpsc::channel();
        let cleaning = std::thread::Builder::new()
            .name("shell-startup-legacy".into())
            .spawn(move || {
                let _ = sender.send(clean_file(&file, created));
            });
        cleaning.is_ok() && receiver.recv_timeout(patience).unwrap_or(false)
    }

    /// Quita el bloque de un archivo, y el archivo si lo creó WTerminal y no
    /// tiene nada más. `false` si hay que volver a intentarlo.
    fn clean_file(file: &Path, created: bool) -> bool {
        let bytes = match std::fs::read(file) {
            Ok(bytes) => bytes,
            // Ya no está. Si es de una unidad o de una distribución, tiene que
            // verse su raíz: puede que solo esté apagada.
            Err(error) => {
                return error.kind() == ErrorKind::NotFound
                    && file.ancestors().last().is_some_and(Path::is_dir)
            }
        };
        // El bloque se escribía en UTF-8.
        let Ok(text) = String::from_utf8(bytes) else {
            return true;
        };
        let clean = without_block(&text);
        if clean == text {
            true
        } else if created && clean.trim().is_empty() {
            std::fs::remove_file(file).is_ok()
        } else {
            std::fs::write(file, clean).is_ok()
        }
    }

    /// La distribución de WSL en la que está un archivo.
    fn distro(file: &Path) -> Option<String> {
        let Component::Prefix(prefix) = file.components().next()? else {
            return None;
        };
        match prefix.kind() {
            Prefix::UNC(server, share) => {
                let server = server.to_string_lossy().to_lowercase();
                ["wsl.localhost", "wsl$"]
                    .contains(&server.as_str())
                    .then(|| share.to_string_lossy().into_owned())
            }
            _ => None,
        }
    }

    /// Si un archivo era de una distribución que ya no está instalada.
    fn distro_removed(hive: &Hive, file: &Path) -> bool {
        distro(file).is_some_and(|name| {
            !hive.subkeys(DISTROS).iter().any(|id| {
                hive.user_value(&format!(r"{DISTROS}\{id}"), "DistributionName")
                    .is_some_and(|installed| installed.eq_ignore_ascii_case(&name))
            })
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::platform::registry_hive::TestHive;

        const SOON: Duration = Duration::from_secs(5);
        const STEP: &str = r#"(if exist "C:\d\*.pending" start "" /b /wait "C:\w\wterminal.exe" banner --if-adopted --label cmd.exe)"#;

        fn block(newline: &str) -> String {
            [
                BLOCK_START,
                "for __wt in '/c/d'/*.pending; do break; done",
                BLOCK_END,
                "",
            ]
            .join(newline)
        }

        #[test]
        fn cada_archivo_vuelve_a_como_estaba() {
            let test = TestHive::new();
            let folder = tempfile::tempdir().unwrap();
            let mut files = Vec::new();
            for (name, state, text, expected) in [
                (
                    ".bashrc",
                    "existia|Git Bash",
                    format!("alias ll='ls -l'\n\n{}", block("\n")),
                    Some("alias ll='ls -l'\n"),
                ),
                (
                    "profile.ps1",
                    "existia|PowerShell 7",
                    format!("$x = 1\r\n\r\n{}", block("\r\n")),
                    Some("$x = 1\r\n"),
                ),
                (".zshrc", "creado|Git Bash (zsh)", block("\n"), None),
                // Lo creó WTerminal, pero el usuario ha añadido lo suyo.
                (
                    "config.fish",
                    "creado|Git Bash (fish)",
                    format!("{}set x 1\n", block("\n")),
                    Some("set x 1\n"),
                ),
                // El usuario ya quitó el bloque.
                (
                    "rc.elv",
                    "existia|Elvish",
                    "use str\n".to_string(),
                    Some("use str\n"),
                ),
            ] {
                let file = folder.path().join(name);
                std::fs::write(&file, text).unwrap();
                test.hive
                    .put(FILES, &file.to_string_lossy(), state)
                    .unwrap();
                files.push((file, expected));
            }
            let missing = folder.path().join("borrado.nu");
            test.hive
                .put(FILES, &missing.to_string_lossy(), "existia|Nushell")
                .unwrap();
            undo(&test.hive, SOON);
            for (file, expected) in files {
                assert_eq!(
                    std::fs::read_to_string(&file).ok().as_deref(),
                    expected,
                    "{}",
                    file.display()
                );
            }
            // No queda nada apuntado.
            assert!(!test.hive.user_exists(r"Software\WTerminal\Handoff"));
        }

        #[test]
        fn un_archivo_al_que_no_se_llega_espera_a_la_proxima_vez() {
            let test = TestHive::new();
            let unreachable = r"\\wsl.localhost\no-existe-7f3a\home\u\.bashrc";
            let installed = format!(r"{DISTROS}\{{1}}");
            test.hive
                .put(&installed, "DistributionName", "no-existe-7f3a")
                .unwrap();
            test.hive
                .put(FILES, unreachable, "existia|WSL no-existe-7f3a")
                .unwrap();
            undo(&test.hive, SOON);
            assert_eq!(test.hive.value_names(FILES), [unreachable]);
            // Si se desinstala la distribución, se olvida.
            test.hive.delete_tree(&installed);
            undo(&test.hive, SOON);
            assert!(!test.hive.user_exists(FILES));
        }

        #[test]
        fn el_autorun_conserva_lo_de_los_demas_y_su_tipo() {
            let clink = r#""%LOCALAPPDATA%\clink\clink.bat" inject --autorun"#;
            let test = TestHive::new();
            test.put_expandable(AUTORUN_KEY, AUTORUN, &format!("{clink} & {STEP}"));
            undo(&test.hive, SOON);
            assert_eq!(
                test.hive.user_value(AUTORUN_KEY, AUTORUN).as_deref(),
                Some(clink)
            );
            assert!(test.is_expandable(AUTORUN_KEY, AUTORUN));
            // Solo estaba lo nuestro: no queda un AutoRun vacío.
            test.hive.put(AUTORUN_KEY, AUTORUN, STEP).unwrap();
            undo(&test.hive, SOON);
            assert_eq!(test.hive.user_value(AUTORUN_KEY, AUTORUN), None);
            // Sin nada nuestro no se toca.
            test.hive.put(AUTORUN_KEY, AUTORUN, "chcp 65001").unwrap();
            let before = test.user_dump();
            undo(&test.hive, SOON);
            assert_eq!(test.user_dump(), before);
        }

        #[test]
        fn los_archivos_de_wsl_se_reconocen() {
            for (file, expected) in [
                (r"\\wsl.localhost\Ubuntu\home\u\.bashrc", Some("Ubuntu")),
                (r"\\wsl$\Debian\root\.zshrc", Some("Debian")),
                (r"C:\Users\u\.bashrc", None),
                (r"\\servidor\wsl\.bashrc", None),
            ] {
                assert_eq!(distro(Path::new(file)).as_deref(), expected, "{file}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: &str = r#"(if exist "C:\d\*.pending" start "" /b /wait "C:\w\wterminal.exe" banner --if-adopted --label cmd.exe)"#;

    #[test]
    fn el_paso_del_autorun_se_quita_este_donde_este() {
        let clink = r#""C:\clink\clink.bat" inject --autorun --profile ~\clink"#;
        for (value, expected) in [
            (format!("{clink} & {STEP}"), clink),
            (format!("{STEP} & {clink}"), clink),
            (STEP.to_string(), ""),
            (clink.to_string(), clink),
        ] {
            assert_eq!(autorun_without(&value), expected, "{value}");
        }
        assert_eq!(
            autorun_without(&format!("chcp 65001 & {STEP} & {clink}")),
            format!("chcp 65001 & {clink}")
        );
        // Un paso a medias no es el nuestro.
        assert_eq!(autorun_without(STEP_END), STEP_END);
    }

    #[test]
    fn un_bloque_sin_final_no_se_toca() {
        let text = format!("x\n{BLOCK_START}\ny\n");
        assert_eq!(without_block(&text), text);
        assert_eq!(without_block("x\n"), "x\n");
    }

    #[test]
    fn lo_de_despues_del_bloque_se_conserva() {
        let text = format!("a\n\n{BLOCK_START}\npaso\n{BLOCK_END}\n\nb\n");
        assert_eq!(without_block(&text), "a\n\nb\n");
    }
}
