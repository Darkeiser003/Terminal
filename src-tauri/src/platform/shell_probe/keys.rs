//! Las claves que las pruebas ponen en el registro de verdad del usuario, que
//! es donde mira el Explorador: solo con su propio nombre, y se quitan al
//! terminar. Si el proceso muere a mitad, las quita la siguiente pasada, o
//! Windows al cerrar la sesión.

use super::stand_in::MARK;
use crate::platform::registry_hive::{Hive, TestHive};
use crate::platform::script_associations::{notify_association_change, FILE_EXTS, REGISTERED_APPS};
use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard, PoisonError};
use winreg::enums::{HKEY_CURRENT_USER, KEY_ALL_ACCESS, REG_OPTION_VOLATILE};
use winreg::RegKey;

/// El registro del usuario es uno: las pruebas que escriben en él, o que miran
/// cómo está, van de una en una.
static TURN: Mutex<()> = Mutex::new(());

pub struct Turn(#[allow(dead_code)] MutexGuard<'static, ()>);

impl Turn {
    pub fn take() -> Turn {
        let turn = Turn(TURN.lock().unwrap_or_else(PoisonError::into_inner));
        if !leftovers().is_empty() {
            clean();
            notify_association_change();
        }
        turn
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        clean();
    }
}

/// Las aplicaciones que Windows ya ha enseñado al usuario para cada extensión.
pub const SHOWN_APPS: &str =
    r"Software\Microsoft\Windows\CurrentVersion\ApplicationAssociationToasts";
/// Los nombres que ha leído de los programas.
pub const APP_NAMES: &str =
    r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache";

/// Dónde pueden quedar claves de las pruebas: en la propia clave, o en `dentro`
/// de cada una de sus subclaves.
const PLACES: &[(&str, &str)] = &[
    ("Software", ""),
    (r"Software\Classes", ""),
    (r"Software\Classes\Applications", ""),
    (r"Software\Classes\SystemFileAssociations", ""),
    (r"Software\Classes\SystemFileAssociations", r"\shell"),
    (r"Software\Classes\*\shell", ""),
    (r"Software\Classes\Directory\shell", ""),
    (r"Software\Classes\Directory\Background\shell", ""),
    (r"Software\Classes\Drive\shell", ""),
    (r"Software\Microsoft\Windows\CurrentVersion\App Paths", ""),
    // Las extensiones que ha visto el Explorador las apunta él.
    (FILE_EXTS, ""),
];

/// Las claves de las pruebas que hay en el registro.
pub fn leftovers() -> Vec<String> {
    let hive = Hive::system();
    let mut found = Vec::new();
    for (place, inside) in PLACES {
        let parents = if inside.is_empty() {
            vec![place.to_string()]
        } else {
            let keys = hive.subkeys(place).into_iter();
            keys.map(|key| format!(r"{place}\{key}{inside}")).collect()
        };
        for parent in parents {
            let keys = hive.subkeys(&parent).into_iter();
            found.extend(
                keys.filter(|key| key.contains(MARK))
                    .map(|key| format!(r"{parent}\{key}")),
            );
        }
    }
    for place in [REGISTERED_APPS, SHOWN_APPS, APP_NAMES] {
        let names = hive.value_names(place).into_iter();
        found.extend(
            names
                .filter(|name| name.contains(MARK))
                .map(|name| format!("{place}|{name}")),
        );
    }
    found
}

fn clean() {
    for found in leftovers() {
        match found.split_once('|') {
            Some((key, name)) => {
                if let Ok(key) = user().open_subkey_with_flags(key, KEY_ALL_ACCESS) {
                    let _ = key.delete_value(name);
                }
            }
            None => {
                let _ = user().delete_subkey_all(found);
            }
        }
    }
}

pub struct Scratch<'a> {
    /// Las claves con el nombre de las pruebas.
    trees: BTreeSet<String>,
    /// Los valores con ese nombre en claves de otros.
    values: BTreeSet<(String, String)>,
    /// Las claves sin ese nombre que no existían.
    parents: BTreeSet<String>,
    _turn: &'a Turn,
}

fn user() -> RegKey {
    RegKey::predef(HKEY_CURRENT_USER)
}

/// Hasta la primera parte de la ruta con el nombre de las pruebas.
fn marked_root(path: &str) -> Option<String> {
    let mut root = String::new();
    for part in path.split('\\') {
        if !root.is_empty() {
            root.push('\\');
        }
        root.push_str(part);
        if part.contains(MARK) {
            return Some(root);
        }
    }
    None
}

impl<'a> Scratch<'a> {
    pub fn new(turn: &'a Turn) -> Scratch<'a> {
        Scratch {
            trees: BTreeSet::new(),
            values: BTreeSet::new(),
            parents: BTreeSet::new(),
            _turn: turn,
        }
    }

    /// Escribe un valor. La clave o el valor tienen que llevar el nombre de las
    /// pruebas: lo demás no se toca.
    pub fn write(&mut self, path: &str, name: &str, value: &str) {
        let root = marked_root(path);
        assert!(
            root.is_some() || name.contains(MARK),
            "{path}|{name} no es de las pruebas"
        );
        let own = root.as_deref().unwrap_or(path);
        let mut parent = String::new();
        for part in own.split('\\') {
            if !parent.is_empty() {
                parent.push('\\');
            }
            parent.push_str(part);
            if !parent.contains(MARK) && user().open_subkey(&parent).is_err() {
                self.parents.insert(parent.clone());
            }
        }
        match root {
            Some(root) => {
                self.trees.insert(root);
            }
            None => {
                self.values.insert((path.to_string(), name.to_string()));
            }
        }
        user()
            .create_subkey_with_options_flags(path, REG_OPTION_VOLATILE, KEY_ALL_ACCESS)
            .and_then(|(key, _)| key.set_value(name, &value))
            .unwrap_or_else(|error| panic!("{path}|{name}: {error}"));
    }

    /// Un texto en las clases del usuario.
    pub fn class(&mut self, class: &str, name: &str, value: &str) {
        self.write(&format!(r"Software\Classes\{class}"), name, value);
    }

    /// Pone de verdad lo que el código de WTerminal escribió en un registro de
    /// pruebas, con el nombre de las pruebas en vez del suyo.
    pub fn mirror(&mut self, test: &TestHive) {
        for (path, name, value) in test.user_texts() {
            let path: Vec<String> = path.split('\\').map(renamed).collect();
            self.write(&path.join(r"\"), &renamed(&name), &renamed_text(&value));
        }
    }
}

/// Una parte de una ruta, o el nombre de un valor.
fn renamed(part: &str) -> String {
    match part {
        "WTerminal" | "wterminal" => MARK.to_string(),
        "wterminal.exe" => format!("{MARK}.exe"),
        "terminal.exe" => format!("{MARK}-terminal.exe"),
        _ => renamed_text(part),
    }
}

/// Un dato: el tipo de archivo y la ficha de la aplicación; las órdenes ya
/// llevan el programa de las pruebas.
fn renamed_text(text: &str) -> String {
    match text.strip_prefix("WTerminal.") {
        Some(rest) => format!("{MARK}.{rest}"),
        None => text.replace(r"Software\WTerminal\", &format!(r"Software\{MARK}\")),
    }
}

impl Drop for Scratch<'_> {
    fn drop(&mut self) {
        for (path, name) in &self.values {
            if let Ok(key) = user().open_subkey_with_flags(path, KEY_ALL_ACCESS) {
                let _ = key.delete_value(name);
            }
        }
        for path in &self.trees {
            let _ = user().delete_subkey_all(path);
        }
        // Las de dentro antes que las de fuera, y solo vacías.
        for path in self.parents.iter().rev() {
            let empty = user().open_subkey(path).is_ok_and(|key| {
                key.enum_keys().next().is_none() && key.enum_values().next().is_none()
            });
            if empty {
                let _ = user().delete_subkey(path);
            }
        }
        notify_association_change();
    }
}
