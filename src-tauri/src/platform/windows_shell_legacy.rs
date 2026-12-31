//! Lo que registraban las versiones anteriores (hasta la 6 de lo de fábrica)
//! para el doble clic, y cómo se deshace.
//!
//! Cambiaban el verbo predeterminado, el «Abrir» y el icono de los tipos de
//! archivo de otras aplicaciones y fijaban la elección de «Abrir con». Al
//! actualizar todo eso vuelve a como estaba, y lo que el usuario tenía
//! encendido se registra de nuevo con lo que Windows documenta
//! (`script_associations`).

use super::registry_hive::{
    command_exe, is_wterminal_exe, points_to_missing_wterminal, Hive, CLASSES, STATE,
};
use super::script_associations::{
    own_prog_id, user_choice, user_choice_key, verb_key, Switches, FILE_EXTS, VERB_OPEN, VERB_RUN,
};
use std::collections::BTreeMap;

/// Las extensiones que asociaban.
const EXTENSIONS: &[&str] = &[
    "bat", "cmd", "ps1", "py", "sh", "bash", "zsh", "fish", "js", "mjs", "ts", "rb", "php", "pl",
    "lua", "r", "groovy", "vbs", "sql", "mysh",
];
/// Las clases que no son tipos de archivo.
const NOT_FILE_TYPES: &[&str] = &[
    "*",
    "Applications",
    "Directory",
    "Drive",
    "Folder",
    "SystemFileAssociations",
];
/// Lo que apuntaban para poder devolverlo.
const REMEMBERED: &[&str] = &[
    "PreviousDefaultVerb.",
    "WrittenUserChoice.",
    "OpenOverride.",
    "OpenOverridePrev.",
    "IconOverride.",
];

/// El tipo de archivo que mandaba en una extensión.
fn effective_type(hive: &Hive, ext: &str) -> String {
    user_choice(hive, ext)
        .or_else(|| hive.class_value(&format!(".{ext}"), ""))
        .filter(|class| !class.trim().is_empty())
        .unwrap_or_else(|| own_prog_id(ext))
}

fn remembered(hive: &Hive, name: String) -> Option<String> {
    hive.user_value(STATE, &name)
        .filter(|value| !value.is_empty())
}

/// Lo que tenía encendido cada extensión.
pub fn read(hive: &Hive) -> BTreeMap<&'static str, Switches> {
    EXTENSIONS
        .iter()
        .map(|ext| {
            let shell = format!(r"{}\shell", effective_type(hive, ext));
            let on = Switches {
                run: hive.user_exists(&verb_key(ext, VERB_RUN)),
                open: hive.user_exists(&verb_key(ext, VERB_OPEN)),
                default_run: hive.class_value(&shell, "").as_deref() == Some(VERB_RUN),
            };
            (*ext, on)
        })
        .collect()
}

/// Borra `class\rest` y las claves de encima que se queden vacías.
fn remove(hive: &Hive, class: &str, rest: &str) {
    if hive.delete_tree(&format!(r"{CLASSES}\{class}\{rest}")) {
        hive.prune_class(&format!(r"{class}\{rest}"));
    }
}

/// Deja el registro como estaba antes de esas versiones. Lo que no escribieron
/// ellas no se toca.
pub fn undo(hive: &Hive) {
    let previous_verbs: BTreeMap<String, String> = EXTENSIONS
        .iter()
        .filter_map(|ext| {
            let verb = remembered(hive, format!("PreviousDefaultVerb.{ext}"))?;
            Some((effective_type(hive, ext), verb))
        })
        .collect();
    for class in hive.subkeys(CLASSES) {
        if !NOT_FILE_TYPES.contains(&class.as_str()) {
            restore_default_verb(hive, &class, previous_verbs.get(&class));
        }
    }
    for ext in EXTENSIONS {
        // Solo la elección que escribió WTerminal; la del usuario se queda.
        let written = remembered(hive, format!("WrittenUserChoice.{ext}"));
        if written.is_some() && written == user_choice(hive, ext) {
            hive.delete_tree(&user_choice_key(ext));
            hive.prune(FILE_EXTS, &format!(".{ext}"));
        }
        for class in remembered(hive, format!("OpenOverride.{ext}"))
            .unwrap_or_default()
            .split(';')
            .filter(|class| !class.is_empty())
        {
            restore_open(hive, class);
        }
        if let Some(class) = remembered(hive, format!("IconOverride.{ext}")) {
            remove(hive, &class, "DefaultIcon");
        }
        for name in hive.subkeys(&format!(r"{CLASSES}\.{ext}\OpenWithList")) {
            if is_wterminal_exe(&name) {
                remove(hive, &format!(".{ext}"), &format!(r"OpenWithList\{name}"));
            }
        }
        remove_own_type(hive, ext);
    }
    for name in hive.subkeys(&format!(r"{CLASSES}\Applications")) {
        let open = format!(r"{CLASSES}\Applications\{name}\shell\open");
        let missing = hive
            .verb_command(&open)
            .is_some_and(|command| points_to_missing_wterminal(&command));
        if missing {
            remove(hive, "Applications", &name);
        }
    }
    for name in hive.value_names(STATE) {
        if REMEMBERED.iter().any(|prefix| name.starts_with(prefix)) {
            hive.delete_value(STATE, &name);
        }
    }
}

fn restore_default_verb(hive: &Hive, class: &str, previous: Option<&String>) {
    let shell = format!(r"{CLASSES}\{class}\shell");
    if hive.user_value(&shell, "").as_deref() == Some(VERB_RUN) {
        match previous {
            Some(verb) => {
                let _ = hive.put(&shell, "", verb);
            }
            None => {
                hive.delete_value(&shell, "");
            }
        }
    }
    remove(hive, class, &format!(r"shell\{VERB_RUN}"));
}

fn restore_open(hive: &Hive, class: &str) {
    let open = format!(r"{CLASSES}\{class}\shell\open");
    let ours = hive
        .verb_command(&open)
        .and_then(|command| command_exe(&command))
        .is_some_and(|exe| is_wterminal_exe(&exe));
    if !ours {
        return;
    }
    match remembered(hive, format!("OpenOverridePrev.{class}")) {
        Some(before) => {
            let _ = hive.put(&format!(r"{open}\command"), "", &before);
        }
        None => remove(hive, class, r"shell\open"),
    }
}

fn remove_own_type(hive: &Hive, ext: &str) {
    let own = own_prog_id(ext);
    let class = format!(r"{CLASSES}\.{ext}");
    if hive.user_value(&class, "").as_deref() == Some(own.as_str()) {
        hive.delete_value(&class, "");
        hive.prune_class(&format!(".{ext}"));
    }
    hive.delete_tree(&format!(r"{CLASSES}\{own}"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::registry_hive::TestHive;
    use crate::platform::script_associations::{Scripts, Texts, APP_NAME, REGISTERED_APPS};

    /// Una copia que ya no está: la de una que existe no se toca, y el equipo
    /// donde se prueba puede tener WTerminal instalado.
    const OLD_EXE: &str = r"C:\no existe\WTerminal\wterminal.exe";

    /// Un Windows con lo que ponen el sistema y los instaladores.
    fn windows() -> TestHive {
        let test = TestHive::new();
        for (ext, class, command) in [
            ("ps1", "Microsoft.PowerShellScript.1", r"notepad.exe %1"),
            ("bat", "batfile", r#""%1" %*"#),
            ("js", "JSFile", r#"wscript.exe "%1" %*"#),
            (
                "sh",
                "sh_auto_file",
                r#""C:\Git\git-bash.exe" --no-cd "%L" %*"#,
            ),
        ] {
            test.put_machine_class(&format!(".{ext}"), "", class);
            test.put_machine_class(&format!(r"{class}\shell\open\command"), "", command);
        }
        let hive = &test.hive;
        // Python instalado solo para el usuario, y un editor.
        for (path, name, value) in [
            (r".py", "", "Python.File"),
            (
                r"Python.File\shell\open\command",
                "",
                r#""C:\py\py.exe" "%L" %*"#,
            ),
            (r".sh\OpenWithList\code.exe", "", ""),
            (r"rbfile\shell", "", "edit"),
            (r".rb", "", "rbfile"),
            (r"Applications\code.exe\shell\open\command", "", "code.exe"),
        ] {
            hive.put(&format!(r"{CLASSES}\{path}"), name, value)
                .unwrap();
        }
        // El usuario eligió VS Code para `.lua`.
        hive.put(&user_choice_key("lua"), "ProgId", r"Applications\code.exe")
            .unwrap();
        hive.put(STATE, "AutoEnable", "1").unwrap();
        test
    }

    /// Lo que dejaba escrito la versión 6 al encender una extensión.
    fn old_version_enables(hive: &Hive, ext: &str) {
        let run = format!(r#""{OLD_EXE}" run "%1""#);
        let put = |path: &str, name: &str, value: &str| {
            hive.put(&format!(r"{CLASSES}\{path}"), name, value)
                .unwrap();
        };
        let state = |name: &str, value: &str| {
            hive.put(STATE, &format!("{name}.{ext}"), value).unwrap();
        };
        let class = effective_type(hive, ext);
        put(&format!(r".{ext}\OpenWithList\wterminal.exe"), "", "");
        put(r"Applications\wterminal.exe\shell\open\command", "", &run);
        put(
            r"Applications\wterminal.exe\SupportedTypes",
            &format!(".{ext}"),
            "",
        );
        hive.put_verb(&verb_key(ext, VERB_RUN), "Ejecutar", OLD_EXE, &run, false)
            .unwrap();
        if class == own_prog_id(ext) {
            put(&format!(".{ext}"), "", &class);
        }
        let shell = format!(r"{class}\shell");
        put(&format!(r"{shell}\{VERB_RUN}"), "", "Ejecutar");
        put(&format!(r"{shell}\{VERB_RUN}\command"), "", &run);
        let previous = hive
            .user_value(&format!(r"{CLASSES}\{shell}"), "")
            .unwrap_or_default();
        state("PreviousDefaultVerb", &previous);
        put(&shell, "", VERB_RUN);
        if user_choice(hive, ext).is_none() {
            hive.put(&user_choice_key(ext), "ProgId", &class).unwrap();
            hive.put(&user_choice_key(ext), "Hash", "x").unwrap();
            state("WrittenUserChoice", &class);
        }
        if ["ps1", "sh"].contains(&ext) {
            put(&format!(r"{class}\DefaultIcon"), "", "powershell.exe,0");
            state("IconOverride", &class);
        }
        if ["py", "sh"].contains(&ext) {
            let open = format!(r"{class}\shell\open\command");
            if let Some(before) = hive.user_value(&format!(r"{CLASSES}\{open}"), "") {
                hive.put(STATE, &format!("OpenOverridePrev.{class}"), &before)
                    .unwrap();
            }
            put(&open, "", &run);
            state("OpenOverride", &class);
        }
    }

    const ON: Switches = Switches {
        run: true,
        open: false,
        default_run: true,
    };

    #[test]
    fn lo_que_habia_encendido_se_lee_del_registro() {
        let test = windows();
        for ext in ["ps1", "py", "sh", "mysh", "bat", "rb"] {
            old_version_enables(&test.hive, ext);
        }
        hive_only_run(&test.hive, "lua");
        let had = read(&test.hive);
        for ext in ["ps1", "py", "sh", "mysh", "bat", "rb"] {
            assert_eq!(had[ext], ON, "{ext}");
        }
        assert_eq!(
            had["lua"],
            Switches {
                run: true,
                ..Switches::default()
            }
        );
        assert_eq!(had["js"], Switches::default());
    }

    fn hive_only_run(hive: &Hive, ext: &str) {
        hive.put_verb(&verb_key(ext, VERB_RUN), "Ejecutar", OLD_EXE, "x", false)
            .unwrap();
    }

    #[test]
    fn deshacer_deja_los_tipos_de_archivo_de_los_demas_como_estaban() {
        let test = windows();
        let before = test.user_dump();
        let all = ["ps1", "py", "sh", "mysh", "bat", "rb", "js"];
        for ext in all {
            old_version_enables(&test.hive, ext);
        }
        undo(&test.hive);
        // Lo del menú («Ejecutar en WTerminal») lo decide después
        // `script_associations`.
        for ext in all {
            test.hive.delete_tree(&verb_key(ext, VERB_RUN));
            test.hive
                .prune_class(&format!(r"SystemFileAssociations\.{ext}\shell"));
        }
        assert_eq!(test.user_dump(), before);
        // Sin nada que deshacer no cambia nada.
        undo(&test.hive);
        assert_eq!(test.user_dump(), before);
    }

    #[test]
    fn la_eleccion_que_hizo_el_usuario_despues_no_se_toca() {
        let test = windows();
        old_version_enables(&test.hive, "ps1");
        test.hive
            .put(&user_choice_key("ps1"), "ProgId", r"Applications\code.exe")
            .unwrap();
        undo(&test.hive);
        assert_eq!(
            user_choice(&test.hive, "ps1").as_deref(),
            Some(r"Applications\code.exe")
        );
        assert_eq!(
            user_choice(&test.hive, "lua").as_deref(),
            Some(r"Applications\code.exe")
        );
    }

    #[test]
    fn al_actualizar_queda_encendido_lo_mismo_sin_tocar_a_los_demas() {
        let test = windows();
        let others = test.user_dump();
        for ext in ["ps1", "py", "sh", "mysh", "bat"] {
            old_version_enables(&test.hive, ext);
        }
        let had = read(&test.hive);
        undo(&test.hive);
        let scripts = Scripts {
            hive: &test.hive,
            exe: OLD_EXE.to_string(),
            texts: Texts {
                run: "Ejecutar en WTerminal".into(),
                open: "Abrir con WTerminal".into(),
                description: "Terminal".into(),
                file_type: "Archivo de {type}".into(),
            },
        };
        let had = |ext: &str| had.get(ext).copied().unwrap_or_default();
        scripts.apply_defaults(6, false, &had, &|_| true);
        for ext in ["ps1", "py", "sh", "mysh"] {
            assert_eq!(scripts.switches(ext), ON, "{ext}");
        }
        // Un `.bat` lo abre Windows: su menú se queda y su doble clic es suyo.
        assert!(scripts.switches("bat").run && !scripts.switches("bat").default_run);
        // Lo que tenía apagado de aquella versión sigue apagado; lo nuevo, no.
        assert_eq!(scripts.switches("js"), Switches::default());
        assert!(scripts.switches("jl").run);
        assert_eq!(
            test.hive.user_value(REGISTERED_APPS, APP_NAME).as_deref(),
            Some(crate::platform::script_associations::CAPABILITIES)
        );
        let now = test.user_dump();
        for line in &others {
            assert!(now.contains(line), "falta {line}");
        }
        assert!(user_choice(&test.hive, "ps1").is_none());
    }
}
