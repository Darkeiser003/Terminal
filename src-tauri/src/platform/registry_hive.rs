//! El registro que lee y escribe la integración con Windows, y cómo se leen las
//! órdenes que hay en él.
//!
//! Se escribe en el del usuario; el del equipo solo se lee, salvo en la terminal
//! predeterminada de las consolas de administrador ([`Hive::machine`]). Las
//! pruebas trabajan en una rama aparte de HKCU con la misma forma, así que
//! ejercitan el código de verdad sin tocar el registro de quien las lanza.

/// El ejecutable al que llama una orden del registro (`"C:\x\a.exe" run "%1"`
/// o `C:\x\a.exe /x`), sin comillas.
pub fn command_exe(command: &str) -> Option<String> {
    let command = command.trim();
    let exe = match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => {
            // Sin comillas, hasta el `.exe` (las rutas pueden tener espacios).
            let lower = command.to_ascii_lowercase();
            let end = lower.find(".exe").map(|index| index + 4)?;
            &command[..end]
        }
    };
    let exe = exe.trim();
    (!exe.is_empty()).then(|| exe.to_string())
}

/// Si una orden (o el valor de App Paths) lanza `exe`: su primer argumento, con
/// o sin comillas, es esa ruta (sin distinguir mayúsculas ni barras). Al
/// desinstalar una copia sirve para quitar solo lo que escribió ella.
pub fn command_points_to(command: &str, exe: &str) -> bool {
    let normalize = |path: &str| path.trim().replace('/', "\\").to_lowercase();
    let (command, exe) = (normalize(command), normalize(exe));
    if command.is_empty() || exe.is_empty() {
        return false;
    }
    match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next() == Some(exe.as_str()),
        // Sin comillas (App Paths): la ruta entera, o la ruta y un espacio.
        None => command
            .strip_prefix(&exe)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace)),
    }
}

/// Si un ejecutable se llama como los de WTerminal (el instalado y los
/// portables, `WTerminal-1.0.0-Portable.exe`).
pub fn is_wterminal_exe(exe: &str) -> bool {
    let name = exe
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(exe)
        .to_ascii_lowercase();
    name.contains("wterminal") && name.ends_with(".exe")
}

/// Una orden de WTerminal cuyo ejecutable ya no existe: se movió, se borró el
/// portable o lo apartó un antivirus. Solo cuenta si el ejecutable parece de
/// WTerminal: lo de otros programas nunca se toca.
pub fn points_to_missing_wterminal(command: &str) -> bool {
    command_exe(command)
        .is_some_and(|exe| is_wterminal_exe(&exe) && !std::path::Path::new(&exe).is_file())
}

/// Lo único que cambia o quita una copia de WTerminal: lo suyo y lo de las que
/// ya no existen. Lo de otra copia que sigue existiendo se queda.
pub fn ours_or_gone(command: &str, exe: &str) -> bool {
    command_points_to(command, exe) || points_to_missing_wterminal(command)
}

#[cfg(windows)]
pub use system::*;

#[cfg(windows)]
mod system {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_ALL_ACCESS};
    use winreg::types::ToRegValue;
    use winreg::RegKey;

    /// Donde están las clases (tipos de archivo) dentro de cada raíz.
    pub const CLASSES: &str = r"Software\Classes";
    /// Lo que recuerda la integración: qué versión de lo de fábrica se aplicó
    /// y si el usuario la apagó.
    pub const STATE: &str = r"Software\WTerminal\WindowsIntegration";

    pub struct Hive {
        user: RegKey,
        machine: RegKey,
    }

    fn read(root: &RegKey, path: &str, name: &str) -> Option<String> {
        root.open_subkey(path)
            .and_then(|key| key.get_value::<String, _>(name))
            .ok()
    }

    impl Hive {
        /// El registro de verdad.
        pub fn system() -> Hive {
            Hive {
                user: RegKey::predef(HKEY_CURRENT_USER),
                machine: RegKey::predef(HKEY_LOCAL_MACHINE),
            }
        }

        /// El del equipo como si fuera el del usuario, para lo que un
        /// administrador registra para todos.
        pub fn machine() -> Hive {
            Hive {
                user: RegKey::predef(HKEY_LOCAL_MACHINE),
                machine: RegKey::predef(HKEY_LOCAL_MACHINE),
            }
        }

        /// Un texto del registro del usuario.
        pub fn user_value(&self, path: &str, name: &str) -> Option<String> {
            read(&self.user, path, name)
        }

        /// Un número del registro del usuario.
        pub fn user_number(&self, path: &str, name: &str) -> Option<u32> {
            self.user
                .open_subkey(path)
                .and_then(|key| key.get_value::<u32, _>(name))
                .ok()
        }

        pub fn user_exists(&self, path: &str) -> bool {
            self.user.open_subkey(path).is_ok()
        }

        /// Un texto de las clases del equipo (lo que ponen Windows y los
        /// instaladores para todos los usuarios).
        pub fn machine_class_value(&self, class: &str, name: &str) -> Option<String> {
            read(&self.machine, &format!(r"{CLASSES}\{class}"), name)
        }

        /// Un texto de las clases como lo ve Windows (`HKEY_CLASSES_ROOT`): lo
        /// del usuario manda sobre lo del equipo.
        pub fn class_value(&self, class: &str, name: &str) -> Option<String> {
            self.user_value(&format!(r"{CLASSES}\{class}"), name)
                .or_else(|| self.machine_class_value(class, name))
        }

        pub fn class_exists(&self, class: &str) -> bool {
            let path = format!(r"{CLASSES}\{class}");
            self.user_exists(&path) || self.machine.open_subkey(&path).is_ok()
        }

        /// Escribe un texto si no estaba ya. Devuelve si cambió algo.
        pub fn put(&self, path: &str, name: &str, value: &str) -> Result<bool, String> {
            if self.user_value(path, name).as_deref() == Some(value) {
                return Ok(false);
            }
            self.user
                .create_subkey(path)
                .and_then(|(key, _)| key.set_value(name, &value))
                .map(|()| true)
                .map_err(|error| format!("{path}: {error}"))
        }

        pub fn put_number(&self, path: &str, name: &str, value: u32) -> Result<(), String> {
            self.user
                .create_subkey(path)
                .and_then(|(key, _)| key.set_value(name, &value))
                .map_err(|error| format!("{path}: {error}"))
        }

        /// Cambia un texto que ya estaba sin cambiar su tipo (con variables sin
        /// expandir o normal).
        pub fn replace_text(&self, path: &str, name: &str, value: &str) -> Result<(), String> {
            let replace = || {
                let key = self.user.open_subkey_with_flags(path, KEY_ALL_ACCESS)?;
                let mut raw = value.to_reg_value();
                raw.vtype = key.get_raw_value(name)?.vtype;
                key.set_raw_value(name, &raw)
            };
            replace().map_err(|error: std::io::Error| format!("{path}: {error}"))
        }

        /// Un verbo del menú del Explorador: su texto, su icono (el del
        /// ejecutable), el escudo si pide administrador y su orden. Devuelve si
        /// cambió algo.
        pub fn put_verb(
            &self,
            path: &str,
            label: &str,
            exe: &str,
            command: &str,
            shield: bool,
        ) -> Result<bool, String> {
            let mut changed = self.put(path, "", label)?;
            changed |= self.put(path, "Icon", exe)?;
            if shield {
                changed |= self.put(path, "HasLUAShield", "")?;
            }
            changed |= self.put(&format!(r"{path}\command"), "", command)?;
            Ok(changed)
        }

        /// La orden de un verbo del usuario.
        pub fn verb_command(&self, path: &str) -> Option<String> {
            self.user_value(&format!(r"{path}\command"), "")
        }

        /// Borra un valor. Devuelve si estaba.
        pub fn delete_value(&self, path: &str, name: &str) -> bool {
            self.user
                .open_subkey_with_flags(path, KEY_ALL_ACCESS)
                .and_then(|key| key.delete_value(name))
                .is_ok()
        }

        /// Borra una clave con todo lo que cuelga de ella. Devuelve si estaba.
        pub fn delete_tree(&self, path: &str) -> bool {
            self.user_exists(path) && self.user.delete_subkey_all(path).is_ok()
        }

        pub fn value_names(&self, path: &str) -> Vec<String> {
            self.user.open_subkey(path).map_or_else(
                |_| Vec::new(),
                |key| key.enum_values().flatten().map(|(name, _)| name).collect(),
            )
        }

        pub fn subkeys(&self, path: &str) -> Vec<String> {
            self.user
                .open_subkey(path)
                .map_or_else(|_| Vec::new(), |key| key.enum_keys().flatten().collect())
        }

        /// Borra una clave del usuario si quedó vacía (sin valores ni
        /// subclaves), y después las de encima mientras también lo estén.
        /// Nunca llega a `base`.
        pub fn prune(&self, base: &str, key: &str) {
            let mut key_path = key.to_string();
            loop {
                let path = format!(r"{base}\{key_path}");
                // Si ya no está, se mira la de encima.
                if let Ok(key) = self.user.open_subkey(&path) {
                    let empty =
                        key.enum_keys().next().is_none() && key.enum_values().next().is_none();
                    drop(key);
                    if !empty || self.user.delete_subkey(&path).is_err() {
                        return;
                    }
                }
                match key_path.rsplit_once('\\') {
                    Some((parent, _)) => key_path = parent.to_string(),
                    None => return,
                }
            }
        }

        /// [`Hive::prune`] en las clases del usuario.
        pub fn prune_class(&self, class: &str) {
            self.prune(CLASSES, class);
        }
    }

    /// Una rama propia de HKCU con «usuario» y «equipo» de mentira, que se
    /// borra al terminar la prueba.
    #[cfg(test)]
    pub struct TestHive {
        pub hive: Hive,
        path: String,
    }

    #[cfg(test)]
    const TESTS: &str = r"Software\WTerminal-pruebas";

    #[cfg(test)]
    impl Default for TestHive {
        fn default() -> TestHive {
            TestHive::new()
        }
    }

    #[cfg(test)]
    impl TestHive {
        pub fn new() -> TestHive {
            use std::sync::atomic::{AtomicU32, Ordering};
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let path = format!(
                r"{TESTS}\{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let root = RegKey::predef(HKEY_CURRENT_USER);
            // Otra prueba que acaba puede llevarse la clave común, ya vacía,
            // mientras esta crea la suya debajo (ERROR_KEY_DELETED).
            let open = |name: &str| {
                let create = || root.create_subkey(format!(r"{path}\{name}"));
                (0..50)
                    .find_map(|_| match create() {
                        Err(error) if error.raw_os_error() == Some(1018) => {
                            std::thread::sleep(std::time::Duration::from_millis(2));
                            None
                        }
                        done => Some(done),
                    })
                    .unwrap_or_else(create)
                    .expect("rama de pruebas en HKCU")
                    .0
            };
            TestHive {
                hive: Hive {
                    user: open("user"),
                    machine: open("machine"),
                },
                path,
            }
        }

        /// El equipo de esta prueba, para escribir en él como administrador.
        pub fn machine(&self) -> Hive {
            let open = || {
                self.hive
                    .machine
                    .open_subkey_with_flags("", KEY_ALL_ACCESS)
                    .expect("equipo de pruebas")
            };
            Hive {
                user: open(),
                machine: open(),
            }
        }

        /// Un texto con variables sin expandir.
        pub fn put_expandable(&self, path: &str, name: &str, value: &str) {
            let mut raw = value.to_reg_value();
            raw.vtype = winreg::enums::REG_EXPAND_SZ;
            self.hive
                .user
                .create_subkey(path)
                .and_then(|(key, _)| key.set_raw_value(name, &raw))
                .expect("valor con variables");
        }

        /// Si un valor guarda sus variables sin expandir.
        pub fn is_expandable(&self, path: &str, name: &str) -> bool {
            self.hive
                .user
                .open_subkey(path)
                .and_then(|key| key.get_raw_value(name))
                .is_ok_and(|raw| raw.vtype == winreg::enums::REG_EXPAND_SZ)
        }

        /// Lo que pondría Windows o un instalador para todos los usuarios.
        pub fn put_machine_class(&self, class: &str, name: &str, value: &str) {
            self.hive
                .machine
                .create_subkey(format!(r"{CLASSES}\{class}"))
                .and_then(|(key, _)| key.set_value(name, &value))
                .expect("clase del equipo");
        }

        /// Los textos del registro del usuario: su clave, su nombre y su dato.
        pub fn user_texts(&self) -> Vec<(String, String, String)> {
            let mut out = Vec::new();
            let mut paths = vec![String::new()];
            while let Some(path) = paths.pop() {
                for name in self.hive.value_names(&path) {
                    if let Some(value) = self.hive.user_value(&path, &name) {
                        out.push((path.clone(), name, value));
                    }
                }
                paths.extend(self.hive.subkeys(&path).into_iter().map(|key| {
                    if path.is_empty() {
                        key
                    } else {
                        format!(r"{path}\{key}")
                    }
                }));
            }
            out
        }

        /// Todo lo que hay en el registro del usuario, para comparar antes y
        /// después.
        pub fn user_dump(&self) -> Vec<String> {
            fn walk(key: &RegKey, path: &str, out: &mut Vec<String>) {
                out.push(path.to_string());
                for (name, value) in key.enum_values().flatten() {
                    out.push(format!("{path}|{name}={value}"));
                }
                for name in key.enum_keys().flatten() {
                    if let Ok(child) = key.open_subkey(&name) {
                        walk(&child, &format!(r"{path}\{name}"), out);
                    }
                }
            }
            let mut out = Vec::new();
            walk(&self.hive.user, "", &mut out);
            out.sort();
            out
        }
    }

    #[cfg(test)]
    impl Drop for TestHive {
        fn drop(&mut self) {
            let root = RegKey::predef(HKEY_CURRENT_USER);
            let _ = root.delete_subkey_all(&self.path);
            // La carpeta de todas las pruebas, si esta era la última.
            if root
                .open_subkey(TESTS)
                .is_ok_and(|key| key.enum_keys().next().is_none())
            {
                let _ = root.delete_subkey(TESTS);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_ejecutable_de_una_orden_del_registro_se_lee_con_y_sin_comillas() {
        assert_eq!(
            command_exe(r#""C:\Program Files\Git\git-bash.exe" --no-cd "%L""#).as_deref(),
            Some(r"C:\Program Files\Git\git-bash.exe")
        );
        assert_eq!(
            command_exe(r"C:\Windows\System32\notepad.exe %1").as_deref(),
            Some(r"C:\Windows\System32\notepad.exe")
        );
        assert_eq!(command_exe("  "), None);
    }

    #[test]
    fn lo_de_una_copia_de_wterminal_que_ya_no_existe_se_reconoce() {
        let folder = tempfile::tempdir().unwrap();
        let here = folder.path().join("WTerminal-1.0.0-Portable.exe");
        std::fs::write(&here, "").unwrap();
        let here = here.to_string_lossy();
        let gone = here.replace("Portable", "Borrado");
        let run = |exe: &str| format!("\"{exe}\" run \"%1\"");
        assert!(points_to_missing_wterminal(&run(&gone)));
        assert!(!points_to_missing_wterminal(&run(&here)));
        // Lo de otros programas nunca, exista o no.
        assert!(!points_to_missing_wterminal(&run(r"C:\x\otro.exe")));
        // Una ruta sin comillas (App Paths, un icono) también.
        assert!(points_to_missing_wterminal(&gone));
        // Una copia toca lo suyo y lo de las que ya no están, no lo de otra.
        let mine = r"C:\Program Files\WTerminal\wterminal.exe";
        assert!(ours_or_gone(&run(mine), mine));
        assert!(ours_or_gone(&run(&gone), mine));
        assert!(!ours_or_gone(&run(&here), mine));
    }

    #[test]
    fn al_desinstalar_se_reconoce_lo_que_apunta_a_esta_copia() {
        let exe = r"C:\Program Files\WTerminal\wterminal.exe";
        assert!(command_points_to(&format!("\"{exe}\" run \"%1\""), exe));
        assert!(command_points_to(exe, exe));
        // Mayúsculas y barras no cuentan.
        assert!(command_points_to(
            r#""c:/program files/wterminal/WTERMINAL.EXE" open --cwd "%V""#,
            exe
        ));
        // Otra copia (un portable) u otro programa: no.
        assert!(!command_points_to(
            r#""C:\Users\u\release\WTerminal-1.0.0-Portable.exe" run "%1""#,
            exe
        ));
        assert!(!command_points_to(
            r#""C:\Program Files\WTerminal\wterminal.exe.bak" run "%1""#,
            exe
        ));
        assert!(!command_points_to("", exe));
        assert!(!command_points_to(exe, ""));
    }

    #[cfg(windows)]
    #[test]
    fn lo_del_usuario_manda_y_lo_del_equipo_solo_se_lee() {
        let test = TestHive::new();
        test.put_machine_class(".sh", "", "sh_auto_file");
        assert_eq!(
            test.hive.class_value(".sh", "").as_deref(),
            Some("sh_auto_file")
        );
        assert!(test.hive.put(r"Software\Classes\.sh", "", "Otro").unwrap());
        assert_eq!(test.hive.class_value(".sh", "").as_deref(), Some("Otro"));
        assert_eq!(
            test.hive.machine_class_value(".sh", "").as_deref(),
            Some("sh_auto_file")
        );
        // Escribir lo mismo no cuenta como cambio.
        assert!(!test.hive.put(r"Software\Classes\.sh", "", "Otro").unwrap());
    }

    #[cfg(windows)]
    #[test]
    fn un_texto_se_cambia_sin_cambiar_su_tipo() {
        let test = TestHive::new();
        test.put_expandable("a", "ruta", r"%USERPROFILE%\x");
        test.hive.put("a", "normal", "x").unwrap();
        test.hive
            .replace_text("a", "ruta", r"%USERPROFILE%\y")
            .unwrap();
        test.hive.replace_text("a", "normal", "y").unwrap();
        assert!(test.is_expandable("a", "ruta"));
        assert!(!test.is_expandable("a", "normal"));
        assert_eq!(
            test.hive.user_value("a", "ruta").as_deref(),
            Some(r"%USERPROFILE%\y")
        );
        assert_eq!(test.hive.user_value("a", "normal").as_deref(), Some("y"));
        // Lo que no está no se crea.
        assert!(test.hive.replace_text("a", "nada", "y").is_err());
        assert!(test.hive.replace_text("b", "", "y").is_err());
    }

    #[cfg(windows)]
    #[test]
    fn solo_se_podan_las_claves_vacias() {
        let test = TestHive::new();
        let hive = &test.hive;
        for class in ["batfile", "Python.File"] {
            hive.put(
                &format!(r"{CLASSES}\{class}\shell\WTerminal.Run"),
                "",
                "Ejecutar",
            )
            .unwrap();
        }
        hive.put(r"Software\Classes\Python.File", "", "Python")
            .unwrap();
        for class in ["batfile", "Python.File"] {
            hive.delete_tree(&format!(r"{CLASSES}\{class}\shell\WTerminal.Run"));
            // Se puede pedir desde la clave que ya no está.
            hive.prune_class(&format!(r"{class}\shell\WTerminal.Run"));
        }
        assert!(!hive.user_exists(r"Software\Classes\batfile"));
        // Tenía algo de otro programa: se queda, sin la subclave vacía.
        assert!(hive.user_exists(r"Software\Classes\Python.File"));
        assert!(!hive.user_exists(r"Software\Classes\Python.File\shell"));
        assert!(hive.user_exists(CLASSES));
    }
}
