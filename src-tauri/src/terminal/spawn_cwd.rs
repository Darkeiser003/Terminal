//! Con qué directorio se lanza el proceso de una pestaña nueva.
//!
//! Port de `electron/main/spawnCwd.js`.
//!
//! Cada shell traduce sola el directorio del proceso a su propia convención
//! (cmd y PowerShell lo usan tal cual, Git Bash lo ve como `/c/...`, WSL como
//! `/mnt/c/...`), así que heredar la carpeta es simplemente lanzar el pty ahí.
//! No hace falta escribir ningún `cd` en la terminal. Solo una carpeta de
//! dentro de la distro, que no puede ser la del proceso, va con `wsl --cd`.

use std::path::{Path, PathBuf};

use crate::environments::{Environment, Transport};
use crate::terminal::shell_paths::to_wsl_path;

/// Devuelve el directorio heredado si de verdad sirve para este entorno, o
/// `None` para que el llamante caiga al home:
///   - los contenedores y los dispositivos ADB no comparten el sistema de
///     archivos del host (Docker monta una carpeta fija en `/workspace`),
///   - las rutas UNC (`\\wsl$\...`, unidades de red) no valen como directorio
///     actual: cmd.exe no las admite y CreateProcess puede fallar,
///   - y la carpeta tiene que existir todavía.
pub fn usable_spawn_cwd(candidate: Option<&Path>, env: &Environment) -> Option<PathBuf> {
    let candidate = candidate?;
    if candidate.as_os_str().is_empty() {
        return None;
    }
    if matches!(env.transport, Transport::Docker | Transport::Android) {
        return None;
    }
    if candidate.to_string_lossy().starts_with("\\\\") {
        return None;
    }
    if candidate.is_dir() {
        Some(candidate.to_path_buf())
    } else {
        None
    }
}

/// La carpeta de dentro de la distro, si `candidate` es suya
/// (`\\wsl$\Ubuntu\home\ana`). Si ya no existe, WSL lo dice y abre en `/`.
fn folder_in_distro(candidate: Option<&Path>, env: &Environment) -> Option<String> {
    if env.transport != Transport::Wsl {
        return None;
    }
    let candidate = candidate?.to_str()?;
    let inside = [r"\\wsl$\", r"\\wsl.localhost\"]
        .iter()
        .find_map(|host| candidate.strip_prefix(host))?
        .strip_prefix(env.distro.as_deref()?)?;
    (inside.is_empty() || inside.starts_with('\\')).then(|| to_wsl_path(candidate))
}

/// Añade a `wsl.exe -d <distro> …` la carpeta de la distro en la que empezar.
/// Dice si lo ha hecho.
pub fn insert_wsl_folder(
    args: &mut Vec<String>,
    candidate: Option<&Path>,
    env: &Environment,
) -> bool {
    let Some(folder) = folder_in_distro(candidate, env) else {
        return false;
    };
    if args.first().map(String::as_str) != Some("-d") || args.len() < 2 {
        return false;
    }
    args.splice(2..2, ["--cd".to_string(), folder]);
    true
}

/// Directorio definitivo: el heredado si sirve, el propio del entorno (Docker
/// monta el home del usuario) y, como último recurso, la carpeta personal.
pub fn resolve_spawn_cwd(candidate: Option<&Path>, env: &Environment, home_cwd: &Path) -> PathBuf {
    usable_spawn_cwd(candidate, env)
        .or_else(|| env.initial_host_cwd.as_ref().map(PathBuf::from))
        .unwrap_or_else(|| home_cwd.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::environments::ShellKind;

    fn env_with(transport: Transport) -> Environment {
        Environment {
            transport,
            exe: "/bin/sh".into(),
            ..Environment::new("x", "x", ShellKind::Bash, "/bin/sh", &[])
        }
    }

    #[test]
    fn una_carpeta_existente_se_hereda() {
        let dir = tempfile::tempdir().unwrap();
        let env = env_with(Transport::Native);
        assert_eq!(
            usable_spawn_cwd(Some(dir.path()), &env).as_deref(),
            Some(dir.path())
        );
    }

    #[test]
    fn una_carpeta_que_ya_no_existe_no_se_hereda() {
        let env = env_with(Transport::Native);
        let inexistente = std::env::temp_dir().join("carpeta-que-no-existe-lterminal");
        assert_eq!(usable_spawn_cwd(Some(&inexistente), &env), None);
    }

    #[test]
    fn los_contenedores_y_los_dispositivos_no_heredan_el_host() {
        let dir = tempfile::tempdir().unwrap();
        for transport in [Transport::Docker, Transport::Android] {
            assert_eq!(
                usable_spawn_cwd(Some(dir.path()), &env_with(transport)),
                None
            );
        }
    }

    #[test]
    fn una_ruta_unc_no_vale_como_directorio_actual() {
        let env = env_with(Transport::Native);
        assert_eq!(
            usable_spawn_cwd(Some(Path::new(r"\\wsl$\Ubuntu\home")), &env),
            None
        );
    }

    #[test]
    fn una_carpeta_de_la_misma_distro_va_con_wsl_cd() {
        let mut env = env_with(Transport::Wsl);
        env.distro = Some("Ubuntu".into());
        let args = |candidate: &str, env: &Environment| {
            let mut args: Vec<String> = ["-d", "Ubuntu", "--", "bash", "-i"]
                .map(String::from)
                .into();
            let added = insert_wsl_folder(&mut args, Some(Path::new(candidate)), env);
            assert_eq!(added, args.len() == 7);
            args.join(" ")
        };
        for host in ["wsl$", "wsl.localhost"] {
            assert_eq!(
                args(&format!(r"\\{host}\Ubuntu\home\ana maría"), &env),
                "-d Ubuntu --cd /home/ana maría -- bash -i"
            );
            assert_eq!(
                args(&format!(r"\\{host}\Ubuntu"), &env),
                "-d Ubuntu --cd / -- bash -i"
            );
        }
        // Otra distro, aunque empiece igual, otro equipo y una carpeta de Windows.
        for other in [
            r"\\wsl$\Ubuntu-22.04\home",
            r"\\wsl$\Debian\home",
            r"\\nas\Ubuntu\home",
            r"C:\Users",
        ] {
            assert_eq!(args(other, &env), "-d Ubuntu -- bash -i", "{other}");
        }
        env.transport = Transport::Native;
        assert_eq!(args(r"\\wsl$\Ubuntu\home", &env), "-d Ubuntu -- bash -i");
    }

    #[test]
    fn sin_candidato_util_manda_el_directorio_propio_del_entorno() {
        let mut env = env_with(Transport::Docker);
        env.initial_host_cwd = Some("/workspace".into());
        let home = Path::new("/home/usuario");
        assert_eq!(
            resolve_spawn_cwd(Some(Path::new("/tmp")), &env, home),
            PathBuf::from("/workspace")
        );
    }

    #[test]
    fn sin_nada_util_se_cae_al_home() {
        let env = env_with(Transport::Native);
        let home = std::env::temp_dir();
        assert_eq!(resolve_spawn_cwd(None, &env, &home), home);
    }
}
