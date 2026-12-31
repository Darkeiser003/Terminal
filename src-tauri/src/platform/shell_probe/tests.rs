//! WTerminal en el Explorador, comprobado con el Explorador.

use super::explorer::{self, Handler, MenuItem, Outcome, Target};
use super::keys::{leftovers, Scratch, Turn};
use super::stand_in::{Call, StandIn, MARK};
use crate::app::open_contract::{parse_cli, Cli, OpenRequest};
use crate::platform::explorer_menus::{Labels, Menus, Part, VERB_ADMIN};
use crate::platform::registry_hive::{Hive, TestHive};
use crate::platform::script_associations::{
    associations, opener, Opener, Scripts, Switches, Texts, APP_NAME, FILE_EXTS, OPENED_BY_WINDOWS,
    VERB_RUN,
};
use crate::scripts::runners::FILE_RUNNERS;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Extensiones que no son de ninguna aplicación.
const EXT: &str = "wtprueba1";
const OTHER_EXT: &str = "wtprueba9";

/// El tipo de los archivos de la otra aplicación.
const OWNER_TYPE: &str = "Archivo de la otra";

const RUN: &str = "wtprueba ejecutar";
const OPEN: &str = "wtprueba abrir";
const HERE: &str = "wtprueba aquí";
const ADMIN: &str = "wtprueba administrador";

const OFFERED: Switches = Switches {
    run: true,
    open: false,
    default_run: false,
};
const PROPOSED: Switches = Switches {
    default_run: true,
    ..OFFERED
};

/// WTerminal puesta en Windows con el nombre de las pruebas. Sus claves se
/// quitan antes que su programa.
struct Registered<'a> {
    keys: Scratch<'a>,
    app: StandIn,
}

fn register(turn: &Turn, write: impl FnOnce(&TestHive, &Scripts, &Menus)) -> Registered<'_> {
    let app = StandIn::new("WTerminal-wtprueba");
    let test = TestHive::new();
    let scripts = Scripts {
        hive: &test.hive,
        exe: app.exe(),
        texts: Texts {
            run: RUN.into(),
            open: OPEN.into(),
            description: "Pruebas de WTerminal".into(),
            file_type: "Archivo de {type}".into(),
        },
    };
    let menus = Menus {
        hive: &test.hive,
        exe: app.exe(),
        labels: Labels {
            here: HERE.into(),
            open_with: OPEN.into(),
            admin: ADMIN.into(),
        },
    };
    write(&test, &scripts, &menus);
    let mut keys = Scratch::new(turn);
    keys.mirror(&test);
    crate::platform::script_associations::notify_association_change();
    Registered { keys, app }
}

impl Registered<'_> {
    /// Otra aplicación que ya abre unas extensiones.
    fn owner(&mut self, exts: &[&str]) -> StandIn {
        let owner = StandIn::new("otra-wtprueba");
        let command = format!("\"{}\" \"%1\"", owner.exe());
        // Un tipo propio en cada prueba: el Explorador recuerda los que se borran.
        let class = format!("wtprueba.Otra.{}", exts[0]);
        for ext in exts {
            self.keys.class(&format!(".{ext}"), "", &class);
        }
        self.keys
            .class(&format!(r"{class}\shell\open\command"), "", &command);
        self.keys.class(&class, "", OWNER_TYPE);
        self.keys.class(
            &format!(r"{class}\DefaultIcon"),
            "",
            r"C:\Windows\regedit.exe,0",
        );
        crate::platform::script_associations::notify_association_change();
        owner
    }
}

/// Una carpeta para los archivos de una prueba, con su ruta larga.
struct Folder(tempfile::TempDir);

impl Folder {
    fn new() -> Folder {
        Folder(tempfile::tempdir().expect("carpeta de pruebas"))
    }

    fn path(&self) -> PathBuf {
        let path = self.0.path().canonicalize().expect("carpeta de pruebas");
        PathBuf::from(path.to_string_lossy().trim_start_matches(r"\\?\"))
    }

    fn file(&self, name: &str) -> PathBuf {
        let path = self.path().join(name);
        std::fs::write(&path, "x").unwrap_or_else(|error| panic!("{name}: {error}"));
        path
    }

    fn folder(&self, name: &str) -> PathBuf {
        let path = self.path().join(name);
        std::fs::create_dir(&path).unwrap_or_else(|error| panic!("{name}: {error}"));
        path
    }
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn one(path: &Path) -> Target {
    Target::Items(vec![path.to_path_buf()])
}

/// El nombre de un verbo de WTerminal en las pruebas.
fn verb(name: &str) -> String {
    name.replace("WTerminal", MARK)
}

/// Las entradas de las pruebas en un menú.
fn own(menu: &[MenuItem]) -> Vec<&str> {
    menu.iter()
        .map(|item| item.label.as_str())
        .filter(|label| label.starts_with(MARK))
        .collect()
}

/// Lo que entiende WTerminal de una llamada.
fn request(call: &Call) -> OpenRequest {
    match parse_cli(&call.args) {
        Some(Ok(Cli::Open { request, .. })) => request,
        other => panic!("{call:?}: {other:?}"),
    }
}

fn exes(handlers: &[Handler]) -> Vec<&str> {
    handlers
        .iter()
        .map(|handler| handler.exe.as_str())
        .collect()
}

#[test]
#[ignore = "registra WTerminal en el Explorador con otro nombre: npm run test:windows-shell"]
fn cada_extension_tiene_su_entrada_y_sale_en_abrir_con() {
    let turn = Turn::take();
    let table: Vec<&str> = FILE_RUNNERS.iter().map(|runner| runner.ext).collect();
    let ask = |ext: &str| (explorer::open_with(ext), opener(ext, "no-existe.exe"));
    let before: Vec<_> = table.iter().map(|ext| ask(ext)).collect();
    let windows = register(&turn, |_, scripts, menus| {
        menus.set(Part::Menus, true).unwrap();
        for ext in &table {
            scripts.apply(ext, OFFERED).unwrap();
        }
        scripts.refresh_file_verb();
    });
    let exe = windows.app.exe();
    let folder = Folder::new();
    let mut wrong = Vec::new();
    for (ext, (apps, opened_by)) in table.iter().zip(before) {
        let mut check = |ok: bool, what: String| {
            if !ok {
                wrong.push(format!(".{ext}: {what}"));
            }
        };
        // Una sola entrada: la suya, sin la general de cualquier archivo.
        let menu = explorer::menu_of(one(&folder.file(&format!("prueba.{ext}"))));
        check(own(&menu) == [RUN], format!("en el menú, {:?}", own(&menu)));
        // En «Abrir con», una vez y la primera, detrás de la que la abre (y de
        // la WTerminal que tenga puesta el usuario).
        let (now, still_opened_by) = ask(ext);
        let ours: Vec<usize> = (0..now.len())
            .filter(|index| now[*index].exe == exe)
            .collect();
        let names: Vec<&str> = now.iter().map(|app| app.name.as_str()).collect();
        let before_ours = |place: usize| names[..place].iter().filter(|name| **name != APP_NAME);
        check(
            matches!(ours[..], [place] if names[place] == APP_NAME && before_ours(place).count() <= 1),
            format!("en «Abrir con», {names:?}"),
        );
        // Lo demás sigue como estaba: las otras y el doble clic.
        let others: Vec<Handler> = now.iter().filter(|app| app.exe != exe).cloned().collect();
        check(others == apps, format!("de {apps:?} a {others:?}"));
        check(
            still_opened_by == opened_by,
            format!("la abría {opened_by:?} y ahora {still_opened_by:?}"),
        );
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
#[ignore = "registra WTerminal en el Explorador con otro nombre: npm run test:windows-shell"]
fn un_archivo_llega_entero_desde_el_menu_abrir_con_y_doble_clic() {
    let turn = Turn::take();
    let windows = register(&turn, |_, scripts, _| {
        scripts.apply(EXT, PROPOSED).unwrap();
    });
    // Sin otra aplicación, la abre ella.
    assert_eq!(opener(EXT, &windows.app.exe()).0, Opener::WTerminal);
    let folder = Folder::new();
    let (kind, _) = explorer::looks(&folder.file(&format!("tipo.{EXT}")));
    assert_eq!(kind, format!("Archivo de {}", EXT.to_uppercase()));
    for name in [
        "a b",
        "ñandú (1) & más",
        "100% %PATH% ^!",
        "it's [x] {y} #1, ;=+~`@$",
        "日本 🦀",
        "-guion",
        "--admin",
    ] {
        let file = folder.file(&format!("{name}.{EXT}"));
        let expected = ["run".to_string(), text(&file)];
        explorer::click(one(&file), &verb(VERB_RUN)).unwrap();
        assert_eq!(windows.app.call().args, expected, "en el menú");
        explorer::choose_in_open_with(EXT, &windows.app.exe(), std::slice::from_ref(&file))
            .unwrap();
        assert_eq!(windows.app.call().args, expected, "en «Abrir con»");
        explorer::open(&text(&file), "").unwrap();
        let call = windows.app.call();
        assert_eq!(call.args, expected, "con doble clic");
        assert_eq!(request(&call).run, Some(text(&file)));
    }
    // En mayúsculas es la misma extensión.
    let file = folder.file(&format!("GRITA.{}", EXT.to_uppercase()));
    assert_eq!(own(&explorer::menu_of(one(&file))), [RUN]);
    // Los argumentos con los que otro programa abre un script le llegan.
    explorer::open(&text(&file), r#"-v "dos palabras" 100%"#).unwrap();
    let request = request(&windows.app.call());
    assert_eq!(request.run, Some(text(&file)));
    assert_eq!(request.args, ["-v", "dos palabras", "100%"]);
}

#[test]
#[ignore = "registra WTerminal en el Explorador con otro nombre: npm run test:windows-shell"]
fn varios_archivos_a_la_vez_se_abren_todos() {
    let turn = Turn::take();
    let windows = register(&turn, |_, scripts, _| {
        scripts.apply(EXT, OFFERED).unwrap();
    });
    let folder = Folder::new();
    let files: Vec<PathBuf> = ["a", "b", "c"]
        .iter()
        .map(|name| folder.file(&format!("{name}.{EXT}")))
        .collect();
    let expected: Vec<Vec<String>> = files
        .iter()
        .map(|file| vec!["run".to_string(), text(file)])
        .collect();
    let received = || -> Vec<Vec<String>> {
        let calls = windows.app.calls(files.len());
        calls.into_iter().map(|call| call.args).collect()
    };
    explorer::click(Target::Items(files.clone()), &verb(VERB_RUN)).unwrap();
    assert_eq!(received(), expected, "en el menú");
    explorer::choose_in_open_with(EXT, &windows.app.exe(), &files).unwrap();
    assert_eq!(received(), expected, "en «Abrir con»");
}

#[test]
#[ignore = "registra WTerminal en el Explorador con otro nombre: npm run test:windows-shell"]
fn las_carpetas_y_los_discos_se_abren_en_su_sitio() {
    let turn = Turn::take();
    let windows = register(&turn, |_, scripts, menus| {
        menus.set(Part::Menus, true).unwrap();
        menus.set(Part::Admin, true).unwrap();
        scripts.apply(EXT, OFFERED).unwrap();
        scripts.refresh_file_verb();
    });
    let folder = Folder::new();
    let inside = folder.folder("a b ñ & (1)");
    let disk = PathBuf::from(format!(r"{}\", std::env::var("SystemDrive").unwrap()));
    for (target, expected) in [
        (one(&inside), &inside),
        (Target::Background(inside.clone()), &inside),
        (one(&disk), &disk),
        (Target::Background(disk.clone()), &disk),
    ] {
        let menu = explorer::menu_of(target.clone());
        assert_eq!(own(&menu), [HERE, ADMIN], "{target:?}");
        let shield = menu.iter().find(|item| item.label == ADMIN).unwrap().image;
        assert!(shield, "sin escudo en {target:?}");
        for (name, admin) in [("WTerminal", false), (VERB_ADMIN, true)] {
            explorer::click(target.clone(), &verb(name)).unwrap();
            let request = request(&windows.app.call());
            assert_eq!(request.cwd, Some(text(expected)), "{name} en {target:?}");
            assert_eq!(request.admin, admin, "{name} en {target:?}");
            assert!(!request.runs_something());
        }
    }
    // Los archivos no llevan nada de esto.
    for name in [format!("nota.{OTHER_EXT}"), "LEEME".to_string()] {
        let file = folder.file(&name);
        assert_eq!(own(&explorer::menu_of(one(&file))), [""; 0], "{name}");
    }
    let script = folder.file(&format!("script.{EXT}"));
    assert_eq!(own(&explorer::menu_of(one(&script))), [RUN]);
}

/// «Abrir con WTerminal» en cualquier archivo: con su casilla, en los que no
/// tienen entrada propia, y nunca en los programas ni en los accesos directos.
#[test]
#[ignore = "registra WTerminal en el Explorador con otro nombre: npm run test:windows-shell"]
fn cualquier_archivo_se_abre_con_wterminal_menos_los_programas() {
    let turn = Turn::take();
    let windows = register(&turn, |_, scripts, menus| {
        menus.set(Part::AnyFile, true).unwrap();
        scripts.apply(EXT, OFFERED).unwrap();
        scripts.refresh_file_verb();
    });
    let folder = Folder::new();
    for name in [
        format!("nota.{OTHER_EXT}"),
        "nota.txt".into(),
        "LEEME".into(),
    ] {
        let file = folder.file(&name);
        assert_eq!(own(&explorer::menu_of(one(&file))), [OPEN], "{name}");
        explorer::click(one(&file), &verb("WTerminal")).unwrap();
        assert_eq!(request(&windows.app.call()).cwd, Some(text(&file)));
    }
    for name in [
        "programa.exe",
        "instalador.msi",
        "acceso.lnk",
        "biblioteca.dll",
    ] {
        let file = folder.file(name);
        assert_eq!(own(&explorer::menu_of(one(&file))), [""; 0], "{name}");
    }
    let script = folder.file(&format!("script.{EXT}"));
    assert_eq!(own(&explorer::menu_of(one(&script))), [RUN]);
}

/// Con otra aplicación que ya la abre, decide el usuario: el archivo conserva su
/// icono y su tipo, Windows pregunta con la otra la primera y WTerminal detrás,
/// y WTerminal no se queda con él por haberla usado una vez.
#[test]
#[ignore = "registra WTerminal en el Explorador con otro nombre: npm run test:windows-shell"]
fn la_extension_de_otra_aplicacion_la_decide_el_usuario() {
    let folder = Folder::new();
    let turn = Turn::take();
    // Sin WTerminal, la otra la abre sin preguntar.
    let mut windows = register(&turn, |_, _, _| {});
    let owner = windows.owner(&[EXT]);
    let file = folder.file(&format!("a.{EXT}"));
    let click = explorer::double_click(&file, || owner.used());
    assert_eq!(click, Outcome::Opens);
    assert_eq!(owner.call().args, [text(&file)]);
    let looks = explorer::looks(&file);
    assert_eq!(looks.0, OWNER_TYPE);
    drop(windows);
    for (switches, ext, used) in [
        (PROPOSED, "wtprueba4", "wtprueba5"),
        (OFFERED, "wtprueba2", "wtprueba3"),
    ] {
        let mut windows = register(&turn, |test, scripts, _| {
            test.put_machine_class(r"wtprueba.Otra\shell\open\command", "", "otra.exe \"%1\"");
            for ext in [ext, used] {
                test.put_machine_class(&format!(".{ext}"), "", "wtprueba.Otra");
                scripts.apply(ext, switches).unwrap();
            }
        });
        let owner = windows.owner(&[ext, used]);
        for ext in [ext, used] {
            let offered = explorer::open_with(ext);
            assert_eq!(
                exes(&offered),
                [owner.exe(), windows.app.exe()],
                "{switches:?}"
            );
            let by = opener(ext, &windows.app.exe()).0;
            assert_eq!(by, Opener::Other, "{switches:?}");
            let file = folder.file(&format!("b.{ext}"));
            assert_eq!(explorer::looks(&file), looks, "{switches:?}");
        }
        // Sin haberla usado.
        let file = folder.file(&format!("a.{ext}"));
        let click = explorer::double_click(&file, || owner.used() || windows.app.used());
        assert_eq!(click, Outcome::Asks, "{switches:?}");
        // Desde «Abrir con»: si aún no la ha enseñado, Windows pregunta también
        // ahí la primera vez.
        let file = folder.file(&format!("a.{used}"));
        let pick = || explorer::choose(used, &windows.app.exe(), &file, || windows.app.used());
        if pick() == Outcome::Asks {
            assert_eq!(pick(), Outcome::Opens, "{switches:?}");
        }
        assert_eq!(windows.app.call().args, ["run".to_string(), text(&file)]);
        // Y después el doble clic sigue siendo de la otra.
        let click = explorer::double_click(&file, || owner.used() || windows.app.used());
        assert_eq!(click, Outcome::Opens, "{switches:?}");
        assert_eq!(owner.call().args, [text(&file)], "{switches:?}");
        windows.app.assert_unused();
    }
}

/// Ofrecida sin proponerse, y sin otra aplicación: tampoco se queda con ella.
#[test]
#[ignore = "registra WTerminal en el Explorador con otro nombre: npm run test:windows-shell"]
fn sin_proponerse_no_abre_nada_con_doble_clic() {
    let turn = Turn::take();
    let windows = register(&turn, |_, scripts, _| {
        scripts.apply(EXT, OFFERED).unwrap();
    });
    let folder = Folder::new();
    let file = folder.file(&format!("a.{EXT}"));
    let click = explorer::double_click(&file, || windows.app.used());
    assert_eq!(click, Outcome::Asks);
}

/// Otros programas lanzan `.bat` y `.cmd` a cada momento: con WTerminal en su
/// «Abrir con» se siguen ejecutando sin preguntar nada.
#[test]
#[ignore = "registra WTerminal en el Explorador con otro nombre: npm run test:windows-shell"]
fn los_bat_y_cmd_se_siguen_ejecutando_sin_preguntar() {
    let turn = Turn::take();
    let windows = register(&turn, |_, scripts, _| {
        for ext in OPENED_BY_WINDOWS {
            scripts.apply(ext, OFFERED).unwrap();
        }
    });
    let folder = Folder::new();
    for ext in OPENED_BY_WINDOWS {
        let file = folder.path().join(format!("prueba.{ext}"));
        std::fs::write(&file, "@echo hecho> \"%~dpn0-%~x0.txt\"\r\n@exit\r\n").unwrap();
        let done = folder.path().join(format!("prueba-.{ext}.txt"));
        let click = explorer::double_click(&file, || done.exists());
        assert_eq!(click, Outcome::Opens, ".{ext}");
    }
    windows.app.assert_unused();
}

#[test]
#[ignore = "registra WTerminal en el Explorador con otro nombre: npm run test:windows-shell"]
fn se_abre_desde_win_r_una_direccion_y_un_acceso_directo() {
    let turn = Turn::take();
    let windows = register(&turn, |_, _, menus| {
        menus.set(Part::Menus, true).unwrap();
        menus.set(Part::TerminalAlias, true).unwrap();
    });
    for name in [MARK, "wtprueba-terminal", "WTPRUEBA"] {
        explorer::open(name, "").unwrap();
        assert_eq!(windows.app.call().args, Vec::<String>::new(), "{name}");
    }
    explorer::open(MARK, r"open --cwd C:\Windows --title x").unwrap();
    let asked = request(&windows.app.call());
    assert_eq!(asked.cwd.as_deref(), Some(r"C:\Windows"));
    let url = format!("{MARK}://open?cwd=C%3A%5CWindows&title=Hola%20mundo&command=x");
    explorer::open(&url, "").unwrap();
    let mut call = windows.app.call();
    // Windows completa la dirección: detrás de «open» pone una barra.
    assert_eq!(call.args, [url.replace("open?", "open/?")]);
    call.args[0] = call.args[0].replace(MARK, "wterminal");
    let asked = request(&call);
    assert_eq!(asked.cwd.as_deref(), Some(r"C:\Windows"));
    assert_eq!(asked.title.as_deref(), Some("Hola mundo"));
    assert_eq!(asked.command, None);
    let shortcut = Folder::new().path().join("WTerminal ñ.lnk");
    std::fs::create_dir_all(shortcut.parent().unwrap()).unwrap();
    crate::platform::windows_shell_extras::create_shortcut(
        &shortcut,
        &windows.app.exe(),
        "Terminal",
    )
    .unwrap();
    explorer::open(&text(&shortcut), "").unwrap();
    assert_eq!(windows.app.call().args, Vec::<String>::new());
}

#[test]
#[ignore = "registra WTerminal en el Explorador con otro nombre: npm run test:windows-shell"]
fn sin_su_ejecutable_lo_de_los_demas_sigue_funcionando() {
    let turn = Turn::take();
    let mut windows = register(&turn, |test, scripts, menus| {
        menus.set(Part::Menus, true).unwrap();
        test.put_machine_class(&format!(".{EXT}"), "", "wtprueba.Otra");
        test.put_machine_class(r"wtprueba.Otra\shell\open\command", "", "otra.exe \"%1\"");
        scripts.apply(EXT, PROPOSED).unwrap();
        scripts.apply(OTHER_EXT, PROPOSED).unwrap();
    });
    let owner = windows.owner(&[EXT]);
    windows.app.delete();
    crate::platform::script_associations::notify_association_change();
    let folder = Folder::new();
    let file = folder.file(&format!("a.{EXT}"));
    // La otra sigue la primera en «Abrir con».
    assert_eq!(exes(&explorer::open_with(EXT))[0], owner.exe());
    // La abre ella, o Windows pregunta; WTerminal no estorba más que eso.
    if explorer::double_click(&file, || owner.used()) == Outcome::Opens {
        assert_eq!(owner.call().args, [text(&file)]);
    }
    // Lo suyo falla sin quedarse esperando nada.
    for target in [one(&file), one(&folder.path())] {
        let name = if own(&explorer::menu_of(target.clone())) == [RUN] {
            verb(VERB_RUN)
        } else {
            verb("WTerminal")
        };
        assert!(
            explorer::click(target.clone(), &name).is_err(),
            "{target:?}"
        );
    }
    assert!(explorer::open(MARK, "").is_err());
}

#[test]
#[ignore = "registra WTerminal en el Explorador con otro nombre: npm run test:windows-shell"]
fn al_quitarla_el_explorador_queda_como_estaba() {
    let turn = Turn::take();
    let look = || {
        let folder = Folder::new();
        let exts = ["py", "sh", "ps1", "lua", "elv", "bat", EXT];
        let apps: Vec<_> = exts.iter().map(|ext| explorer::open_with(ext)).collect();
        let menus: Vec<Vec<String>> = exts
            .iter()
            .map(|ext| one(&folder.file(&format!("a.{ext}"))))
            .chain([one(&folder.path()), Target::Background(folder.path())])
            .map(|target| {
                let menu = explorer::menu_of(target);
                menu.into_iter().map(|item| item.label).collect()
            })
            .collect();
        (apps, menus)
    };
    let before = look();
    let windows = register(&turn, |_, scripts, menus| {
        for part in Part::ALL {
            menus.set(part, true).unwrap();
        }
        for runner in FILE_RUNNERS {
            scripts.apply(runner.ext, OFFERED).unwrap();
        }
        scripts.apply(EXT, PROPOSED).unwrap();
        scripts.refresh_file_verb();
    });
    assert_ne!(look(), before);
    drop(windows);
    assert_eq!(look(), before);
    let left: Vec<String> = leftovers()
        .into_iter()
        .filter(|key| !key.starts_with(FILE_EXTS))
        .collect();
    assert_eq!(left, Vec::<String>::new());
}

#[test]
#[ignore = "lee el registro del usuario: npm run test:windows-shell"]
fn cada_tipo_de_archivo_tiene_un_icono_que_se_dibuja() {
    let _turn = Turn::take();
    let hive = Hive::system();
    let scripts = Scripts::of_this_copy(&hive).unwrap();
    // Un Windows recién instalado no tiene dueño para casi ninguna.
    let empty = TestHive::new();
    let fresh = Scripts {
        hive: &empty.hive,
        exe: scripts.exe.clone(),
        texts: Texts::current(),
    };
    for runner in FILE_RUNNERS {
        for scripts in [&scripts, &fresh] {
            let icon = scripts.icon(runner.ext);
            assert!(explorer::draws(&icon), ".{}: {icon}", runner.ext);
        }
    }
    assert!(!explorer::draws(r"C:\no-existe.exe,0"));
}

#[test]
#[ignore = "lee el registro del usuario: npm run test:windows-shell"]
fn ajustes_lee_todas_las_extensiones_sin_hacer_esperar() {
    let _turn = Turn::take();
    let started = Instant::now();
    let rows = associations();
    let elapsed = started.elapsed();
    println!("{} extensiones en {} ms", rows.len(), elapsed.as_millis());
    assert!(rows.len() >= FILE_RUNNERS.len());
    assert!(elapsed.as_millis() < 1500, "{elapsed:?}");
}

/// En esto se apoya `script_associations` para no salir dos veces en un menú.
#[test]
#[ignore = "escribe claves de pruebas en el registro del usuario: npm run test:windows-shell"]
fn un_verbo_de_la_extension_tapa_al_del_mismo_nombre_de_cualquier_archivo() {
    let turn = Turn::take();
    let mut keys = Scratch::new(&turn);
    keys.class(r"*\shell\wtprueba", "", "wtprueba de todos");
    keys.class(r"*\shell\wtprueba\command", "", r#"notepad.exe "%1""#);
    let own_verb = format!(r"SystemFileAssociations\.{EXT}\shell\wtprueba");
    keys.class(&own_verb, "", "wtprueba propio");
    keys.class(&format!(r"{own_verb}\command"), "", r#"notepad.exe "%1""#);
    let folder = Folder::new();
    let label = |ext: &str| {
        let menu = explorer::menu_of(one(&folder.file(&format!("a.{ext}"))));
        own(&menu).join("|")
    };
    assert_eq!(label(EXT), "wtprueba propio");
    assert_eq!(label(OTHER_EXT), "wtprueba de todos");
}
