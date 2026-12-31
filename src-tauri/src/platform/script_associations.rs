//! Los archivos que ejecuta WTerminal en el Explorador de Windows: qué puede
//! hacer con cada extensión y quién la abre con doble clic. Las extensiones
//! salen de la tabla de lo que sabe ejecutar (`scripts/runners.rs`) y de las
//! que añade el usuario en `scriptRunCommands`.
//!
//! Solo lo que Windows documenta para las aplicaciones, y solo en el registro
//! del usuario:
//!
//! - **Ejecutar en WTerminal** (`WTerminal.Run`) y **Abrir con WTerminal**
//!   (`WTerminal.Open`): verbos de `SystemFileAssociations\.<ext>`, que se
//!   añaden al menú del archivo sin cambiar con qué se abre.
//! - **«Abrir con»**: WTerminal se registra como aplicación
//!   (`RegisteredApplications` y sus `Capabilities`) con un tipo de archivo
//!   propio por extensión (`WTerminal.Script.<ext>`). Windows la enseña detrás
//!   de la aplicación que abre ahora ese archivo, o la primera si no hay
//!   ninguna. Con dos o más aplicaciones y sin una elección del usuario,
//!   Windows pregunta con cuál abrirlo y se queda con la respuesta.
//! - **Doble clic**: si la extensión no es de ninguna aplicación, la abre
//!   WTerminal (el tipo propio pasa a ser el de la extensión); si ya es de
//!   otra, decide el usuario en esa pregunta. El tipo de archivo de otra
//!   aplicación y la elección del usuario (`UserChoice`) no se tocan nunca.
//!   Tampoco se escribe en `OpenWithProgids`: en una extensión con dueño, el
//!   Explorador deja de enseñar su icono y su tipo.
//! - **`.bat` y `.cmd`** los abre siempre Windows: proponer otra aplicación
//!   haría que preguntase también a los programas que lanzan uno. Su consola
//!   llega a WTerminal si es la terminal predeterminada (`default_terminal`):
//!   su doble clic es ese mismo interruptor.
//!
//! De fábrica se ofrecen las que se pueden ejecutar en el equipo o cuyo
//! programa instala WTerminal; las demás esperan a que aparezca el suyo
//! (`Pending`).

use crate::scripts::runners::{runner_for, Group, FILE_RUNNERS};
use serde::Serialize;

/// Las que abre siempre Windows en una consola.
pub const OPENED_BY_WINDOWS: &[&str] = &["bat", "cmd"];
/// Lo que no es de nadie más que de Windows: ni se asocia ni se propone,
/// aunque el usuario le ponga una orden.
pub const NEVER: &[&str] = &[
    "exe", "com", "scr", "pif", "cpl", "msi", "msp", "lnk", "url", "dll", "sys",
];
/// El grupo de las extensiones que añade el usuario.
pub const CUSTOM_GROUP: &str = "custom";

/// Los verbos que registra WTerminal en los scripts.
pub const VERB_RUN: &str = "WTerminal.Run";
pub const VERB_OPEN: &str = "WTerminal.Open";

/// El nombre con el que WTerminal se registra en Windows: el de «Abrir con» y
/// el de Configuración › Aplicaciones predeterminadas.
pub const APP_NAME: &str = "WTerminal";
/// Lo que dice WTerminal de sí misma a Windows.
pub const CAPABILITIES: &str = r"Software\WTerminal\Capabilities";
pub const REGISTERED_APPS: &str = r"Software\RegisteredApplications";

/// En qué versión de lo de fábrica llegó el menú de cada extensión: al
/// actualizar se enciende lo que llegó después de la que ya tenía, y lo demás
/// se queda como lo dejase el usuario.
fn menu_since(ext: &str) -> Option<u32> {
    runner_for(ext).map(|runner| runner.menu_since)
}

/// Lo mismo para su doble clic; `None` si no va de fábrica.
fn double_click_since(ext: &str) -> Option<u32> {
    runner_for(ext).and_then(|runner| runner.double_click_since)
}

/// Lo que tiene encendido una extensión.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Switches {
    /// «Ejecutar en WTerminal» en su menú, y WTerminal en «Abrir con».
    pub run: bool,
    /// «Abrir con WTerminal» en su menú.
    pub open: bool,
    /// WTerminal la abre con doble clic si no es de otra aplicación.
    pub default_run: bool,
}

/// Lo que queda encendido en una extensión al aplicar lo de fábrica a quien
/// tenía la versión `applied` (0, la primera vez).
pub fn after_update(ext: &str, applied: u32, menus_off: bool, had: Switches) -> Switches {
    let never = had == Switches::default();
    let since = menu_since(ext);
    let run = had.run || (never && !menus_off && since.is_some_and(|since| applied < since));
    let proposed_now = run && !menus_off;
    Switches {
        run,
        // Hasta la 5 los scripts llevaban los dos verbos; con «Ejecutar en
        // WTerminal», el otro sobra.
        open: had.open && (applied >= 5 || !run),
        default_run: default_switchable(ext)
            && (had.default_run
                || (proposed_now && double_click_since(ext).is_some_and(|since| applied < since))),
    }
}

/// Si el doble clic de una extensión se propone en ella; el de las demás es el
/// de la terminal predeterminada.
pub fn default_switchable(ext: &str) -> bool {
    !OPENED_BY_WINDOWS.contains(&ext)
}

/// Quién abre una extensión con doble clic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Opener {
    WTerminal,
    /// Windows pregunta con qué abrirla.
    #[default]
    Ask,
    /// Windows, en una consola: la de la terminal predeterminada.
    Console,
    /// Otra aplicación.
    Other,
}

/// Una extensión y lo que tiene puesto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScriptAssociation {
    pub ext: String,
    /// El lenguaje o la herramienta.
    pub name: String,
    /// El grupo de la tabla (`Group::id`), o [`CUSTOM_GROUP`].
    pub group: &'static str,
    /// El programa que falta en este equipo para ejecutarla.
    pub missing: Option<&'static str>,
    /// «Ejecutar en WTerminal» en su menú, y WTerminal en «Abrir con».
    pub run: bool,
    /// «Abrir con WTerminal» en su menú.
    pub open: bool,
    /// WTerminal la abre con doble clic si no es de otra aplicación.
    pub default_run: bool,
    /// Si eso se puede cambiar en este Windows.
    pub default_available: bool,
    /// Windows la abre en una consola: su doble clic es el de la terminal
    /// predeterminada.
    pub console: bool,
    /// Quién la abre ahora con doble clic, según Windows.
    pub opener: Opener,
    /// El nombre de esa otra aplicación.
    pub opener_name: Option<String>,
}

/// La clave del verbo de una extensión en `SystemFileAssociations`.
pub fn verb_key(ext: &str, verb: &str) -> String {
    format!(r"Software\Classes\SystemFileAssociations\.{ext}\shell\{verb}")
}

/// La orden de cada verbo del menú, con el contrato público.
pub fn verb_command(exe: &str, verb: &str) -> String {
    match verb {
        VERB_OPEN => format!("\"{exe}\" edit \"%1\""),
        _ => format!("\"{exe}\" run \"%1\""),
    }
}

/// La orden del tipo de archivo propio: como la de Windows para un `.bat`, los
/// argumentos con los que otro programa abra el script le llegan (`%*`).
pub fn open_command(exe: &str) -> String {
    format!("\"{exe}\" run \"%1\" %*")
}

/// El tipo de archivo (ProgID) propio de una extensión.
pub fn own_prog_id(ext: &str) -> String {
    format!("WTerminal.Script.{ext}")
}

/// Quién abre una extensión, por el tipo de archivo y la orden que da Windows.
pub fn classify_opener(
    ext: &str,
    prog_id: Option<&str>,
    command: Option<&str>,
    exe: &str,
) -> Opener {
    let Some(prog_id) = prog_id.map(str::trim).filter(|id| !id.is_empty()) else {
        return Opener::Ask;
    };
    if prog_id.eq_ignore_ascii_case(&own_prog_id(ext))
        || command.is_some_and(|command| super::registry_hive::command_points_to(command, exe))
    {
        return Opener::WTerminal;
    }
    if prog_id.eq_ignore_ascii_case("Unknown") {
        return Opener::Ask;
    }
    if OPENED_BY_WINDOWS.contains(&ext) && prog_id.eq_ignore_ascii_case(&format!("{ext}file")) {
        return Opener::Console;
    }
    Opener::Other
}

/// El `AppliesTo` del «Abrir con WTerminal» de cualquier archivo: todos menos
/// los programas, los accesos directos y demás de [`NEVER`], y las extensiones
/// que tienen su propia entrada.
pub fn file_verb_applies_to<'a>(own: impl IntoIterator<Item = &'a str>) -> String {
    let not: Vec<String> = NEVER
        .iter()
        .copied()
        .chain(own)
        .map(|ext| format!("=.{ext}"))
        .collect();
    format!("NOT System.FileExtension:({})", not.join(" OR "))
}

/// Las extensiones que añade el usuario en `scriptRunCommands` y no están en
/// la tabla.
pub fn custom_extensions(overrides: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (ext, _) in crate::app::open_contract::parse_run_overrides(overrides) {
        if runner_for(&ext).is_none() && !NEVER.contains(&ext.as_str()) && !found.contains(&ext) {
            found.push(ext);
        }
    }
    found
}

/// Los grupos de extensiones: los de la tabla y el del usuario.
pub fn group_ids() -> impl Iterator<Item = &'static str> {
    Group::ALL
        .iter()
        .map(|group| group.id())
        .chain([CUSTOM_GROUP])
}

/// Las extensiones y el verbo de `assoc.<ext>.<run|open|default>` o de
/// `assoc-group.<grupo>.<run|open|default>`; `None` si no es ninguno.
/// `custom`, las extensiones que añade el usuario.
pub fn parse_association_item(
    item: &str,
    custom: &[String],
) -> Option<(Vec<String>, &'static str)> {
    let (scope, rest) = item.split_once('.')?;
    let (name, verb) = rest.rsplit_once('.')?;
    let verb = ["run", "open", "default"]
        .into_iter()
        .find(|known| *known == verb)?;
    let name = name.trim_start_matches('.').to_ascii_lowercase();
    let exts = match scope {
        "assoc" => (runner_for(&name).is_some() || custom.contains(&name)).then(|| vec![name])?,
        "assoc-group" if name == CUSTOM_GROUP => custom.to_vec(),
        "assoc-group" => {
            let group = Group::ALL.iter().find(|group| group.id() == name)?;
            FILE_RUNNERS
                .iter()
                .filter(|runner| runner.group == *group)
                .map(|runner| runner.ext.to_string())
                .collect()
        }
        _ => return None,
    };
    Some((exts, verb))
}

#[cfg(windows)]
pub use system::*;

#[cfg(windows)]
mod system {
    use super::*;
    use crate::platform::default_terminal::{self, DefaultTerminalHandoff};
    use crate::platform::registry_hive::{
        command_points_to, is_wterminal_exe, ours_or_gone, points_to_missing_wterminal, Hive,
        CLASSES, STATE,
    };
    use crate::scripts::runners::FileRunner;
    use std::collections::BTreeSet;
    use std::path::Path;

    /// Las extensiones que esperan a que haya con qué ejecutarlas.
    const PENDING: &str = "Pending";
    const OWN_PROG_ID: &str = "WTerminal.Script.";
    /// En el tipo propio de una extensión: el usuario quiere abrirla con doble
    /// clic en WTerminal.
    const DOUBLE_CLICK: &str = "DoubleClick";

    /// Los textos que ve el usuario en el Explorador y en Windows, en el idioma
    /// de la interfaz.
    pub struct Texts {
        pub run: String,
        pub open: String,
        pub description: String,
        /// El nombre del tipo de archivo; `{type}`, el lenguaje.
        pub file_type: String,
    }

    impl Texts {
        pub fn current() -> Texts {
            let t = crate::i18n::Translator::new(&crate::i18n::active_language());
            Texts {
                run: t.t("integration.verbRun", "Ejecutar en WTerminal"),
                open: t.t("integration.verbOpen", "Abrir con WTerminal"),
                description: t.t(
                    "integration.searchDescription",
                    "Terminal: abre WTerminal (shells, WSL, Python y más en pestañas).",
                ),
                file_type: t.t("integration.fileType", "Archivo de {type}"),
            }
        }
    }

    /// Las asociaciones de scripts de un ejecutable en un registro.
    pub struct Scripts<'a> {
        pub hive: &'a Hive,
        pub exe: String,
        pub texts: Texts,
    }

    /// Lo que recuerda el Explorador de cada extensión.
    pub const FILE_EXTS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts";

    /// La elección que hizo el usuario en Windows para una extensión.
    pub fn user_choice_key(ext: &str) -> String {
        format!(r"{FILE_EXTS}\.{ext}\UserChoice")
    }

    pub fn user_choice(hive: &Hive, ext: &str) -> Option<String> {
        hive.user_value(&user_choice_key(ext), "ProgId")
            .filter(|value| !value.trim().is_empty())
    }

    /// Que el Explorador vuelva a leer las asociaciones.
    pub fn notify_association_change() {
        use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
        // SAFETY: sin punteros: el aviso general de asociaciones cambiadas.
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    }

    /// El archivo de un icono (`"C:\x\a.exe",1` o
    /// `%SystemRoot%\System32\shell32.dll,-153`).
    pub fn icon_file(icon: &str) -> String {
        let icon = icon.trim();
        let path = match icon.strip_prefix('"') {
            Some(rest) => rest.split('"').next().unwrap_or_default(),
            None => icon.rsplit_once(',').map_or(icon, |(path, _)| path),
        };
        crate::platform::expand_env_vars(path)
    }

    /// Un icono que se puede dibujar: su archivo existe.
    fn icon_exists(icon: &str) -> bool {
        Path::new(&icon_file(icon)).is_file()
    }

    impl<'a> Scripts<'a> {
        /// Las de este ejecutable.
        pub fn of_this_copy(hive: &'a Hive) -> Result<Scripts<'a>, String> {
            Ok(Scripts {
                hive,
                exe: std::env::current_exe()
                    .map_err(|error| error.to_string())?
                    .to_string_lossy()
                    .into_owned(),
                texts: Texts::current(),
            })
        }

        fn applications_key(&self) -> String {
            let name = self.exe.rsplit(['\\', '/']).next().unwrap_or(&self.exe);
            format!(r"{CLASSES}\Applications\{name}")
        }

        /// El tipo de archivo con el que otra aplicación abre ya una extensión:
        /// el que eligió el usuario o el registrado. Un tipo que no está
        /// registrado no cuenta, como para Windows.
        pub fn owner(&self, ext: &str) -> Option<String> {
            let own = own_prog_id(ext);
            let class = format!(r"{CLASSES}\.{ext}");
            [
                user_choice(self.hive, ext),
                self.hive.user_value(&class, ""),
                self.hive.machine_class_value(&format!(".{ext}"), ""),
            ]
            .into_iter()
            .flatten()
            .find(|id| !id.trim().is_empty() && *id != own && self.hive.class_exists(id))
        }

        /// El icono del tipo de archivo propio: el que tiene ahora esa
        /// extensión, si se puede dibujar; el de PowerShell en los `.ps1` de un
        /// Windows sin PowerShell ISE, y si no, el de los scripts de Windows.
        pub fn icon(&self, ext: &str) -> String {
            // `.ts` puede tener el icono de un reproductor de vídeo.
            let current = (ext != "ts")
                .then(|| self.owner(ext))
                .flatten()
                .and_then(|id| self.hive.class_value(&format!(r"{id}\DefaultIcon"), ""))
                .filter(|icon| icon_exists(icon));
            current.unwrap_or_else(|| {
                let powershell =
                    r"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe".to_string();
                let icon = if ext == "ps1" && icon_exists(&powershell) {
                    format!("{powershell},0")
                } else {
                    r"%SystemRoot%\System32\imageres.dll,-68".to_string()
                };
                crate::platform::expand_env_vars(&icon)
            })
        }

        /// WTerminal, como aplicación que abre una extensión: su tipo de
        /// archivo y su sitio en «Abrir con». Devuelve si cambió algo.
        fn offer(&self, ext: &str) -> Result<bool, String> {
            let own = own_prog_id(ext);
            let class = format!(r"{CLASSES}\{own}");
            let notepad = crate::platform::expand_env_vars(r"%SystemRoot%\System32\notepad.exe");
            let app = self.applications_key();
            let app_icon = format!("\"{}\",0", self.exe);
            let language = runner_for(ext).map_or_else(
                || ext.to_ascii_uppercase(),
                |runner| runner.name.to_string(),
            );
            let type_name = self.texts.file_type.replace("{type}", &language);
            let mut changed = false;
            for (path, name, value) in [
                (class.clone(), "", type_name),
                (format!(r"{class}\DefaultIcon"), "", self.icon(ext)),
                (format!(r"{class}\shell"), "", "open".to_string()),
                (
                    format!(r"{class}\shell\open"),
                    "FriendlyAppName",
                    APP_NAME.to_string(),
                ),
                (
                    format!(r"{class}\shell\open\command"),
                    "",
                    open_command(&self.exe),
                ),
                (
                    format!(r"{class}\shell\edit\command"),
                    "",
                    format!("\"{notepad}\" \"%1\""),
                ),
                (app.clone(), "FriendlyAppName", APP_NAME.to_string()),
                (format!(r"{app}\DefaultIcon"), "", app_icon.clone()),
                (
                    format!(r"{app}\shell\open\command"),
                    "",
                    open_command(&self.exe),
                ),
            ] {
                changed |= self.hive.put(&path, name, &value)?;
            }
            // La ficha de WTerminal en Aplicaciones predeterminadas es una para
            // todas las copias: la de la primera, mientras exista.
            let card = self.hive.user_value(CAPABILITIES, "ApplicationIcon");
            if card.map_or(true, |icon| ours_or_gone(&icon, &self.exe)) {
                for (path, name, value) in [
                    (CAPABILITIES, "ApplicationName", APP_NAME),
                    (
                        CAPABILITIES,
                        "ApplicationDescription",
                        self.texts.description.as_str(),
                    ),
                    (CAPABILITIES, "ApplicationIcon", app_icon.as_str()),
                    (REGISTERED_APPS, APP_NAME, CAPABILITIES),
                ] {
                    changed |= self.hive.put(path, name, value)?;
                }
            }
            let dotted = format!(".{ext}");
            changed |= self
                .hive
                .put(&format!(r"{app}\SupportedTypes"), &dotted, "")?;
            changed |=
                self.hive
                    .put(&format!(r"{CAPABILITIES}\FileAssociations"), &dotted, &own)?;
            Ok(changed)
        }

        fn stop_offering(&self, ext: &str) -> bool {
            let app = self.applications_key();
            let supported = format!(r"{app}\SupportedTypes");
            let types = format!(r"{CAPABILITIES}\FileAssociations");
            let dotted = format!(".{ext}");
            let mut changed = self
                .hive
                .delete_tree(&format!(r"{CLASSES}\{}", own_prog_id(ext)));
            changed |= self.hive.delete_value(&supported, &dotted);
            changed |= self.hive.delete_value(&types, &dotted);
            // Sin ninguna extensión, WTerminal deja de estar registrada.
            if self.hive.value_names(&supported).is_empty() {
                self.hive.delete_tree(&app);
            }
            if self.hive.value_names(&types).is_empty() {
                self.hive.delete_tree(CAPABILITIES);
                self.hive.delete_value(REGISTERED_APPS, APP_NAME);
            }
            changed
        }

        /// Si WTerminal abre una extensión con doble clic cuando no es de otra
        /// aplicación.
        pub fn proposed(&self, ext: &str) -> bool {
            let own = format!(r"{CLASSES}\{}", own_prog_id(ext));
            self.hive.user_value(&own, DOUBLE_CLICK).is_some()
        }

        fn propose(&self, ext: &str) -> Result<bool, String> {
            let own = own_prog_id(ext);
            let changed = self
                .hive
                .put(&format!(r"{CLASSES}\{own}"), DOUBLE_CLICK, "1")?;
            // Si después llegó otra aplicación para todos los usuarios, el tipo
            // de la extensión es el suyo: el del usuario la taparía.
            Ok(changed
                | if self.owner(ext).is_none() {
                    self.hive.put(&format!(r"{CLASSES}\.{ext}"), "", &own)?
                } else {
                    self.release_class(ext)
                })
        }

        /// El tipo de la extensión deja de ser el propio, si lo era.
        fn release_class(&self, ext: &str) -> bool {
            let released = self.hive.user_value(&format!(r"{CLASSES}\.{ext}"), "")
                == Some(own_prog_id(ext))
                && self.hive.delete_value(&format!(r"{CLASSES}\.{ext}"), "");
            if released {
                self.hive.prune_class(&format!(".{ext}"));
            }
            released
        }

        fn stop_proposing(&self, ext: &str) -> bool {
            let own = format!(r"{CLASSES}\{}", own_prog_id(ext));
            self.release_class(ext) | self.hive.delete_value(&own, DOUBLE_CLICK)
        }

        /// Lo que tiene encendido una extensión.
        pub fn switches(&self, ext: &str) -> Switches {
            Switches {
                run: self.hive.user_exists(&verb_key(ext, VERB_RUN)),
                open: self.hive.user_exists(&verb_key(ext, VERB_OPEN)),
                default_run: self.proposed(ext),
            }
        }

        /// Deja una extensión con lo que se pide encendido y lo demás quitado.
        /// Devuelve si cambió algo.
        pub fn apply(&self, ext: &str, wanted: Switches) -> Result<bool, String> {
            let mut changed = false;
            for (verb, label, enabled) in [
                (VERB_RUN, &self.texts.run, wanted.run),
                (VERB_OPEN, &self.texts.open, wanted.open),
            ] {
                let path = verb_key(ext, verb);
                if enabled {
                    let command = verb_command(&self.exe, verb);
                    changed |= self
                        .hive
                        .put_verb(&path, label, &self.exe, &command, false)?;
                } else {
                    changed |= self.remove_verb(ext, verb);
                }
            }
            let default_run = wanted.default_run && default_switchable(ext);
            // El tipo propio va antes que la propuesta: Windows no hace caso de
            // uno que no está registrado.
            if wanted.run || default_run {
                changed |= self.offer(ext)?;
            }
            changed |= if default_run {
                self.propose(ext)?
            } else {
                self.stop_proposing(ext)
            };
            if !(wanted.run || default_run) {
                changed |= self.stop_offering(ext);
            }
            Ok(changed)
        }

        fn remove_verb(&self, ext: &str, verb: &str) -> bool {
            let removed = self.hive.delete_tree(&verb_key(ext, verb));
            if removed {
                self.hive
                    .prune_class(&format!(r"SystemFileAssociations\.{ext}\shell"));
            }
            removed
        }

        /// Enciende o apaga una sola cosa (`run`, `open` o `default`) en
        /// varias extensiones.
        pub fn set(&self, exts: &[String], item: &str, enabled: bool) -> Result<(), String> {
            let result = exts
                .iter()
                .try_for_each(|ext| self.change(ext, item, enabled));
            // Lo que el usuario toca a mano ya no espera a nada.
            let pending = self.pending();
            if pending.iter().any(|waiting| exts.contains(waiting)) {
                self.save_pending(pending.into_iter().filter(|ext| !exts.contains(ext)));
            }
            self.refresh_file_verb();
            result
        }

        fn change(&self, ext: &str, item: &str, enabled: bool) -> Result<(), String> {
            let mut wanted = self.switches(ext);
            match item {
                "run" => wanted.run = enabled,
                "open" => wanted.open = enabled,
                "default" if enabled && !default_switchable(ext) => {
                    return Err(format!(
                        "Los .{ext} los abre siempre Windows: su consola llega a WTerminal si es la terminal predeterminada."
                    ))
                }
                "default" => wanted.default_run = enabled,
                other => return Err(format!("Verbo desconocido: {other}")),
            }
            self.apply(ext, wanted).map(|_| ())
        }

        pub fn pending(&self) -> Vec<String> {
            self.hive
                .user_value(STATE, PENDING)
                .unwrap_or_default()
                .split(' ')
                .filter(|ext| !ext.is_empty())
                .map(str::to_string)
                .collect()
        }

        fn save_pending(&self, pending: impl Iterator<Item = String>) {
            let text = pending.collect::<Vec<_>>().join(" ");
            if text.is_empty() {
                self.hive.delete_value(STATE, PENDING);
            } else if let Err(error) = self.hive.put(STATE, PENDING, &text) {
                log_warn!(
                    "No se pudo guardar qué extensiones esperan a su programa",
                    serde_json::json!({ "error": error })
                );
            }
        }

        /// Lo de fábrica de toda la tabla para quien tenía la versión
        /// `applied` (0, la primera vez) con `had` encendido. `offered` dice si
        /// una extensión se ofrece ya; las que no, esperan.
        pub fn apply_defaults(
            &self,
            applied: u32,
            menus_off: bool,
            had: &dyn Fn(&str) -> Switches,
            offered: &dyn Fn(&FileRunner) -> bool,
        ) {
            let mut pending = self.pending();
            for runner in FILE_RUNNERS {
                let had = had(runner.ext);
                let wanted = after_update(runner.ext, applied, menus_off, had);
                let new = had == Switches::default() && wanted != had;
                if new && !offered(runner) {
                    pending.push(runner.ext.to_string());
                    continue;
                }
                self.apply_logged(runner.ext, wanted);
            }
            pending.sort();
            pending.dedup();
            self.save_pending(pending.into_iter());
            self.refresh_file_verb();
        }

        /// Ofrece las que esperaban a su programa y ya lo tienen. Devuelve
        /// cuántas.
        pub fn offer_ready(&self, ready: &dyn Fn(&FileRunner) -> bool) -> usize {
            let pending = self.pending();
            let (now, later): (Vec<_>, Vec<_>) = pending
                .into_iter()
                .partition(|ext| runner_for(ext).map_or(true, ready));
            for ext in now.iter().filter(|ext| runner_for(ext).is_some()) {
                self.apply_logged(ext, after_update(ext, 0, false, self.switches(ext)));
            }
            if !now.is_empty() {
                self.save_pending(later.into_iter());
                self.refresh_file_verb();
            }
            now.len()
        }

        /// Que falle una extensión no deja a las demás sin lo suyo.
        fn apply_logged(&self, ext: &str, wanted: Switches) {
            if let Err(error) = self.apply(ext, wanted) {
                log_warn!(
                    "No se pudo registrar una extensión en Windows",
                    serde_json::json!({ "ext": ext, "error": error })
                );
            }
        }

        /// Las extensiones que tienen algo de WTerminal en el registro, estén o
        /// no en la tabla de esta versión.
        pub fn registered(&self) -> BTreeSet<String> {
            let classes = self.hive.subkeys(CLASSES);
            let own = classes
                .iter()
                .filter_map(|class| class.strip_prefix(OWN_PROG_ID));
            let associations = self
                .hive
                .subkeys(&format!(r"{CLASSES}\SystemFileAssociations"));
            let with_verbs = associations
                .iter()
                .filter_map(|class| class.strip_prefix('.'))
                .filter(|ext| {
                    [VERB_RUN, VERB_OPEN]
                        .iter()
                        .any(|verb| self.hive.user_exists(&verb_key(ext, verb)))
                });
            own.chain(with_verbs).map(str::to_string).collect()
        }

        /// Las extensiones con su propia entrada quedan fuera del «Abrir con
        /// WTerminal» de cualquier archivo.
        pub fn refresh_file_verb(&self) {
            let path = format!(r"{CLASSES}\*\shell\WTerminal");
            if !self.hive.user_exists(&path) {
                return;
            }
            let registered = self.registered();
            let own = registered.iter().map(String::as_str).filter(|ext| {
                let Switches { run, open, .. } = self.switches(ext);
                run || open
            });
            let _ = self
                .hive
                .put(&path, "AppliesTo", &file_verb_applies_to(own));
        }

        /// Las órdenes que tiene puestas una extensión.
        fn commands(&self, ext: &str) -> Vec<String> {
            [
                verb_key(ext, VERB_RUN),
                verb_key(ext, VERB_OPEN),
                format!(r"{CLASSES}\{}\shell\open", own_prog_id(ext)),
            ]
            .iter()
            .filter_map(|path| self.hive.verb_command(path))
            .collect()
        }

        /// Pone al día lo que escribió esta copia y se queda con lo de las que
        /// ya no existen: el ejecutable, el idioma, y el tipo de las extensiones
        /// que ganaron o perdieron su aplicación. Devuelve cuántas cambiaron.
        pub fn refresh(&self) -> usize {
            let changed = self
                .registered()
                .iter()
                .filter(|ext| {
                    self.commands(ext)
                        .iter()
                        .any(|command| ours_or_gone(command, &self.exe))
                        && self.apply(ext, self.switches(ext)).unwrap_or(false)
                })
                .count();
            if changed > 0 {
                self.refresh_file_verb();
            }
            self.forget_missing_apps();
            changed
        }

        /// Las aplicaciones registradas de otras copias que ya no existen.
        fn forget_missing_apps(&self) {
            let apps = format!(r"{CLASSES}\Applications");
            for name in self.hive.subkeys(&apps) {
                let missing = self
                    .hive
                    .verb_command(&format!(r"{apps}\{name}\shell\open"))
                    .is_some_and(|command| {
                        points_to_missing_wterminal(&command)
                            && !command_points_to(&command, &self.exe)
                    });
                if is_wterminal_exe(&name) && missing {
                    self.hive.delete_tree(&format!(r"{apps}\{name}"));
                }
            }
        }

        /// Desinstalación: fuera lo de esta copia y lo de las que ya no
        /// existen. Lo de otra que sigue existiendo se queda.
        pub fn remove(&self) {
            let mut exts = self.registered();
            exts.extend(FILE_RUNNERS.iter().map(|runner| runner.ext.to_string()));
            for ext in exts {
                let command = |path: &str| self.hive.verb_command(path);
                let removable = |command: String| ours_or_gone(&command, &self.exe);
                for verb in [VERB_RUN, VERB_OPEN] {
                    if command(&verb_key(&ext, verb)).is_some_and(removable) {
                        self.remove_verb(&ext, verb);
                    }
                }
                // Sin tipo propio no es de nadie: si quedó algo que lo nombra,
                // sobra.
                let own = format!(r"{CLASSES}\{}\shell\open", own_prog_id(&ext));
                if command(&own).map_or(true, removable) {
                    self.stop_proposing(&ext);
                    self.stop_offering(&ext);
                }
            }
            // Con el tipo a nombre de otra copia, lo de arriba no la suelta.
            let app = self.applications_key();
            let command = self.hive.verb_command(&format!(r"{app}\shell\open"));
            if command.is_some_and(|command| ours_or_gone(&command, &self.exe)) {
                self.hive.delete_tree(&app);
            }
            self.forget_missing_apps();
            self.hand_over_card();
        }

        /// La ficha de Aplicaciones predeterminadas que se queda para otra copia
        /// no puede enseñar el icono de un ejecutable que se va.
        fn hand_over_card(&self) {
            let icon = self.hive.user_value(CAPABILITIES, "ApplicationIcon");
            if !icon.is_some_and(|icon| ours_or_gone(&icon, &self.exe)) {
                return;
            }
            let heir = self.registered().into_iter().find_map(|ext| {
                let own = format!(r"{CLASSES}\{}\shell\open", own_prog_id(&ext));
                Some(self.hive.verb_command(&own)?.split('"').nth(1)?.to_string())
            });
            if let Some(exe) = heir {
                let icon = format!("\"{exe}\",0");
                let _ = self.hive.put(CAPABILITIES, "ApplicationIcon", &icon);
            }
        }
    }

    /// Lo que dice Windows de una extensión: su tipo, su orden o el nombre de
    /// la aplicación que la abre.
    fn ask_windows(what: windows::Win32::UI::Shell::ASSOCSTR, ext: &str) -> Option<String> {
        use windows::core::{HSTRING, PCWSTR, PWSTR};
        use windows::Win32::UI::Shell::{AssocQueryStringW, ASSOCF_NONE};
        let mut buffer = vec![0u16; 2048];
        let mut size = buffer.len() as u32;
        // SAFETY: búfer propio con su tamaño; las cadenas viven en la llamada.
        unsafe {
            AssocQueryStringW(
                ASSOCF_NONE,
                what,
                &HSTRING::from(format!(".{ext}")),
                PCWSTR::null(),
                Some(PWSTR(buffer.as_mut_ptr())),
                &mut size,
            )
        }
        .ok()
        .ok()?;
        let end = buffer.iter().position(|unit| *unit == 0)?;
        let text = String::from_utf16_lossy(&buffer[..end]).trim().to_string();
        (!text.is_empty()).then_some(text)
    }

    /// Quién abre una extensión con doble clic, y su nombre si es otra
    /// aplicación.
    pub fn opener(ext: &str, exe: &str) -> (Opener, Option<String>) {
        use windows::Win32::UI::Shell::{
            ASSOCSTR_COMMAND, ASSOCSTR_FRIENDLYAPPNAME, ASSOCSTR_PROGID,
        };
        let opener = classify_opener(
            ext,
            ask_windows(ASSOCSTR_PROGID, ext).as_deref(),
            ask_windows(ASSOCSTR_COMMAND, ext).as_deref(),
            exe,
        );
        let name = (opener == Opener::Other)
            .then(|| ask_windows(ASSOCSTR_FRIENDLYAPPNAME, ext))
            .flatten();
        (opener, name)
    }

    /// Si una extensión se ofrece de fábrica: su programa está en el equipo o
    /// lo instala WTerminal.
    pub fn offered(runner: &FileRunner) -> bool {
        runner.is_ready(&crate::path_env::is_tool_installed)
            || runner
                .programs
                .iter()
                .any(|program| crate::packages::actions::installer_of(program, true).is_some())
    }

    fn custom_now() -> Vec<String> {
        custom_extensions(&crate::preferences::current().script_run_commands)
    }

    /// Una extensión, como está ahora; `terminal`, la predeterminada de Windows.
    pub fn association(
        scripts: &Scripts,
        ext: &str,
        terminal: &DefaultTerminalHandoff,
    ) -> ScriptAssociation {
        let console = !default_switchable(ext);
        let runner = runner_for(ext);
        let ready = runner.map_or(true, |runner| {
            runner.is_ready(&crate::path_env::is_tool_installed)
        });
        let on = scripts.switches(ext);
        let (mut opener, opener_name) = opener(ext, &scripts.exe);
        if opener == Opener::Console && terminal.enabled {
            opener = Opener::WTerminal;
        }
        ScriptAssociation {
            ext: ext.to_string(),
            name: runner.map_or_else(
                || ext.to_ascii_uppercase(),
                |runner| runner.name.to_string(),
            ),
            group: runner.map_or(CUSTOM_GROUP, |runner| runner.group.id()),
            missing: runner
                .filter(|_| !ready)
                .and_then(|runner| runner.programs.first().copied()),
            run: on.run,
            open: on.open,
            default_run: if console {
                terminal.enabled
            } else {
                on.default_run
            },
            default_available: !console || terminal.switchable(),
            console,
            opener,
            opener_name,
        }
    }

    /// Todas las extensiones, como están ahora: las de la tabla y las del
    /// usuario. Windows tarda en contestar por cada una, así que se le pregunta
    /// por varias a la vez.
    pub fn associations() -> Vec<ScriptAssociation> {
        const AT_ONCE: usize = 4;
        let exts: Vec<String> = FILE_RUNNERS
            .iter()
            .map(|runner| runner.ext.to_string())
            .chain(custom_now())
            .collect();
        let terminal = &default_terminal::status();
        std::thread::scope(|scope| {
            let parts: Vec<_> = exts
                .chunks(exts.len().div_ceil(AT_ONCE).max(1))
                .map(|part| {
                    scope.spawn(move || {
                        let hive = Hive::system();
                        let Ok(scripts) = Scripts::of_this_copy(&hive) else {
                            return Vec::new();
                        };
                        part.iter()
                            .map(|ext| association(&scripts, ext, terminal))
                            .collect()
                    })
                })
                .collect();
            parts
                .into_iter()
                .flat_map(|part| part.join().unwrap_or_default())
                .collect()
        })
    }

    /// Una asociación, o las de un grupo, desde Ajustes o la línea de órdenes;
    /// `None` si `item` no es ninguna.
    pub fn set_association_item(item: &str, enabled: bool) -> Option<Result<(), String>> {
        let (exts, what) = parse_association_item(item, &custom_now())?;
        let (own, console): (Vec<_>, Vec<_>) = exts
            .into_iter()
            .partition(|ext| what != "default" || default_switchable(ext));
        // En un Windows sin terminal predeterminada, el grupo cambia los demás.
        let terminal =
            !console.is_empty() && (own.is_empty() || default_terminal::status().switchable());
        let result = Scripts::of_this_copy(&Hive::system())
            .and_then(|scripts| scripts.set(&own, what, enabled))
            .and_then(|()| match terminal {
                true => default_terminal::set_enabled(enabled).map(|_| ()),
                false => Ok(()),
            });
        notify_association_change();
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_ON: Switches = Switches {
        run: true,
        open: false,
        default_run: true,
    };
    const ONLY_RUN: Switches = Switches {
        run: true,
        open: false,
        default_run: false,
    };

    /// Las que WTerminal no sabe instalar en Windows esperan a que su programa
    /// aparezca. La documentación las nombra todas, con su programa.
    #[test]
    fn las_que_esperan_a_su_programa_estan_en_la_documentacion() {
        let installable =
            |program: &&str| crate::packages::actions::installer_of(program, true).is_some();
        let mut waiting: Vec<String> = FILE_RUNNERS
            .iter()
            .filter(|runner| {
                !runner.programs.is_empty() && !runner.programs.iter().any(installable)
            })
            .map(|runner| format!("`.{}` `{}`", runner.ext, runner.programs[0]))
            .collect();
        let page = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../documentacion/sistema/integracion-con-windows/explorador-buscador-y-asociaciones.md",
        );
        let page = std::fs::read_to_string(page).unwrap();
        let table = page
            .split("### Las que esperan a su programa")
            .nth(1)
            .and_then(|rest| rest.split("\n### ").next())
            .expect("el apartado de las que esperan");
        let mut documented: Vec<String> = table
            .lines()
            .filter(|line| line.starts_with("| `."))
            .flat_map(|line| {
                let cells: Vec<&str> = line.split('|').map(str::trim).collect();
                let program = cells[2].split([' ', ',']).next().unwrap().to_string();
                cells[1]
                    .split(' ')
                    .map(|ext| format!("{ext} {program}"))
                    .collect::<Vec<_>>()
            })
            .collect();
        waiting.sort();
        documented.sort();
        assert_eq!(documented, waiting);
    }

    #[test]
    fn cada_verbo_tiene_su_clave_y_su_orden_del_contrato() {
        assert_eq!(
            verb_key("py", VERB_RUN),
            r"Software\Classes\SystemFileAssociations\.py\shell\WTerminal.Run"
        );
        let exe = r"C:\Program Files\WTerminal\wterminal.exe";
        assert_eq!(
            verb_command(exe, VERB_RUN),
            r#""C:\Program Files\WTerminal\wterminal.exe" run "%1""#
        );
        assert_eq!(
            verb_command(exe, VERB_OPEN),
            r#""C:\Program Files\WTerminal\wterminal.exe" edit "%1""#
        );
        assert_eq!(
            open_command(exe),
            r#""C:\Program Files\WTerminal\wterminal.exe" run "%1" %*"#
        );
        // Lo que escribe el registro lo entiende el contrato, con y sin
        // argumentos detrás del script.
        for args in [vec!["run", r"C:\x\a.py"], vec!["run", r"C:\x\a.py", "-v"]] {
            let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
            assert!(matches!(
                crate::app::open_contract::parse_cli(&args),
                Some(Ok(crate::app::open_contract::Cli::Open { .. }))
            ));
        }
    }

    #[test]
    fn la_primera_vez_todas_se_ofrecen_y_los_scripts_se_proponen() {
        let mut proposed = Vec::new();
        for ext in FILE_RUNNERS.iter().map(|runner| runner.ext) {
            let wanted = after_update(ext, 0, false, Switches::default());
            assert!(wanted.run && !wanted.open, "{ext}");
            if wanted.default_run {
                proposed.push(ext);
            }
        }
        proposed.sort_unstable();
        assert_eq!(
            proposed,
            [
                "bash", "cjs", "cts", "elv", "fish", "js", "ksh", "mjs", "mts", "mysh", "nu", "pl",
                "ps1", "py", "pyw", "rb", "sh", "ts", "vbs", "xsh", "zsh"
            ]
        );
        // Un .bat lo lanzan muchos programas: nunca se propone.
        assert!(!after_update("bat", 0, false, ALL_ON).default_run);
        assert!(!after_update("php", 0, false, Switches::default()).default_run);
        // Con los menús apagados no se pone nada.
        assert_eq!(
            after_update("sh", 0, true, Switches::default()),
            Switches::default()
        );
    }

    #[test]
    fn al_actualizar_solo_se_enciende_lo_que_llego_despues() {
        // Lo que tenía, se queda.
        assert_eq!(after_update("sh", 6, false, ALL_ON), ALL_ON);
        // Lo que apagó, no vuelve.
        assert_eq!(after_update("sh", 6, false, ONLY_RUN), ONLY_RUN);
        assert_eq!(
            after_update("sh", 6, false, Switches::default()),
            Switches::default()
        );
        // Lo que llegó con la 5 y con la 6, a quien tenía la 4.
        assert!(after_update("bash", 4, false, Switches::default()).default_run);
        assert!(after_update("sql", 5, false, Switches::default()).run);
        assert!(after_update("js", 5, false, ONLY_RUN).default_run);
        assert!(!after_update("js", 6, false, ONLY_RUN).default_run);
        // Con «Ejecutar en WTerminal», el otro verbo de antes de la 5 sobra;
        // si se encendió después, se respeta.
        let both = Switches {
            open: true,
            ..ONLY_RUN
        };
        assert!(!after_update("ps1", 4, false, both).open);
        assert!(after_update("ps1", 6, false, both).open);
        // Con los menús apagados no llega nada nuevo.
        assert_eq!(
            after_update("bash", 4, true, Switches::default()),
            Switches::default()
        );
    }

    #[test]
    fn quien_abre_una_extension_se_lee_de_lo_que_dice_windows() {
        let exe = r"C:\Program Files\WTerminal\wterminal.exe";
        let ask = r#"C:\Windows\system32\OpenWith.exe "%1""#;
        for (ext, prog_id, command, expected) in [
            (
                "sh",
                Some("WTerminal.Script.sh"),
                Some(open_command(exe)),
                Opener::WTerminal,
            ),
            // Elegida a mano buscando el programa.
            (
                "rb",
                Some(r"Applications\wterminal.exe"),
                Some(open_command(exe)),
                Opener::WTerminal,
            ),
            ("ps1", Some("Unknown"), Some(ask.to_string()), Opener::Ask),
            ("lua", None, None, Opener::Ask),
            (
                "bat",
                Some("batfile"),
                Some(r#""%1" %*"#.to_string()),
                Opener::Console,
            ),
            (
                "py",
                Some("Python.File"),
                Some(r#""C:\Windows\py.exe" "%L" %*"#.to_string()),
                Opener::Other,
            ),
        ] {
            assert_eq!(
                classify_opener(ext, prog_id, command.as_deref(), exe),
                expected,
                "{ext}"
            );
        }
        assert_eq!(
            serde_json::to_value(Opener::WTerminal).unwrap(),
            "wterminal"
        );
    }

    #[test]
    fn la_entrada_general_se_aparta_de_las_extensiones_con_la_suya() {
        let never = "=.exe OR =.com OR =.scr OR =.pif OR =.cpl OR =.msi OR =.msp OR =.lnk OR =.url OR =.dll OR =.sys";
        assert_eq!(
            file_verb_applies_to([]),
            format!("NOT System.FileExtension:({never})")
        );
        assert_eq!(
            file_verb_applies_to(["sh", "ps1"]),
            format!("NOT System.FileExtension:({never} OR =.sh OR =.ps1)")
        );
    }

    #[test]
    fn los_elementos_de_asociacion_se_leen_y_se_validan() {
        let custom = custom_extensions("cob=cobc {file}\n.F77=x\nPY=uv run {file}\nexe=x\ncob=y");
        // Lo de la tabla y lo de Windows no cuentan como del usuario.
        assert_eq!(custom, ["cob", "f77"]);
        let parse = |item: &str| parse_association_item(item, &custom);
        let is = |ext: &str, what: &'static str| Some((vec![ext.to_string()], what));
        assert_eq!(parse("assoc.py.run"), is("py", "run"));
        assert_eq!(parse("assoc..PS1.default"), is("ps1", "default"));
        assert_eq!(parse("assoc.wsl.open"), is("wsl", "open"));
        assert_eq!(parse("assoc.Cob.run"), is("cob", "run"));
        for wrong in [
            "assoc.exe.run",
            "assoc.otra.run",
            "assoc.py.borrar",
            "assoc.py",
            "assoc-group.otro.run",
            "assoc-group.shells",
            "otra.py.run",
            "menus",
        ] {
            assert_eq!(parse(wrong), None, "{wrong}");
        }
        // Un grupo entero: el del usuario y cada uno de los de la tabla.
        assert_eq!(
            parse("assoc-group.custom.run"),
            Some((custom.clone(), "run"))
        );
        let mut all = custom.len();
        for group in Group::ALL {
            let (exts, what) = parse(&format!("assoc-group.{}.open", group.id())).unwrap();
            assert!(!exts.is_empty() && what == "open", "{}", group.id());
            all += exts.len();
        }
        assert_eq!(all, custom.len() + FILE_RUNNERS.len());
        // El doble clic de un grupo es el de todas: también `.bat` y `.cmd`.
        let (exts, _) = parse("assoc-group.shells.default").unwrap();
        for ext in OPENED_BY_WINDOWS {
            assert!(exts.contains(&ext.to_string()), "{ext}");
            assert_eq!(parse(&format!("assoc.{ext}.default")), is(ext, "default"));
        }
        for ext in NEVER {
            assert!(runner_for(ext).is_none(), "{ext}");
        }
    }

    #[cfg(windows)]
    mod registro {
        use super::super::system::association;
        use super::super::*;
        use super::{ALL_ON, ONLY_RUN};
        use crate::platform::default_terminal::DefaultTerminalHandoff;
        use crate::platform::registry_hive::{TestHive, CLASSES};

        fn scripts(test: &TestHive) -> Scripts<'_> {
            scripts_at(test, r"C:\Program Files\WTerminal\wterminal.exe")
        }

        fn scripts_at<'a>(test: &'a TestHive, exe: &str) -> Scripts<'a> {
            Scripts {
                hive: &test.hive,
                exe: exe.to_string(),
                texts: Texts {
                    run: "Ejecutar en WTerminal".into(),
                    open: "Abrir con WTerminal".into(),
                    description: "Terminal".into(),
                    file_type: "Archivo de {type}".into(),
                },
            }
        }

        fn set(scripts: &Scripts, ext: &str, item: &str, on: bool) -> Result<(), String> {
            scripts.set(&[ext.to_string()], item, on)
        }

        fn table() -> impl Iterator<Item = &'static str> {
            FILE_RUNNERS.iter().map(|runner| runner.ext)
        }

        #[test]
        fn wterminal_se_registra_como_aplicacion_para_abrir_scripts() {
            let test = TestHive::new();
            let scripts = scripts(&test);
            scripts.apply("ps1", ONLY_RUN).unwrap();
            scripts.apply("sh", ONLY_RUN).unwrap();
            let hive = &test.hive;
            assert_eq!(
                hive.user_value(REGISTERED_APPS, APP_NAME).as_deref(),
                Some(CAPABILITIES)
            );
            assert_eq!(
                hive.user_value(CAPABILITIES, "ApplicationName").as_deref(),
                Some(APP_NAME)
            );
            assert_eq!(
                hive.user_value(&format!(r"{CAPABILITIES}\FileAssociations"), ".ps1")
                    .as_deref(),
                Some("WTerminal.Script.ps1")
            );
            assert_eq!(
                hive.verb_command(&format!(r"{CLASSES}\WTerminal.Script.ps1\shell\open")),
                Some(open_command(&scripts.exe))
            );
            assert_eq!(
                hive.user_value(&format!(r"{CLASSES}\WTerminal.Script.ps1"), "")
                    .as_deref(),
                Some("Archivo de PowerShell")
            );
            // El doble clic se queda como estaba: ni tipo ni propuesta.
            assert!(!hive.user_exists(&format!(r"{CLASSES}\.ps1")));
            assert!(!scripts.switches("ps1").default_run);
            // Al quitar la última, WTerminal deja de estar registrada y no
            // queda nada suyo.
            scripts.apply("ps1", Switches::default()).unwrap();
            assert!(hive.user_exists(CAPABILITIES));
            scripts.apply("sh", Switches::default()).unwrap();
            assert!(!hive.user_exists(CAPABILITIES));
            assert!(hive.user_value(REGISTERED_APPS, APP_NAME).is_none());
            assert_eq!(hive.subkeys(CLASSES), ["Applications"]);
            assert!(hive.subkeys(&format!(r"{CLASSES}\Applications")).is_empty());
        }

        #[test]
        fn el_doble_clic_se_propone_sin_tocar_el_programa_que_ya_lo_abre() {
            let test = TestHive::new();
            test.put_machine_class(".py", "", "Python.File");
            test.put_machine_class(r"Python.File\shell\open\command", "", "py.exe \"%1\"");
            // Un tipo que se quedó sin registrar no abre nada.
            test.put_machine_class(".fish", "", "fish_borrado");
            let scripts = scripts(&test);
            let hive = &test.hive;
            for ext in ["py", "mysh", "fish"] {
                scripts.apply(ext, ALL_ON).unwrap();
                assert_eq!(scripts.switches(ext), ALL_ON);
            }
            // De la extensión de otra aplicación, ni una clave: con
            // `OpenWithProgids` el archivo perdería su icono y su tipo.
            assert!(!hive.user_exists(&format!(r"{CLASSES}\.py")));
            assert!(!hive.user_exists(&format!(r"{CLASSES}\Python.File")));
            for ext in ["mysh", "fish"] {
                assert_eq!(
                    hive.user_value(&format!(r"{CLASSES}\.{ext}"), ""),
                    Some(own_prog_id(ext)),
                    "{ext}: no la abría nadie"
                );
            }
            // Con la elección del usuario tampoco se toca nada suyo.
            hive.put(&user_choice_key("sh"), "ProgId", r"Applications\code.exe")
                .unwrap();
            hive.put(
                &format!(r"{CLASSES}\Applications\code.exe\shell\open\command"),
                "",
                "code.exe \"%1\"",
            )
            .unwrap();
            scripts.apply("sh", ALL_ON).unwrap();
            assert_eq!(
                user_choice(hive, "sh").as_deref(),
                Some(r"Applications\code.exe")
            );
            assert_eq!(hive.user_value(&format!(r"{CLASSES}\.sh"), ""), None);
        }

        #[test]
        fn encender_y_apagar_deja_el_registro_como_estaba() {
            let test = TestHive::new();
            test.put_machine_class(".js", "", "JSFile");
            test.put_machine_class(r"JSFile\shell\open\command", "", "wscript.exe \"%1\"");
            let hive = &test.hive;
            // Lo de otros programas en las mismas claves.
            hive.put(&format!(r"{CLASSES}\.js\OpenWithProgids"), "VSCode.js", "")
                .unwrap();
            hive.put(&format!(r"{CLASSES}\*\shell\WTerminal"), "", "Abrir con")
                .unwrap();
            hive.put(REGISTERED_APPS, "Otra", r"Software\Otra\Capabilities")
                .unwrap();
            hive.put(
                &format!(r"{CLASSES}\Applications\code.exe"),
                "FriendlyAppName",
                "Code",
            )
            .unwrap();
            hive.put(
                &format!(r"{CLASSES}\SystemFileAssociations\.lua\shell\otro"),
                "",
                "Otro",
            )
            .unwrap();
            hive.put(r"Software\WTerminal", "nota", "x").unwrap();
            let scripts = scripts(&test);
            scripts.refresh_file_verb();
            let before = test.user_dump();
            let all: Vec<String> = table().map(str::to_string).collect();
            let switchable: Vec<String> = table()
                .filter(|ext| default_switchable(ext))
                .map(str::to_string)
                .collect();
            scripts.set(&all, "run", true).unwrap();
            scripts.set(&all, "open", true).unwrap();
            scripts.set(&switchable, "default", true).unwrap();
            assert_ne!(test.user_dump(), before);
            assert_eq!(scripts.registered().len(), all.len());
            assert!(hive
                .user_value(&format!(r"{CLASSES}\*\shell\WTerminal"), "AppliesTo")
                .unwrap()
                .contains("=.mysh"));
            for item in ["default", "open", "run"] {
                scripts.set(&all, item, false).unwrap();
            }
            assert_eq!(test.user_dump(), before);
        }

        #[test]
        fn una_extension_sin_programa_espera_a_que_aparezca() {
            let test = TestHive::new();
            let scripts = scripts(&test);
            let nothing = |_: &str| Switches::default();
            scripts.apply_defaults(0, false, &nothing, &|runner| {
                !["crystal", "raku"]
                    .iter()
                    .any(|tool| runner.programs.contains(tool))
            });
            assert_eq!(scripts.pending(), ["cr", "raku"]);
            assert_eq!(scripts.switches("cr"), Switches::default());
            assert_eq!(scripts.switches("jl"), ONLY_RUN);
            assert_eq!(scripts.switches("sh"), ALL_ON);
            // Sigue sin estar: no cambia nada.
            assert_eq!(scripts.offer_ready(&|_| false), 0);
            assert_eq!(scripts.pending(), ["cr", "raku"]);
            // Aparece uno.
            assert_eq!(scripts.offer_ready(&|runner| runner.ext == "cr"), 1);
            assert_eq!(scripts.switches("cr"), ONLY_RUN);
            assert_eq!(scripts.pending(), ["raku"]);
            // Lo que el usuario decide a mano ya no espera.
            set(&scripts, "raku", "run", false).unwrap();
            assert!(scripts.pending().is_empty());
            assert_eq!(scripts.offer_ready(&|_| true), 0);
            assert_eq!(scripts.switches("raku"), Switches::default());
            // Con los menús apagados no espera nada.
            let off = TestHive::new();
            let scripts = super::registro::scripts(&off);
            scripts.apply_defaults(0, true, &nothing, &|_| false);
            assert!(scripts.pending().is_empty());
            assert!(scripts.registered().is_empty());
        }

        #[test]
        fn una_extension_del_usuario_se_asocia_como_las_demas() {
            let test = TestHive::new();
            let scripts = scripts(&test);
            let before = test.user_dump();
            set(&scripts, "cob", "run", true).unwrap();
            set(&scripts, "cob", "default", true).unwrap();
            assert_eq!(scripts.switches("cob"), ALL_ON);
            assert_eq!(
                test.hive
                    .user_value(&format!(r"{CLASSES}\WTerminal.Script.cob"), "")
                    .as_deref(),
                Some("Archivo de COB")
            );
            assert_eq!(
                scripts.registered().into_iter().collect::<Vec<_>>(),
                ["cob"]
            );
            // Al desinstalar se va aunque no esté en la tabla.
            scripts.remove();
            assert!(scripts.registered().is_empty());
            for (path, _) in [(r"Software\Classes\.cob", ""), (CAPABILITIES, "")] {
                assert!(!test.hive.user_exists(path), "{path}");
            }
            assert!(before.iter().all(|line| test.user_dump().contains(line)));
        }

        /// Lo que se ve en Ajustes de un .bat es lo que pasa al abrirlo.
        #[test]
        fn el_doble_clic_de_un_bat_es_la_terminal_predeterminada() {
            let test = TestHive::new();
            let scripts = scripts(&test);
            let terminal = |enabled, supported| DefaultTerminalHandoff {
                enabled,
                supported,
                available: true,
                ..DefaultTerminalHandoff::default()
            };
            for ext in OPENED_BY_WINDOWS {
                let on = association(&scripts, ext, &terminal(true, true));
                assert!(on.console && on.default_run && on.default_available);
                assert_eq!(on.opener, Opener::WTerminal, "{ext}");
                let off = association(&scripts, ext, &terminal(false, true));
                assert!(!off.default_run && off.default_available);
                assert_eq!(off.opener, Opener::Console, "{ext}");
                assert!(!association(&scripts, ext, &terminal(false, false)).default_available);
            }
            // Las demás no dependen de ella.
            let sh = association(&scripts, "sh", &terminal(true, false));
            assert!(!sh.console && !sh.default_run && sh.default_available);
        }

        #[test]
        fn un_bat_lo_abre_siempre_windows() {
            let test = TestHive::new();
            let scripts = scripts(&test);
            for ext in OPENED_BY_WINDOWS {
                assert!(set(&scripts, ext, "default", true).is_err());
                scripts.apply(ext, ALL_ON).unwrap();
                assert!(!scripts.switches(ext).default_run);
                assert!(!test.hive.user_exists(&format!(r"{CLASSES}\.{ext}")));
                // Sin error al apagar algo que ya está apagado.
                set(&scripts, ext, "default", false).unwrap();
            }
        }

        #[test]
        fn el_icono_del_tipo_propio_siempre_se_puede_dibujar() {
            let test = TestHive::new();
            let system = crate::platform::expand_env_vars("%SystemRoot%");
            test.put_machine_class(".sh", "", "sh_auto_file");
            test.put_machine_class(
                r"sh_auto_file\DefaultIcon",
                "",
                r"%SystemRoot%\System32\shell32.dll,-153",
            );
            // El de PowerShell ISE no está en todos los Windows.
            test.put_machine_class(".ps1", "", "Microsoft.PowerShellScript.1");
            test.put_machine_class(
                r"Microsoft.PowerShellScript.1\DefaultIcon",
                "",
                r#""C:\no-existe\powershell_ise.exe",1"#,
            );
            let scripts = scripts(&test);
            let hive = &test.hive;
            for ext in table() {
                scripts.apply(ext, ONLY_RUN).unwrap();
                let icon = hive
                    .user_value(
                        &format!(r"{CLASSES}\WTerminal.Script.{ext}\DefaultIcon"),
                        "",
                    )
                    .unwrap();
                assert!(std::path::Path::new(&icon_file(&icon)).is_file(), "{icon}");
            }
            let icon_of = |ext: &str| {
                hive.user_value(
                    &format!(r"{CLASSES}\WTerminal.Script.{ext}\DefaultIcon"),
                    "",
                )
                .unwrap()
            };
            assert_eq!(icon_of("sh"), r"%SystemRoot%\System32\shell32.dll,-153");
            assert_eq!(
                icon_of("ps1"),
                format!(r"{system}\System32\WindowsPowerShell\v1.0\powershell.exe,0")
            );
        }

        #[test]
        fn lo_de_una_copia_que_ya_no_existe_pasa_a_esta() {
            let test = TestHive::new();
            let here = std::env::current_exe().unwrap();
            let old = scripts_at(&test, r"C:\no-existe\WTerminal-1.0.0-Portable.exe");
            old.apply("py", ALL_ON).unwrap();
            old.apply("rb", ONLY_RUN).unwrap();
            let new = scripts_at(&test, &here.to_string_lossy());
            assert_eq!(new.refresh(), 2);
            assert_eq!(new.refresh(), 0);
            assert_eq!(new.switches("py"), ALL_ON);
            assert_eq!(new.switches("rb"), ONLY_RUN);
            assert_eq!(
                test.hive
                    .verb_command(&format!(r"{CLASSES}\WTerminal.Script.py\shell\open")),
                Some(open_command(&new.exe))
            );
            assert!(!test.hive.user_exists(&format!(
                r"{CLASSES}\Applications\WTerminal-1.0.0-Portable.exe"
            )));
        }

        #[test]
        fn los_menus_siguen_al_idioma_y_lo_de_otra_copia_viva_no_se_toca() {
            let test = TestHive::new();
            let mut mine = scripts(&test);
            mine.apply("sh", ALL_ON).unwrap();
            assert_eq!(mine.refresh(), 0);
            mine.texts.run = "Run in WTerminal".into();
            mine.texts.file_type = "{type} file".into();
            assert_eq!(mine.refresh(), 1);
            assert_eq!(
                test.hive
                    .user_value(&verb_key("sh", VERB_RUN), "")
                    .as_deref(),
                Some("Run in WTerminal")
            );
            // Otra copia que existe (el ejecutable de las pruebas).
            let alive = std::env::current_exe().unwrap();
            let other = scripts_at(&test, &alive.to_string_lossy());
            other.apply("py", ALL_ON).unwrap();
            assert_eq!(mine.refresh(), 0);
            assert!(test
                .hive
                .verb_command(&verb_key("py", VERB_RUN))
                .unwrap()
                .contains(&other.exe));
        }

        #[test]
        fn el_tipo_de_una_extension_es_de_la_aplicacion_que_llegue_despues() {
            let test = TestHive::new();
            let scripts = scripts(&test);
            let class = format!(r"{CLASSES}\.nu");
            scripts.apply("nu", ALL_ON).unwrap();
            assert_eq!(test.hive.user_value(&class, ""), Some(own_prog_id("nu")));
            // Se instala una para todos los usuarios.
            test.put_machine_class(".nu", "", "Nushell.Script");
            test.put_machine_class(r"Nushell.Script\shell\open\command", "", "nu.exe \"%1\"");
            assert_eq!(scripts.refresh(), 1);
            assert_eq!(test.hive.user_value(&class, ""), None);
            // WTerminal sigue propuesta: Windows pregunta una vez.
            assert_eq!(scripts.switches("nu"), ALL_ON);
            assert_eq!(scripts.refresh(), 0);
        }

        #[test]
        fn al_desinstalar_una_copia_se_queda_lo_de_la_otra_que_existe() {
            let test = TestHive::new();
            let alive = std::env::current_exe().unwrap();
            let installed = scripts_at(&test, &alive.to_string_lossy());
            let portable = scripts_at(&test, r"C:\release\WTerminal-1.0.0-Portable.exe");
            let gone = scripts_at(&test, r"C:\no-existe\WTerminal-0.9.0-Portable.exe");
            portable.apply("py", ALL_ON).unwrap();
            // Una extensión que ofrecen las dos es de la última.
            portable.apply("sh", ALL_ON).unwrap();
            installed.apply("sh", ALL_ON).unwrap();
            gone.apply("rb", ALL_ON).unwrap();
            // La ficha es una para todas y tiene el icono de la que se va.
            let going = r#""C:\release\WTerminal-1.0.0-Portable.exe",0"#;
            test.hive
                .put(CAPABILITIES, "ApplicationIcon", going)
                .unwrap();
            portable.remove();
            assert_eq!(
                test.hive.user_value(CAPABILITIES, "ApplicationIcon"),
                Some(format!("\"{}\",0", alive.to_string_lossy()))
            );
            for ext in ["py", "rb"] {
                assert_eq!(portable.switches(ext), Switches::default(), "{ext}");
            }
            let apps = test.hive.subkeys(&format!(r"{CLASSES}\Applications"));
            assert_eq!(apps, [alive.file_name().unwrap().to_string_lossy()]);
            assert_eq!(installed.switches("sh"), ALL_ON);
            installed.remove();
            assert_eq!(installed.switches("sh"), Switches::default());
            assert!(!test.hive.user_exists(CAPABILITIES));
        }
    }
}
