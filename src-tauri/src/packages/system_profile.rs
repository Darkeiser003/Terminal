//! Cómo se instala software en un Linux que no se conoce de antemano.
//!
//! El catálogo no tiene una entrada por distribución (21-12, Romen: «no lo
//! pienses por ser kali o bazzite o fedora, piénsalo por stores, repos,
//! permisos»). Clasifica el sistema por lo que se puede comprobar en él:
//!
//! - **Gestor de paquetes**: una tabla de gestores como datos
//!   ([`LINUX_MANAGERS`]). Se elige por la familia que declara
//!   `/etc/os-release` (`ID` e `ID_LIKE`: Kali y Mint dicen «debian», Bazzite
//!   «fedora», SteamOS y CachyOS «arch»), y si no hay familia conocida, por el
//!   primero que exista. Un gestor nuevo es una fila más, no código nuevo.
//! - **Nombres de paquete**: cada gestor usa su columna del catálogo, la de
//!   su familia (`rpm-ostree` y `yum` leen la de `dnf`) y por último
//!   `default`.
//! - **Permisos**: el catálogo escribe `sudo`; en un sistema sin sudo se
//!   cambia por lo que haya (root directo, doas, run0 o pkexec).
//! - **Raíz de solo lectura**: en los sistemas de imagen (ostree, raíz
//!   montada `ro`) el gestor del sistema no puede instalar o lo pierde en la
//!   siguiente actualización. Ahí se prefiere un store de usuario (Homebrew)
//!   y, si no lo hay, se avisa de lo que va a pasar.

/// Las órdenes de un gestor. `remove_core` es el desinstalar SIN respuesta
/// automática, para paquetes de los que cuelga medio sistema (bash): el
/// gestor pregunta y lista lo que se llevaría por delante.
pub struct PkgCommands {
    pub install: &'static str,
    pub update: &'static str,
    pub update_one: &'static str,
    pub remove: &'static str,
    pub remove_core: Option<&'static str>,
}

/// Un gestor de paquetes del sistema.
pub struct LinuxManager {
    /// Nombre con el que lo conoce el resto del programa (`apt`, `xbps`…).
    pub id: &'static str,
    /// El ejecutable que dice que está.
    pub probe: &'static str,
    /// Valores de `ID`/`ID_LIKE` de os-release cuyo gestor nativo es este.
    pub families: &'static [&'static str],
    /// Otra columna de nombres de paquete que sirve tal cual (rpm-ostree
    /// instala RPM de Fedora: los nombres son los de dnf).
    pub names_like: Option<&'static str>,
    /// Refrescar los índices antes de instalar. Se usa donde la orden de
    /// instalar no lo hace sola y un sistema recién creado no los tiene
    /// (WSL, contenedores).
    pub refresh: Option<&'static str>,
    /// Gestor de sistemas de imagen: lo instalado se aplica en el siguiente
    /// arranque. Solo se elige si el sistema dice que es de imagen.
    pub image_based: bool,
    pub commands: PkgCommands,
}

/// Los gestores conocidos, en orden de preferencia cuando la familia no
/// decide. Las órdenes llevan `sudo` y se adaptan con [`apply_privilege`].
#[rustfmt::skip]
pub static LINUX_MANAGERS: &[LinuxManager] = &[
    LinuxManager {
        id: "apt", probe: "apt", families: &["debian", "ubuntu"], names_like: None,
        refresh: Some("sudo apt update"), image_based: false,
        commands: PkgCommands {
            install: "sudo apt install -y",
            update: "sudo apt update && sudo apt upgrade -y",
            update_one: "sudo apt install -y --only-upgrade",
            remove: "sudo apt remove -y",
            remove_core: Some("sudo apt remove"),
        },
    },
    LinuxManager {
        id: "dnf", probe: "dnf", families: &["fedora", "rhel", "centos"], names_like: None,
        refresh: None, image_based: false,
        commands: PkgCommands {
            install: "sudo dnf install -y",
            update: "sudo dnf upgrade -y",
            update_one: "sudo dnf upgrade -y",
            remove: "sudo dnf remove -y",
            remove_core: Some("sudo dnf remove"),
        },
    },
    LinuxManager {
        id: "pacman", probe: "pacman", families: &["arch"], names_like: None,
        refresh: None, image_based: false,
        commands: PkgCommands {
            install: "sudo pacman -S --noconfirm",
            update: "sudo pacman -Syu --noconfirm",
            update_one: "sudo pacman -S --noconfirm",
            remove: "sudo pacman -Rs --noconfirm",
            remove_core: Some("sudo pacman -Rs"),
        },
    },
    LinuxManager {
        id: "zypper", probe: "zypper", families: &["suse", "opensuse"], names_like: None,
        refresh: None, image_based: false,
        commands: PkgCommands {
            install: "sudo zypper install -y",
            update: "sudo zypper update -y",
            update_one: "sudo zypper update -y",
            remove: "sudo zypper remove -y",
            remove_core: Some("sudo zypper remove"),
        },
    },
    LinuxManager {
        id: "apk", probe: "apk", families: &["alpine"], names_like: None,
        refresh: Some("sudo apk update"), image_based: false,
        commands: PkgCommands {
            install: "sudo apk add",
            update: "sudo apk update && sudo apk upgrade",
            update_one: "sudo apk upgrade",
            remove: "sudo apk del",
            remove_core: Some("sudo apk del"),
        },
    },
    // Void Linux. `-S` sincroniza los índices en la misma orden.
    LinuxManager {
        id: "xbps", probe: "xbps-install", families: &["void"], names_like: None,
        refresh: None, image_based: false,
        commands: PkgCommands {
            install: "sudo xbps-install -Sy",
            update: "sudo xbps-install -Syu",
            update_one: "sudo xbps-install -Syu",
            remove: "sudo xbps-remove -Ry",
            remove_core: Some("sudo xbps-remove -R"),
        },
    },
    // Gentoo y derivadas. `--noreplace` no recompila lo que ya está.
    LinuxManager {
        id: "emerge", probe: "emerge", families: &["gentoo"], names_like: None,
        refresh: None, image_based: false,
        commands: PkgCommands {
            install: "sudo emerge --ask=n --noreplace",
            update: "sudo emerge --sync && sudo emerge --ask=n -uDN @world",
            update_one: "sudo emerge --ask=n -u",
            remove: "sudo emerge --ask=n --depclean",
            remove_core: Some("sudo emerge --ask --depclean"),
        },
    },
    LinuxManager {
        id: "eopkg", probe: "eopkg", families: &["solus"], names_like: None,
        refresh: None, image_based: false,
        commands: PkgCommands {
            install: "sudo eopkg install -y",
            update: "sudo eopkg upgrade -y",
            update_one: "sudo eopkg upgrade -y",
            remove: "sudo eopkg remove -y",
            remove_core: Some("sudo eopkg remove"),
        },
    },
    // RHEL/CentOS antiguos sin dnf. Va detrás de dnf: donde están los dos,
    // yum es un alias de dnf.
    LinuxManager {
        id: "yum", probe: "yum", families: &["rhel", "centos", "fedora"], names_like: Some("dnf"),
        refresh: None, image_based: false,
        commands: PkgCommands {
            install: "sudo yum install -y",
            update: "sudo yum update -y",
            update_one: "sudo yum update -y",
            remove: "sudo yum remove -y",
            remove_core: Some("sudo yum remove"),
        },
    },
    // Sistemas ostree (Fedora Atomic, Bazzite, Bluefin…): instala una capa
    // sobre la imagen que entra en el siguiente arranque.
    LinuxManager {
        id: "rpm-ostree", probe: "rpm-ostree", families: &[], names_like: Some("dnf"),
        refresh: None, image_based: true,
        commands: PkgCommands {
            install: "sudo rpm-ostree install -y --idempotent",
            update: "sudo rpm-ostree upgrade",
            update_one: "sudo rpm-ostree upgrade",
            remove: "sudo rpm-ostree uninstall",
            remove_core: Some("sudo rpm-ostree uninstall"),
        },
    },
    // openSUSE MicroOS/Aeon/Kalpa: cada cambio es una instantánea nueva que
    // entra en el siguiente arranque.
    LinuxManager {
        id: "transactional-update", probe: "transactional-update", families: &[], names_like: Some("zypper"),
        refresh: None, image_based: true,
        commands: PkgCommands {
            install: "sudo transactional-update -n pkg install",
            update: "sudo transactional-update -n dup",
            update_one: "sudo transactional-update -n up",
            remove: "sudo transactional-update -n pkg remove",
            remove_core: Some("sudo transactional-update pkg remove"),
        },
    },
];

/// Homebrew no distingue entre paquetes normales y "de sistema": no hay
/// `remove_core` que ofrecer. Instala en el usuario, también en Linux.
pub static BREW_COMMANDS: PkgCommands = PkgCommands {
    install: "brew install",
    update: "brew update && brew upgrade",
    update_one: "brew upgrade",
    remove: "brew uninstall",
    remove_core: None,
};

pub fn manager(id: &str) -> Option<&'static LinuxManager> {
    LINUX_MANAGERS.iter().find(|manager| manager.id == id)
}

/// Las columnas de nombres que se consultan para un gestor, en orden: la
/// suya, la de su familia y `default`.
pub fn name_keys(pkg_manager: &str) -> Vec<&str> {
    let mut keys = vec![pkg_manager];
    if let Some(like) = manager(pkg_manager).and_then(|manager| manager.names_like) {
        keys.push(like);
    }
    keys.push("default");
    keys
}

/// `ID` e `ID_LIKE` de un os-release, en minúsculas y sin comillas.
pub fn os_family_ids(os_release: &str) -> Vec<String> {
    let mut ids = Vec::new();
    for line in os_release.lines() {
        let Some((key, value)) = line.trim().split_once('=') else {
            continue;
        };
        if key != "ID" && key != "ID_LIKE" {
            continue;
        }
        let value = value.trim().trim_matches(|c| c == '"' || c == '\'');
        for id in value.split_whitespace() {
            let id = id.to_ascii_lowercase();
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    ids
}

/// Por qué el gestor del sistema no es la mejor vía para instalar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadOnlySystem {
    /// Arrancado desde una imagen ostree (`/run/ostree-booted`).
    Ostree,
    /// NixOS: el sistema se declara en su configuración.
    Nix,
    /// `/usr` (o la raíz) está montado de solo lectura: SteamOS, MicroOS…
    ReadOnlyRoot,
}

/// Lo decide con datos, no con el nombre de la distro: la marca de ostree,
/// el `ID` de NixOS y las opciones de montaje de `/usr`.
pub fn detect_read_only(
    ids: &[String],
    ostree_booted: bool,
    mounts: &str,
) -> Option<ReadOnlySystem> {
    if ostree_booted {
        Some(ReadOnlySystem::Ostree)
    } else if ids.iter().any(|id| id == "nixos") {
        Some(ReadOnlySystem::Nix)
    } else if mount_is_read_only(mounts, "/usr") {
        Some(ReadOnlySystem::ReadOnlyRoot)
    } else {
        None
    }
}

/// Mira el montaje que de verdad cubre `path` (`/usr` propio o, si no lo
/// tiene, la raíz). En `/proc/mounts` el último que coincide es el vigente.
pub fn mount_is_read_only(mounts: &str, path: &str) -> bool {
    let options_of = |target: &str| {
        mounts
            .lines()
            .filter_map(|line| {
                let mut fields = line.split_whitespace();
                let _device = fields.next()?;
                let mountpoint = fields.next()?;
                let _fstype = fields.next()?;
                let options = fields.next()?;
                (mountpoint == target).then_some(options)
            })
            .next_back()
    };
    options_of(path)
        .or_else(|| options_of("/"))
        .is_some_and(|options| options.split(',').any(|option| option == "ro"))
}

/// El gestor del sistema. Un gestor de imagen solo si el sistema es de
/// imagen; después el de la familia que declara os-release; después el
/// primero que exista.
pub fn choose_manager(
    ids: &[String],
    present: impl Fn(&str) -> bool,
    read_only: Option<ReadOnlySystem>,
) -> Option<&'static LinuxManager> {
    let image = match read_only {
        Some(ReadOnlySystem::Ostree) => manager("rpm-ostree").filter(|m| present(m.probe)),
        Some(ReadOnlySystem::ReadOnlyRoot) => {
            manager("transactional-update").filter(|m| present(m.probe))
        }
        _ => None,
    };
    if image.is_some() {
        return image;
    }
    let candidates = || {
        LINUX_MANAGERS
            .iter()
            .filter(|manager| !manager.image_based && present(manager.probe))
    };
    candidates()
        .find(|manager| {
            manager
                .families
                .iter()
                .any(|family| ids.iter().any(|id| id == family))
        })
        .or_else(|| candidates().next())
}

/// Con qué se piden permisos de administrador.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Privilege {
    /// Ya se es root (contenedores, muchas distros WSL): sin prefijo.
    Root,
    Sudo,
    Doas,
    Run0,
    Pkexec,
}

impl Privilege {
    pub fn prefix(self) -> &'static str {
        match self {
            Privilege::Root => "",
            Privilege::Sudo => "sudo ",
            Privilege::Doas => "doas ",
            Privilege::Run0 => "run0 ",
            Privilege::Pkexec => "pkexec ",
        }
    }
}

/// sudo primero (es lo que escribe el catálogo); sin ninguno se queda en
/// sudo, que al menos da un error que se entiende.
pub fn detect_privilege(is_root: bool, present: impl Fn(&str) -> bool) -> Privilege {
    if is_root {
        return Privilege::Root;
    }
    [
        ("sudo", Privilege::Sudo),
        ("doas", Privilege::Doas),
        ("run0", Privilege::Run0),
        ("pkexec", Privilege::Pkexec),
    ]
    .into_iter()
    .find(|(probe, _)| present(probe))
    .map(|(_, privilege)| privilege)
    .unwrap_or(Privilege::Sudo)
}

/// Cambia cada `sudo ` de una orden por el prefijo de `privilege`. Todo o
/// nada: si la orden usa opciones de sudo (`sudo -u`, `sudo -E`), que doas
/// o pkexec no entienden igual, se deja como está en vez de mezclar.
pub fn apply_privilege(command: &str, privilege: Privilege) -> Option<String> {
    if privilege == Privilege::Sudo {
        return None;
    }
    let positions = sudo_positions(command);
    if positions.is_empty() {
        return None;
    }
    if positions
        .iter()
        .any(|&at| !command[at + 4..].starts_with(' ') || command[at + 5..].starts_with('-'))
    {
        return None;
    }
    let mut out = String::with_capacity(command.len());
    let mut last = 0;
    for at in positions {
        out.push_str(&command[last..at]);
        out.push_str(privilege.prefix());
        last = at + 5;
    }
    out.push_str(&command[last..]);
    Some(out)
}

/// Dónde empieza cada `sudo` usado como orden: al principio, tras un
/// separador de órdenes o tras un espacio, y seguido de espacio o del final.
fn sudo_positions(command: &str) -> Vec<usize> {
    let bytes = command.as_bytes();
    command
        .match_indices("sudo")
        .map(|(at, _)| at)
        .filter(|&at| {
            let before_ok = at == 0 || b" \t;&|({`$\"'".contains(&bytes[at - 1]);
            let after = bytes.get(at + 4);
            before_ok && after.map_or(true, |c| *c == b' ' || *c == b';' || *c == b'\n')
        })
        .collect()
}

/// Lo que se averigua del Linux en el que corre WTerminal.
#[derive(Debug, Clone, Default)]
pub struct LocalLinux {
    pub manager: Option<&'static str>,
    pub read_only: Option<ReadOnlySystem>,
    pub privilege: Option<Privilege>,
}

/// Lee os-release, los montajes y la marca de ostree, y pregunta a `present`
/// qué ejecutables hay. Solo lee archivos: no lanza procesos.
pub fn detect_local(present: impl Fn(&str) -> bool) -> LocalLinux {
    let os_release = ["/etc/os-release", "/usr/lib/os-release"]
        .iter()
        .find_map(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default();
    let ids = os_family_ids(&os_release);
    let mounts = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
    let ostree_booted = std::path::Path::new("/run/ostree-booted").exists();
    let read_only = detect_read_only(&ids, ostree_booted, &mounts);
    LocalLinux {
        manager: choose_manager(&ids, &present, read_only).map(|manager| manager.id),
        read_only,
        privilege: Some(detect_privilege(is_root(), &present)),
    }
}

#[cfg(unix)]
fn is_root() -> bool {
    // SAFETY: geteuid no recibe nada y no puede fallar.
    unsafe { libc::geteuid() == 0 }
}

#[cfg(not(unix))]
fn is_root() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(os_release: &str) -> Vec<String> {
        os_family_ids(os_release)
    }

    #[test]
    fn la_familia_sale_de_id_e_id_like() {
        assert_eq!(
            ids("NAME=\"Kali GNU/Linux\"\nID=kali\nID_LIKE=debian\n"),
            ["kali", "debian"]
        );
        assert_eq!(
            ids("ID=linuxmint\nID_LIKE=\"ubuntu debian\"\n"),
            ["linuxmint", "ubuntu", "debian"]
        );
        assert_eq!(ids("ID='steamos'\nID_LIKE='arch'\n"), ["steamos", "arch"]);
        assert!(ids("").is_empty());
    }

    #[test]
    fn el_gestor_se_elige_por_familia_y_no_por_nombre() {
        let all = |_: &str| true;
        // Una derivada desconocida de Debian con dnf instalado a mano.
        let pick = |os: &str| choose_manager(&ids(os), all, None).map(|m| m.id);
        assert_eq!(pick("ID=pepito\nID_LIKE=debian"), Some("apt"));
        assert_eq!(pick("ID=bazzite\nID_LIKE=\"fedora\""), Some("dnf"));
        assert_eq!(pick("ID=steamos\nID_LIKE=arch"), Some("pacman"));
        assert_eq!(pick("ID=void"), Some("xbps"));
        assert_eq!(pick("ID=gentoo"), Some("emerge"));
        assert_eq!(pick("ID=solus"), Some("eopkg"));
        // Sin familia conocida: el primero que exista, en el orden de la tabla.
        let only = |probe: &'static str| move |p: &str| p == probe;
        assert_eq!(
            choose_manager(&ids("ID=rara"), only("xbps-install"), None).map(|m| m.id),
            Some("xbps")
        );
        assert_eq!(
            choose_manager(&ids("ID=rara"), |_: &str| false, None).map(|m| m.id),
            None
        );
    }

    #[test]
    fn un_gestor_de_imagen_solo_se_elige_en_un_sistema_de_imagen() {
        let all = |_: &str| true;
        let fedora = ids("ID=fedora");
        assert_eq!(
            choose_manager(&fedora, all, None).map(|m| m.id),
            Some("dnf")
        );
        assert_eq!(
            choose_manager(&fedora, all, Some(ReadOnlySystem::Ostree)).map(|m| m.id),
            Some("rpm-ostree")
        );
        let suse = ids("ID=opensuse-microos\nID_LIKE=\"suse opensuse\"");
        assert_eq!(
            choose_manager(&suse, all, Some(ReadOnlySystem::ReadOnlyRoot)).map(|m| m.id),
            Some("transactional-update")
        );
        // SteamOS: raíz de solo lectura y sin gestor de imagen: sigue pacman.
        let steam = ids("ID=steamos\nID_LIKE=arch");
        let no_image = |p: &str| p != "transactional-update" && p != "rpm-ostree";
        assert_eq!(
            choose_manager(&steam, no_image, Some(ReadOnlySystem::ReadOnlyRoot)).map(|m| m.id),
            Some("pacman")
        );
    }

    #[test]
    fn la_solo_lectura_sale_de_los_montajes() {
        let rw = "/dev/sda2 / ext4 rw,relatime 0 0\n";
        let ro_root = "/dev/sda2 / btrfs ro,noatime 0 0\n";
        let ro_usr = "/dev/sda2 / xfs rw 0 0\n/dev/sda2 /usr xfs ro,relatime 0 0\n";
        let remounted = "/dev/sda2 / btrfs ro 0 0\n/dev/sda2 / btrfs rw 0 0\n";
        assert!(!mount_is_read_only(rw, "/usr"));
        assert!(mount_is_read_only(ro_root, "/usr"));
        assert!(mount_is_read_only(ro_usr, "/usr"));
        assert!(!mount_is_read_only(remounted, "/usr"));
        assert_eq!(detect_read_only(&[], false, rw), None);
        assert_eq!(
            detect_read_only(&[], true, rw),
            Some(ReadOnlySystem::Ostree)
        );
        assert_eq!(
            detect_read_only(&["nixos".into()], false, rw),
            Some(ReadOnlySystem::Nix)
        );
        assert_eq!(
            detect_read_only(&[], false, ro_root),
            Some(ReadOnlySystem::ReadOnlyRoot)
        );
    }

    #[test]
    fn los_nombres_se_buscan_en_el_gestor_su_familia_y_default() {
        assert_eq!(name_keys("apt"), ["apt", "default"]);
        assert_eq!(name_keys("rpm-ostree"), ["rpm-ostree", "dnf", "default"]);
        assert_eq!(name_keys("yum"), ["yum", "dnf", "default"]);
        assert_eq!(
            name_keys("transactional-update"),
            ["transactional-update", "zypper", "default"]
        );
        assert_eq!(name_keys("brew"), ["brew", "default"]);
    }

    #[test]
    fn los_permisos_se_piden_con_lo_que_haya() {
        assert_eq!(detect_privilege(true, |_: &str| true), Privilege::Root);
        assert_eq!(
            detect_privilege(false, |p: &str| p == "doas"),
            Privilege::Doas
        );
        assert_eq!(
            detect_privilege(false, |p: &str| p == "doas" || p == "sudo"),
            Privilege::Sudo
        );
        assert_eq!(
            detect_privilege(false, |p: &str| p == "run0"),
            Privilege::Run0
        );
        assert_eq!(detect_privilege(false, |_: &str| false), Privilege::Sudo);
    }

    #[test]
    fn sudo_se_cambia_entero_o_no_se_toca() {
        let both = "sudo apt update && sudo apt upgrade -y";
        assert_eq!(
            apply_privilege(both, Privilege::Root).as_deref(),
            Some("apt update && apt upgrade -y")
        );
        assert_eq!(
            apply_privilege(both, Privilege::Doas).as_deref(),
            Some("doas apt update && doas apt upgrade -y")
        );
        assert_eq!(apply_privilege(both, Privilege::Sudo), None);
        assert_eq!(
            apply_privilege("echo x | sudo tee /etc/a", Privilege::Root).as_deref(),
            Some("echo x | tee /etc/a")
        );
        // Opciones de sudo: no se traducen a medias.
        assert_eq!(
            apply_privilege("sudo -u postgres psql", Privilege::Doas),
            None
        );
        assert_eq!(
            apply_privilege("sudo -E make install", Privilege::Root),
            None
        );
        // «pseudo» o «sudoers» no son la orden sudo.
        assert_eq!(
            apply_privilege("cat /etc/sudoers.d/x", Privilege::Root),
            None
        );
        assert_eq!(apply_privilege("pseudo apt", Privilege::Root), None);
        assert_eq!(apply_privilege("git status", Privilege::Root), None);
    }

    #[test]
    fn cada_gestor_escribe_sudo_al_principio_de_cada_orden() {
        for manager in LINUX_MANAGERS {
            let c = &manager.commands;
            for command in [c.install, c.update, c.update_one, c.remove]
                .into_iter()
                .chain(c.remove_core)
                .chain(manager.refresh)
            {
                assert!(command.starts_with("sudo "), "{}: {command}", manager.id);
                assert!(
                    apply_privilege(command, Privilege::Root).is_some(),
                    "{}: {command}",
                    manager.id
                );
            }
        }
    }
}
