//! Lo que WTerminal registra en Windows y no depende de la extensión:
//! «Abrir WTerminal aquí» en las carpetas y los discos (también como administrador),
//! «Abrir con WTerminal» en cualquier archivo (apagado de fábrica), el protocolo `wterminal://` y
//! sus nombres en Win+R (App Paths: `wterminal` y `terminal`).
//!
//! Todo en el registro del usuario y con el contrato público de la línea de
//! órdenes.

use super::registry_hive::{command_points_to, ours_or_gone, points_to_missing_wterminal, Hive};
use std::path::Path;

pub const VERB_ADMIN: &str = "WTerminal.Admin";

const FOLDER: &str = r"Software\Classes\Directory\shell\WTerminal";
const FOLDER_BACKGROUND: &str = r"Software\Classes\Directory\Background\shell\WTerminal";
const DRIVE: &str = r"Software\Classes\Drive\shell\WTerminal";
const ANY_FILE: &str = r"Software\Classes\*\shell\WTerminal";
const PROTOCOL: &str = r"Software\Classes\wterminal";
const PROTOCOL_OPEN: &str = r"Software\Classes\wterminal\shell\open";
const APP_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\App Paths\wterminal.exe";
/// «terminal» en Win+R.
const TERMINAL_APP_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\App Paths\terminal.exe";

/// Lo que se enciende y se apaga junto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Los menús de las carpetas, el protocolo y `wterminal` en Win+R.
    Menus,
    /// «Abrir con WTerminal» en cualquier archivo.
    AnyFile,
    /// «Abrir WTerminal aquí como administrador».
    Admin,
    /// «terminal» en Win+R.
    TerminalAlias,
}

impl Part {
    pub const ALL: [Part; 4] = [Part::Menus, Part::AnyFile, Part::Admin, Part::TerminalAlias];
}

/// Las claves de los verbos de administrador (carpeta, su fondo y disco).
pub fn admin_keys() -> [String; 3] {
    ["Directory", r"Directory\Background", "Drive"]
        .map(|class| format!(r"Software\Classes\{class}\shell\{VERB_ADMIN}"))
}

/// Los textos de los menús, en el idioma de la interfaz.
pub struct Labels {
    pub here: String,
    pub open_with: String,
    pub admin: String,
}

impl Labels {
    pub fn current() -> Labels {
        let t = crate::i18n::Translator::new(&crate::i18n::active_language());
        Labels {
            here: t.t("integration.verbHere", "Abrir WTerminal aquí"),
            open_with: t.t("integration.verbOpen", "Abrir con WTerminal"),
            admin: t.t(
                "integration.verbAdmin",
                "Abrir WTerminal aquí como administrador",
            ),
        }
    }
}

/// Los menús de un ejecutable en un registro.
pub struct Menus<'a> {
    pub hive: &'a Hive,
    pub exe: String,
    pub labels: Labels,
}

impl<'a> Menus<'a> {
    /// Los de este ejecutable.
    pub fn of_this_copy(hive: &'a Hive) -> Result<Menus<'a>, String> {
        Ok(Menus {
            hive,
            exe: std::env::current_exe()
                .map_err(|error| error.to_string())?
                .to_string_lossy()
                .into_owned(),
            labels: Labels::current(),
        })
    }

    /// Cada verbo de una parte: su clave, su texto y su orden.
    fn verbs(&self, part: Part) -> Vec<(String, &str, String)> {
        let open =
            |placeholder: &str| format!("\"{}\" \"--open-path\" \"{placeholder}\"", self.exe);
        match part {
            Part::Menus => vec![
                (FOLDER_BACKGROUND.into(), &self.labels.here, open("%V")),
                (FOLDER.into(), &self.labels.here, open("%V")),
                (DRIVE.into(), &self.labels.here, open("%V")),
            ],
            Part::AnyFile => vec![(ANY_FILE.into(), &self.labels.open_with, open("%1"))],
            Part::Admin => admin_keys()
                .into_iter()
                .map(|key| {
                    let command = format!("\"{}\" open --admin --cwd \"%V\"", self.exe);
                    (key, self.labels.admin.as_str(), command)
                })
                .collect(),
            Part::TerminalAlias => Vec::new(),
        }
    }

    fn app_path(part: Part) -> Option<&'static str> {
        match part {
            Part::Menus => Some(APP_PATH),
            Part::AnyFile | Part::Admin => None,
            Part::TerminalAlias => Some(TERMINAL_APP_PATH),
        }
    }

    /// Si una parte está puesta, entera.
    pub fn registered(&self, part: Part) -> bool {
        self.verbs(part)
            .iter()
            .all(|(key, _, _)| self.hive.user_exists(key))
            && Self::app_path(part).map_or(true, |key| self.hive.user_exists(key))
    }

    pub fn verbs_registered(&self) -> bool {
        self.verbs(Part::Menus)
            .iter()
            .all(|(key, _, _)| self.hive.user_exists(key))
    }

    pub fn protocol_registered(&self) -> bool {
        self.hive.verb_command(PROTOCOL_OPEN).is_some()
    }

    pub fn app_path_registered(&self) -> bool {
        self.hive.user_exists(APP_PATH)
    }

    /// Lo que lanza cada parte: las órdenes de sus verbos y su App Path.
    fn commands(&self, part: Part) -> Vec<String> {
        let verbs = self.verbs(part);
        let mut commands: Vec<String> = verbs
            .iter()
            .filter_map(|(key, _, _)| self.hive.verb_command(key))
            .collect();
        if part == Part::Menus {
            commands.extend(self.hive.verb_command(PROTOCOL_OPEN));
        }
        commands.extend(Self::app_path(part).and_then(|key| self.hive.user_value(key, "")));
        commands
    }

    /// Si una parte la puso este ejecutable.
    pub fn registered_by_this_copy(&self, part: Part) -> bool {
        self.commands(part)
            .iter()
            .any(|command| command_points_to(command, &self.exe))
    }

    /// Pone o quita una parte. Devuelve si cambió algo.
    pub fn set(&self, part: Part, enabled: bool) -> Result<bool, String> {
        let mut changed = false;
        if !enabled {
            for (key, _, _) in self.verbs(part) {
                changed |= self.hive.delete_tree(&key);
            }
            if part == Part::Menus {
                changed |= self.hive.delete_tree(PROTOCOL);
            }
            if let Some(key) = Self::app_path(part) {
                changed |= self.hive.delete_tree(key);
            }
            return Ok(changed);
        }
        for (key, label, command) in self.verbs(part) {
            let shield = part == Part::Admin;
            changed |= self
                .hive
                .put_verb(&key, label, &self.exe, &command, shield)?;
        }
        if part == Part::Menus {
            changed |= self.hive.put(PROTOCOL, "", "URL:WTerminal Protocol")?;
            changed |= self.hive.put(PROTOCOL, "URL Protocol", "")?;
            changed |= self.hive.put(
                &format!(r"{PROTOCOL_OPEN}\command"),
                "",
                &format!("\"{}\" \"%1\"", self.exe),
            )?;
        }
        if let Some(key) = Self::app_path(part) {
            changed |= self.hive.put(key, "", &self.exe)?;
            if let Some(folder) = Path::new(&self.exe).parent() {
                changed |= self.hive.put(key, "Path", &folder.to_string_lossy())?;
            }
        }
        Ok(changed)
    }

    /// Pone al día lo que escribió esta copia (el idioma) y se queda con lo de
    /// las que ya no existen. Devuelve cuántas partes cambiaron.
    pub fn refresh(&self) -> usize {
        Part::ALL
            .into_iter()
            .filter(|part| {
                let mine = self.registered(*part) && self.registered_by_this_copy(*part);
                let gone = self
                    .commands(*part)
                    .iter()
                    .any(|command| points_to_missing_wterminal(command));
                (mine || gone) && self.set(*part, true).unwrap_or(false)
            })
            .count()
    }

    /// Si una parte está puesta, aunque sea a medias (otra versión puso menos).
    pub fn present(&self, part: Part) -> bool {
        !self.commands(part).is_empty()
    }

    pub fn any_registered(&self) -> bool {
        Part::ALL.into_iter().any(|part| self.present(part))
    }

    /// Desinstalación: fuera lo de esta copia y lo de las que ya no existen. Lo
    /// de otra que sigue existiendo se queda.
    pub fn remove(&self) {
        for part in Part::ALL {
            self.remove_part(part);
        }
        if self.removable(self.hive.verb_command(PROTOCOL_OPEN)) {
            self.hive.delete_tree(PROTOCOL);
        }
    }

    fn removable(&self, command: Option<String>) -> bool {
        command.is_some_and(|command| ours_or_gone(&command, &self.exe))
    }

    pub fn remove_part(&self, part: Part) {
        for (key, _, _) in self.verbs(part) {
            if self.removable(self.hive.verb_command(&key)) {
                self.hive.delete_tree(&key);
            }
        }
        if let Some(key) = Self::app_path(part) {
            if self.removable(self.hive.user_value(key, "")) {
                self.hive.delete_tree(key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::open_contract::{parse_cli, Cli};
    use crate::platform::registry_hive::{command_exe, TestHive};
    use crate::platform::shell_probe::explorer::split_command_line;

    const HERE: &str = r"C:\Program Files\WTerminal\wterminal.exe";

    fn menus<'a>(test: &'a TestHive, exe: &str) -> Menus<'a> {
        Menus {
            hive: &test.hive,
            exe: exe.to_string(),
            labels: Labels {
                here: "Abrir WTerminal aquí".into(),
                open_with: "Abrir con WTerminal".into(),
                admin: "Abrir WTerminal aquí como administrador".into(),
            },
        }
    }

    #[test]
    fn cada_parte_se_enciende_y_se_apaga_sin_dejar_nada() {
        let test = TestHive::new();
        // Un verbo de otro programa en la misma clave.
        test.hive
            .put(r"Software\Classes\Directory\shell\otro", "", "Otro")
            .unwrap();
        let before = test.user_dump();
        let menus = menus(&test, HERE);
        for part in Part::ALL {
            assert!(!menus.registered(part), "{part:?}");
            menus.set(part, true).unwrap();
            assert!(menus.registered(part), "{part:?}");
            assert!(menus.registered_by_this_copy(part), "{part:?}");
        }
        assert!(menus.verbs_registered());
        assert!(menus.protocol_registered() && menus.app_path_registered());
        for part in Part::ALL {
            menus.set(part, false).unwrap();
            assert!(!menus.registered(part), "{part:?}");
        }
        // Las carpetas del registro que son de Windows pueden quedarse vacías.
        let leftovers: Vec<_> = test
            .user_dump()
            .into_iter()
            .filter(|line| !before.contains(line))
            .filter(|line| line.contains("WTerminal") || line.contains('|'))
            .collect();
        assert_eq!(leftovers, Vec::<String>::new());
    }

    #[test]
    fn cada_orden_la_entiende_el_contrato_y_abre_en_su_carpeta() {
        let test = TestHive::new();
        let menus = menus(&test, HERE);
        for part in [Part::Menus, Part::AnyFile, Part::Admin] {
            for (key, label, command) in menus.verbs(part) {
                assert!(!label.is_empty());
                assert_eq!(command_exe(&command).as_deref(), Some(HERE));
                for folder in [r"C:\a b", r"C:\", r"\\nas\datos\", r"D:\ñ & 100%"] {
                    // Como se la da el Explorador, sin el ejecutable.
                    let filled = command.replace("%V", folder).replace("%1", folder);
                    let args = split_command_line(&filled).split_off(1);
                    let Some(Ok(Cli::Open { request, .. })) = parse_cli(&args) else {
                        panic!("{key}: {args:?}");
                    };
                    assert_eq!(request.cwd.as_deref(), Some(folder), "{key}");
                    assert_eq!(request.admin, part == Part::Admin, "{key}");
                    assert!(!request.runs_something(), "{key}");
                }
            }
        }
        menus.set(Part::Admin, true).unwrap();
        for key in admin_keys() {
            assert_eq!(
                test.hive.user_value(&key, "HasLUAShield").as_deref(),
                Some(""),
                "el escudo de {key}"
            );
        }
    }

    #[test]
    fn lo_de_una_copia_borrada_pasa_a_esta_y_lo_de_otra_viva_se_queda() {
        let test = TestHive::new();
        let gone = menus(&test, r"C:\no-existe\WTerminal-1.0.0-Portable.exe");
        for part in Part::ALL {
            gone.set(part, true).unwrap();
        }
        let here = std::env::current_exe().unwrap();
        let mut mine = menus(&test, &here.to_string_lossy());
        assert_eq!(mine.refresh(), Part::ALL.len());
        assert_eq!(mine.refresh(), 0);
        // Los textos siguen al idioma de la interfaz.
        mine.labels.here = "Open WTerminal here".into();
        assert_eq!(mine.refresh(), 1);
        assert_eq!(
            test.hive.user_value(FOLDER, "").as_deref(),
            Some("Open WTerminal here")
        );
        for part in Part::ALL {
            assert!(mine.registered_by_this_copy(part), "{part:?}");
            for command in mine.commands(part) {
                assert!(command_points_to(&command, &mine.exe), "{command}");
            }
        }
        // Otra copia que existe no pierde lo suyo.
        let other = TestHive::new();
        menus(&other, &here.to_string_lossy())
            .set(Part::Menus, true)
            .unwrap();
        let newcomer = menus(&other, r"C:\otra\wterminal.exe");
        assert_eq!(newcomer.refresh(), 0);
        newcomer.remove();
        assert!(newcomer.registered(Part::Menus));
    }

    #[test]
    fn lo_que_el_usuario_quito_a_mano_no_vuelve() {
        let test = TestHive::new();
        let here = std::env::current_exe().unwrap();
        let menus = menus(&test, &here.to_string_lossy());
        menus.set(Part::Menus, true).unwrap();
        test.hive.delete_tree(DRIVE);
        assert_eq!(menus.refresh(), 0);
        assert!(!test.hive.user_exists(DRIVE));
        assert!(!menus.registered(Part::Menus) && menus.any_registered());
    }

    /// El menú de las carpetas y el de cualquier archivo son dos casillas: cada
    /// una pone y quita lo suyo.
    #[test]
    fn el_menu_de_cualquier_archivo_va_por_su_cuenta() {
        let test = TestHive::new();
        let menus = menus(&test, HERE);
        menus.set(Part::Menus, true).unwrap();
        assert!(!test.hive.user_exists(ANY_FILE));
        menus.set(Part::AnyFile, true).unwrap();
        menus.set(Part::Menus, false).unwrap();
        assert!(test.hive.user_exists(ANY_FILE) && !test.hive.user_exists(FOLDER));
        menus.set(Part::AnyFile, false).unwrap();
        assert!(!menus.any_registered());
    }

    #[test]
    fn al_desinstalar_se_va_lo_de_esta_copia_y_lo_de_las_que_no_existen() {
        let test = TestHive::new();
        let here = std::env::current_exe().unwrap();
        let other = menus(&test, &here.to_string_lossy());
        other.set(Part::Menus, true).unwrap();
        let mine = menus(&test, r"C:\otra\wterminal.exe");
        mine.set(Part::Admin, true).unwrap();
        menus(&test, r"C:\no-existe\WTerminal-1.0.0-Portable.exe")
            .set(Part::TerminalAlias, true)
            .unwrap();
        mine.remove();
        assert!(!mine.registered(Part::Admin) && !mine.registered(Part::TerminalAlias));
        assert!(other.registered(Part::Menus));
        other.remove();
        assert!(!other.any_registered());
    }
}
