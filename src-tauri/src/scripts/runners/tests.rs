//! Cada fila de la tabla, con un ejemplo que se ejecuta de verdad.

use super::*;
use std::collections::BTreeSet;

/// Lo que escribe cada ejemplo cuando se ejecuta.
#[cfg_attr(not(windows), allow(dead_code))]
const MARK: &str = "wterminal-ok";

/// Un programa mínimo de un tipo.
#[cfg_attr(not(windows), allow(dead_code))]
struct Sample {
    ext: &'static str,
    /// El nombre del archivo, sin extensión. Con un espacio salvo en los
    /// lenguajes que piden un identificador.
    stem: &'static str,
    source: &'static str,
    /// Lo que va detrás del archivo.
    args: &'static str,
}

const fn sample(ext: &'static str, source: &'static str) -> Sample {
    Sample {
        ext,
        stem: "hola mundo",
        source,
        args: "",
    }
}

const fn named(ext: &'static str, stem: &'static str, source: &'static str) -> Sample {
    Sample {
        stem,
        ..sample(ext, source)
    }
}

/// La consulta que se le pasa a una base vacía.
const fn database(ext: &'static str) -> Sample {
    Sample {
        args: "\"select 'wterminal-ok'\"",
        ..sample(ext, "")
    }
}

const PRINT_C: &str = "#include <stdio.h>\nint main(void) { puts(\"wterminal-ok\"); return 0; }\n";
const PRINT_CPP: &str = "#include <iostream>\nint main() { std::cout << \"wterminal-ok\\n\"; }\n";
const PRINT_JS: &str = "console.log('wterminal-ok');\n";
const PRINT_TS: &str = "const text: string = 'wterminal-ok';\nconsole.log(text);\n";
const PRINT_PY: &str = "print('wterminal-ok')\n";
const PRINT_SH: &str = "echo wterminal-ok\n";
const PRINT_F90: &str = "print *, 'wterminal-ok'\nend\n";
const PRINT_ERL: &str = "#!/usr/bin/env escript\nmain(_) -> io:format(\"wterminal-ok~n\").\n";
const PRINT_MAKE: &str = "all:\n\t@echo wterminal-ok\n";

const SAMPLES: &[Sample] = &[
    sample("bat", "@echo wterminal-ok\r\n"),
    sample("cmd", "@echo wterminal-ok\r\n"),
    sample("ps1", "'wterminal-ok'\r\n"),
    sample("sh", PRINT_SH),
    sample("bash", PRINT_SH),
    sample("zsh", PRINT_SH),
    sample("ksh", PRINT_SH),
    sample("fish", PRINT_SH),
    sample("nu", "print 'wterminal-ok'\n"),
    sample("xsh", PRINT_SH),
    sample("elv", PRINT_SH),
    sample("mysh", PRINT_SH),
    sample("wsf", "<job><script language=\"JScript\">WScript.Echo('wterminal-ok');</script></job>\r\n"),
    // Un programa de ventanas no escribe en la consola: deja su marca en un archivo.
    sample("ahk", "FileAppend(\"wterminal-ok\", A_ScriptDir \"\\marca.txt\")\r\n"),
    sample("py", PRINT_PY),
    sample("pyw", PRINT_PY),
    sample("pyz", PRINT_PY),
    sample("ipy", PRINT_PY),
    sample("js", PRINT_JS),
    sample("mjs", "import process from 'node:process';\nprocess.stdout.write('wterminal-ok');\n"),
    sample("cjs", "require('node:process').stdout.write('wterminal-ok');\n"),
    sample("ts", PRINT_TS),
    sample("mts", PRINT_TS),
    sample("cts", PRINT_TS),
    sample("jsx", "/** @jsx h */\nconst h = (tag, props, ...text) => text.join('');\nconsole.log(<b>wterminal-ok</b>);\n"),
    sample("tsx", "const text: string = 'wterminal-ok';\nconsole.log(text);\n"),
    sample("rb", "puts 'wterminal-ok'\n"),
    sample("php", "<?php echo \"wterminal-ok\\n\";\n"),
    sample("phar", "<?php echo \"wterminal-ok\\n\";\n__HALT_COMPILER();\n"),
    sample("pl", "print \"wterminal-ok\\n\";\n"),
    sample("raku", "say 'wterminal-ok';\n"),
    sample("lua", "print('wterminal-ok')\n"),
    sample("fnl", "(print \"wterminal-ok\")\n"),
    sample("janet", "(print \"wterminal-ok\")\n"),
    sample("tcl", "puts wterminal-ok\n"),
    sample("scd", "\"wterminal-ok\".postln; 0.exit;\n"),
    sample("java", "class Hola {\n  public static void main(String[] args) {\n    System.out.println(\"wterminal-ok\");\n  }\n}\n"),
    sample("jsh", "System.out.println(\"wterminal-ok\");\n/exit\n"),
    named("kt", "hola", "fun main() { println(\"wterminal-ok\") }\n"),
    named("kts", "hola", "println(\"wterminal-ok\")\n"),
    named("scala", "hola", "@main def hola() = println(\"wterminal-ok\")\n"),
    named("sc", "hola", "println(\"wterminal-ok\")\n"),
    named("groovy", "hola", "println 'wterminal-ok'\n"),
    sample("clj", "(println \"wterminal-ok\")\n"),
    sample("c", PRINT_C),
    sample("cpp", PRINT_CPP),
    sample("cc", PRINT_CPP),
    sample("cxx", PRINT_CPP),
    sample("rs", "fn main() {\n    println!(\"wterminal-ok\");\n}\n"),
    sample("swift", "print(\"wterminal-ok\")\n"),
    sample("f90", PRINT_F90),
    sample("f95", PRINT_F90),
    sample("go", "package main\n\nimport \"fmt\"\n\nfunc main() { fmt.Println(\"wterminal-ok\") }\n"),
    sample("zig", "const std = @import(\"std\");\npub fn main() void {\n    std.debug.print(\"wterminal-ok\\n\", .{});\n}\n"),
    named("nim", "hola", "echo \"wterminal-ok\"\n"),
    named("nims", "hola", "echo \"wterminal-ok\"\n"),
    sample("cr", "puts \"wterminal-ok\"\n"),
    named("v", "hola", "println('wterminal-ok')\n"),
    named("vsh", "hola", "println('wterminal-ok')\n"),
    sample("dart", "void main() => print('wterminal-ok');\n"),
    sample("cs", "Console.WriteLine(\"wterminal-ok\");\n"),
    sample("csx", "System.Console.WriteLine(\"wterminal-ok\");\n"),
    named("hx", "Hola", "class Hola {\n  static function main() {\n    Sys.println(\"wterminal-ok\");\n  }\n}\n"),
    sample("hxml", "--cmd echo wterminal-ok\n"),
    sample("hs", "main :: IO ()\nmain = putStrLn \"wterminal-ok\"\n"),
    sample("lhs", "Un programa con comentarios.\n\n> main :: IO ()\n> main = putStrLn \"wterminal-ok\"\n"),
    sample("ml", "print_endline \"wterminal-ok\";;\n"),
    sample("sml", "val () = print \"wterminal-ok\\n\";\nval _ = OS.Process.exit OS.Process.success;\n"),
    sample("fsx", "printfn \"wterminal-ok\"\n"),
    sample("rkt", "#lang racket/base\n(displayln \"wterminal-ok\")\n"),
    sample("scm", "(display \"wterminal-ok\")\n(newline)\n"),
    sample("lisp", "(format t \"wterminal-ok~%\")\n"),
    sample("exs", "IO.puts(\"wterminal-ok\")\n"),
    sample("ex", "IO.puts(\"wterminal-ok\")\n"),
    sample("erl", PRINT_ERL),
    sample("escript", PRINT_ERL),
    sample("lean", "def main : IO Unit := IO.println \"wterminal-ok\"\n"),
    named("idr", "Main", "module Main\n\nmain : IO ()\nmain = putStrLn \"wterminal-ok\"\n"),
    sample("prolog", ":- initialization((write('wterminal-ok'), nl, halt)).\n"),
    sample("pi", "main => println(\"wterminal-ok\").\n"),
    sample("fth", ".( wterminal-ok) cr bye\n"),
    sample("jl", "println(\"wterminal-ok\")\n"),
    sample("r", "cat('wterminal-ok\\n')\n"),
    sample("m", "disp('wterminal-ok')\n"),
    named("mac", "hola", "print(\"wterminal-ok\")$\n"),
    sample("gp", "print(\"wterminal-ok\");\nquit;\n"),
    sample("wls", "Print[\"wterminal-ok\"]\n"),
    sample("sql", "select 'wterminal-ok';\n"),
    database("sqlite"),
    database("sqlite3"),
    database("db"),
    database("db3"),
    sample("just", "all:\n    @echo wterminal-ok\n"),
    sample("mk", PRINT_MAKE),
    sample("mak", PRINT_MAKE),
    sample("cmake", "message(\"wterminal-ok\")\n"),
    sample("ninja", "rule echo\n  command = cmd /c echo wterminal-ok\nbuild all: echo\n"),
    sample("rake", "task(:default) { puts 'wterminal-ok' }\n"),
];

/// Lo que no se puede ejecutar sin nadie delante, y por qué. De estos se
/// comprueba la orden exacta en `la_orden_de_lo_que_no_se_ejecuta_solo`.
const NOT_RUN: &[(&str, &str)] = &[
    ("vbs", "wscript abre una ventana"),
    ("jar", "hace falta un .jar compilado"),
    ("ipynb", "abre el navegador"),
    ("duckdb", "hace falta una base de DuckDB"),
    ("ddb", "hace falta una base de DuckDB"),
    ("pgsql", "hace falta un servidor"),
    ("psql", "hace falta un servidor"),
    ("cypher", "hace falta un servidor"),
    ("cql", "hace falta un servidor"),
    ("gguf", "hace falta un modelo"),
    ("wsl", "instala una distribución"),
    ("dockerfile", "hace falta un contenedor en marcha"),
    ("containerfile", "hace falta un contenedor en marcha"),
    ("apk", "hace falta un teléfono"),
    ("vbox", "arranca una máquina virtual"),
    ("ova", "crea una máquina virtual"),
    ("ovf", "crea una máquina virtual"),
    ("qcow2", "arranca una máquina virtual"),
    ("wsb", "abre Windows Sandbox"),
];

fn here(transport: Transport) -> LaunchContext {
    LaunchContext {
        transport: Some(transport),
        windows_host: Some(true),
        ..Default::default()
    }
}

fn line(ext: &str, path: &str, kind: ShellKind, args: &str) -> Option<String> {
    let transport = match kind {
        ShellKind::Cmd | ShellKind::Powershell => Transport::Native,
        _ => Transport::Msys,
    };
    command_line(runner_for(ext)?, path, kind, args, &here(transport), &all)
}

/// Todo instalado, con su nombre.
fn all(program: &str) -> Option<String> {
    Some(program.to_string())
}

#[test]
fn cada_extension_sale_una_vez_y_en_minusculas() {
    let mut seen = BTreeSet::new();
    for runner in FILE_RUNNERS {
        assert!(seen.insert(runner.ext), "{} está dos veces", runner.ext);
        assert!(
            (1..=16).contains(&runner.ext.len())
                && runner
                    .ext
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()),
            "{}",
            runner.ext
        );
        assert!(!runner.name.is_empty());
        assert_eq!(runner.programs.is_empty(), runner.how == How::Launcher);
        assert!((1..=CATALOG).contains(&runner.menu_since));
        if let Some(since) = runner.double_click_since {
            assert!((runner.menu_since..=CATALOG).contains(&since));
        }
    }
    // Lo que nunca se ofrece: programas, instaladores y registro.
    for ext in [
        "exe", "com", "msi", "reg", "lnk", "scr", "vbe", "jse", "hta", "dll",
    ] {
        assert!(runner_for(ext).is_none(), "{ext}");
    }
}

#[test]
fn cada_grupo_tiene_nombre_y_alguna_extension() {
    let ids: BTreeSet<_> = Group::ALL.iter().map(|group| group.id()).collect();
    assert_eq!(ids.len(), Group::ALL.len());
    for group in Group::ALL {
        assert!(FILE_RUNNERS.iter().any(|runner| runner.group == *group));
    }
}

#[test]
fn cada_fila_tiene_su_ejemplo() {
    let run: BTreeSet<_> = SAMPLES.iter().map(|sample| sample.ext).collect();
    let not_run: BTreeSet<_> = NOT_RUN.iter().map(|(ext, _)| *ext).collect();
    assert_eq!(run.len(), SAMPLES.len());
    assert_eq!(not_run.len(), NOT_RUN.len());
    for runner in FILE_RUNNERS {
        assert!(
            run.contains(runner.ext) != not_run.contains(runner.ext),
            "{}: le falta su ejemplo en SAMPLES (o el motivo en NOT_RUN)",
            runner.ext
        );
    }
    for ext in run.iter().chain(&not_run) {
        assert!(runner_for(ext).is_some(), "{ext} ya no está en la tabla");
    }
}

#[test]
fn cada_fila_da_una_orden_en_cada_shell() {
    let path = r"C:\mis cosas\hola mundo.x";
    for runner in FILE_RUNNERS {
        for kind in [ShellKind::Cmd, ShellKind::Powershell, ShellKind::Bash] {
            let Some(line) = line(runner.ext, path, kind, "") else {
                assert_eq!(runner.how, How::Launcher, "{}", runner.ext);
                continue;
            };
            assert!(line.starts_with(runner.programs[0]), "{line}");
            assert!(
                !line.contains(['{', '}']) || kind == ShellKind::Powershell,
                "{line}"
            );
            let quoted = match kind {
                ShellKind::Cmd => r#""C:\mis cosas"#,
                ShellKind::Powershell => r"'C:\mis cosas",
                _ => "'/c/mis cosas",
            };
            assert!(
                line.contains(quoted) || line.contains(&quoted.replace('\\', "/")),
                "{kind:?}: {line}"
            );
        }
    }
}

/// Lo del lanzador lo conoce el lanzador, con su intérprete y su shell.
#[test]
fn lo_que_ejecuta_el_lanzador_lo_sabe_ejecutar() {
    use crate::scripts::types::script_type_for_ext;
    for runner in FILE_RUNNERS {
        let ext = format!(".{}", runner.ext);
        if runner.how == How::Launcher {
            let kind = script_type_for_ext(&ext);
            assert!(kind.is_some_and(|kind| kind.runnable()), "{ext}");
        }
    }
}

#[test]
fn las_ordenes_son_las_de_cada_programa() {
    for (path, kind, args, expected) in [
        (r"C:\a\x.jl", ShellKind::Cmd, "", r#"julia "C:\a\x.jl""#),
        (
            r"C:\a\x.jl",
            ShellKind::Powershell,
            "1 2",
            r"julia 'C:\a\x.jl' 1 2",
        ),
        (r"C:\a\x.jl", ShellKind::Bash, "", "julia '/c/a/x.jl'"),
        // Los argumentos, detrás del separador de cada programa.
        (
            r"C:\a\x.zig",
            ShellKind::Cmd,
            "1",
            r#"zig run "C:\a\x.zig" -- 1"#,
        ),
        (
            r"C:\a\x.cs",
            ShellKind::Cmd,
            "1",
            r#"dotnet run --file "C:\a\x.cs" -- 1"#,
        ),
        (
            r"C:\a\x.cs",
            ShellKind::Cmd,
            " ",
            r#"dotnet run --file "C:\a\x.cs""#,
        ),
        (
            r"C:\a\Hola.hx",
            ShellKind::Cmd,
            "",
            r#"haxe -p "C:\a" --run "Hola""#,
        ),
        (
            r"C:\Hola.hx",
            ShellKind::Cmd,
            "",
            r#"haxe -p "C:\." --run "Hola""#,
        ),
        (
            r"C:\a\x.sql",
            ShellKind::Cmd,
            "",
            r#"sqlite3 -batch -init "C:\a\x.sql" :memory: .quit"#,
        ),
        (r"C:\a\x.TSX", ShellKind::Cmd, "", r#"bun "C:\a\x.TSX""#),
        (
            r"C:\a\x.mac",
            ShellKind::Powershell,
            "",
            "maxima --very-quiet -b 'C:/a/x.mac'",
        ),
        (
            r"C:\a\x.mac",
            ShellKind::Bash,
            "",
            "maxima --very-quiet -b '/c/a/x.mac'",
        ),
        (r"C:\a\x.ex", ShellKind::Fish, "", "elixir '/c/a/x.ex'"),
    ] {
        let runner = runner_for_path(path).unwrap();
        assert_eq!(
            line(runner.ext, path, kind, args).as_deref(),
            Some(expected)
        );
    }
}

#[test]
fn la_orden_de_lo_que_no_se_ejecuta_solo() {
    let cmd = |path: &str| line(runner_for_path(path).unwrap().ext, path, ShellKind::Cmd, "");
    for (path, expected) in [
        (r"C:\a\x.ipynb", r#"jupyter notebook "C:\a\x.ipynb""#),
        (r"C:\a\x.duckdb", r#"duckdb "C:\a\x.duckdb""#),
        (r"C:\a\x.ddb", r#"duckdb "C:\a\x.ddb""#),
        (r"C:\a\x.pgsql", r#"psql -f "C:\a\x.pgsql""#),
        (r"C:\a\x.psql", r#"psql -f "C:\a\x.psql""#),
        (r"C:\a\x.cypher", r#"cypher-shell -f "C:\a\x.cypher""#),
        (r"C:\a\x.cql", r#"cqlsh -f "C:\a\x.cql""#),
        (r"C:\a\x.gguf", r#"llama-cli -m "C:\a\x.gguf""#),
        (r"C:\a\x.wsl", r#"wsl --install --from-file "C:\a\x.wsl""#),
        (
            r"C:\a\x.dockerfile",
            r#"docker build -f "C:\a\x.dockerfile" "C:\a""#,
        ),
        (
            r"C:\x.dockerfile",
            r#"docker build -f "C:\x.dockerfile" "C:\.""#,
        ),
        (
            r"C:\a\x.containerfile",
            r#"podman build -f "C:\a\x.containerfile" "C:\a""#,
        ),
        (r"C:\a\x.apk", r#"adb install "C:\a\x.apk""#),
        (r"C:\a\x.vbox", r#"VBoxManage startvm "C:\a\x.vbox""#),
        (r"C:\a\x.ova", r#"VBoxManage import "C:\a\x.ova""#),
        (r"C:\a\x.ovf", r#"VBoxManage import "C:\a\x.ovf""#),
        (
            r"C:\a\x.qcow2",
            r#"qemu-system-x86_64 -m 2048 -hda "C:\a\x.qcow2""#,
        ),
        (r"C:\a\x.wsb", r#"WindowsSandbox "C:\a\x.wsb""#),
    ] {
        assert_eq!(cmd(path).as_deref(), Some(expected));
    }
    // De los que lleva el lanzador, su orden está en las pruebas de `launch`.
    for (ext, _) in NOT_RUN {
        let runner = runner_for(ext).unwrap();
        assert!(
            runner.how == How::Launcher || cmd(&format!(r"C:\a\x.{ext}")).is_some(),
            "{ext}"
        );
    }
}

#[test]
fn lo_que_se_compila_va_a_la_carpeta_temporal_y_se_ejecuta_si_compila() {
    let out = build_dir().join(format!("x-{}", &build_name(r"C:\a\x.rs")[2..]));
    let out = out.to_string_lossy();
    assert_eq!(
        line("rs", r"C:\a\x.rs", ShellKind::Cmd, "1").unwrap(),
        format!(
            r#"rustc --edition 2021 --crate-name wterminal_run -o "{out}.exe" "C:\a\x.rs" && "{out}.exe" 1"#
        )
    );
    // Windows PowerShell no tiene `&&`, y no ejecuta el de antes si no compila.
    assert_eq!(
        line("rs", r"C:\a\x.rs", ShellKind::Powershell, "1").unwrap(),
        format!(
            r#"rustc --edition 2021 --crate-name wterminal_run -o '{out}.exe' 'C:\a\x.rs'; if ($?) {{ & '{out}.exe' 1 }}"#
        )
    );
    let kotlin = line("kt", r"C:\a\x.kt", ShellKind::Cmd, "").unwrap();
    assert!(kotlin.starts_with(r#"kotlinc "C:\a\x.kt" -include-runtime -d ""#));
    assert!(kotlin.contains(r#".jar" && java -jar ""#), "{kotlin}");
    // Dentro de una distro, en su carpeta temporal y sin `.exe`.
    let wsl = command_line(
        runner_for("c").unwrap(),
        r"C:\a\x.c",
        ShellKind::Bash,
        "",
        &here(Transport::Wsl),
        &all,
    )
    .unwrap();
    assert!(wsl.starts_with("gcc -o '/tmp/wterminal-x-"), "{wsl}");
    assert!(
        wsl.contains("' '/mnt/c/a/x.c' && '/tmp/wterminal-x-"),
        "{wsl}"
    );
    assert!(!wsl.contains(".exe"));
}

#[test]
fn el_nombre_de_lo_compilado_es_estable_y_no_lleva_nada_raro() {
    let name = build_name(r"C:\a\hola & mundo'; rm.c");
    assert!(name.starts_with("holamundorm-"), "{name}");
    assert!(name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)));
    assert_eq!(name, build_name(r"c:\A\hola & mundo'; rm.c"));
    assert_ne!(build_name(r"C:\a\x.c"), build_name(r"C:\b\x.c"));
    assert!(build_name(&format!(r"C:\{}.c", "a".repeat(300))).len() <= 49);
}

/// Lo que el catálogo no instala en Windows. De fábrica se ofrece solo donde
/// esté su programa; al añadirlo al catálogo, sale de aquí.
const NOT_IN_CATALOG: &[&str] = &[
    "mysh", "wsf", "fnl", "tcl", "clj", "v", "vsh", "csx", "idr", "pi", "fth", "gp", "wls",
    "duckdb", "ddb", "cypher", "cql", "mk", "mak",
];

#[test]
fn lo_que_falta_se_ofrece_instalar_con_el_catalogo() {
    let context = crate::command_not_found::SuggestionContext::default();
    for runner in FILE_RUNNERS {
        let Some(program) = runner.programs.first() else {
            continue;
        };
        let found = crate::command_not_found::resolve_tool_suggestion(program, "windows", &context)
            .and_then(|suggestion| suggestion.action_id);
        assert_eq!(
            found.is_none(),
            NOT_IN_CATALOG.contains(&runner.ext),
            ".{}: {program} → {found:?}",
            runner.ext
        );
    }
}

#[test]
fn se_usa_el_programa_que_este_instalado() {
    let with = |ext: &str, installed: &[&str]| {
        command_line(
            runner_for(ext).unwrap(),
            &format!(r"C:\a\x.{ext}"),
            ShellKind::Cmd,
            "",
            &here(Transport::Native),
            &|program| installed.contains(&program).then(|| program.to_string()),
        )
        .unwrap()
    };
    assert!(with("kts", &["kotlin"]).starts_with("kotlin "));
    assert!(with("kts", &["kotlin", "kotlinr"]).starts_with("kotlinr "));
    assert!(with("c", &["clang"]).starts_with("clang "));
    assert!(with("mk", &["gmake"]).starts_with("gmake "));
    assert!(with("scm", &["guile"]).starts_with("guile "));
    // Sin ninguno, el que instala WTerminal: el error de la shell lo nombra y
    // la sugerencia lo ofrece.
    assert!(with("c", &[]).starts_with("gcc "));
    let kts = runner_for("kts").unwrap();
    assert!(kts.is_ready(&|program| program == "kotlin"));
    assert!(!kts.is_ready(&|_| false));
    assert!(runner_for("py").unwrap().is_ready(&|_| false));
}

#[cfg(windows)]
/// 25-12. `sml.bat` está en `C:\Program Files (x86)` y no se ejecutaba, y un
/// archivo `a&hostname.sml` ejecutaba `hostname`: Git Bash solo pone comillas si
/// hay espacios, y si hay dos cmd quita las de fuera.
#[test]
fn en_git_bash_un_bat_lo_ejecuta_cmd_con_la_orden_entera() {
    let line = |ext: &str, args: &str| {
        command_line(
            runner_for(ext).unwrap(),
            &format!(r"C:\mis cosas\a&hostname.{ext}"),
            ShellKind::Bash,
            args,
            &here(Transport::Msys),
            &|program| Some(format!("{program}.BAT")),
        )
        .unwrap()
    };
    assert_eq!(
        line("sml", "uno 'dos tres'"),
        r#"WTERMINAL_RUN='sml.BAT "C:\mis cosas\a&hostname.sml"' cmd.exe //c %WTERMINAL_RUN% uno 'dos tres'"#
    );
    // Los demás programas, como siempre.
    let direct = command_line(
        runner_for("sml").unwrap(),
        r"C:\a\x.sml",
        ShellKind::Bash,
        "",
        &here(Transport::Msys),
        &|program| Some(program.to_string()),
    );
    assert_eq!(direct.as_deref(), Some("sml '/c/a/x.sml'"));
}

#[cfg(windows)]
#[test]
fn en_git_bash_un_nombre_raro_no_cuela_ordenes_en_un_bat() {
    let Some(bash) = real::git_bash() else {
        return;
    };
    let dir = tempfile::Builder::new()
        .prefix("wterminal bat ")
        .tempdir()
        .unwrap();
    let batch = "@echo off\r\necho visto \"%~nx1\" [%~2]\r\n";
    std::fs::write(dir.path().join("wtprueba.bat"), batch).unwrap();
    for name in [
        "normal.sml",
        "a&echo COLADO.sml",
        "a&echo.COLADO.sml",
        "a^b.sml",
        "$(echo COLADO).sml",
    ] {
        let file = dir.path().join(name);
        let line = command_line(
            runner_for("sml").unwrap(),
            &file.to_string_lossy(),
            ShellKind::Bash,
            "'dos palabras'",
            &here(Transport::Msys),
            &|_| Some("wtprueba.bat".into()),
        )
        .unwrap();
        let path = format!(
            "{};{}",
            dir.path().display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let out = std::process::Command::new(&bash)
            .args(["-c", &line])
            .env("PATH", path)
            .output()
            .unwrap();
        let seen = String::from_utf8_lossy(&out.stdout);
        assert_eq!(
            seen.trim(),
            format!("visto \"{name}\" [dos palabras]"),
            "{line}"
        );
    }
}

#[cfg(windows)]
#[test]
fn en_git_bash_un_bat_se_llama_por_su_nombre_completo() {
    // De Windows: un `.cmd` sin gemelo para Unix, y un programa normal.
    let name = |program, git_bash| installed_as(program, git_bash).map(|name| name.to_lowercase());
    assert_eq!(name("winrm", true).as_deref(), Some("winrm.cmd"));
    assert_eq!(name("winrm", false).as_deref(), Some("winrm"));
    assert_eq!(name("where", true).as_deref(), Some("where"));
    assert_eq!(name("no-existe-este-programa", true), None);
}

/// Un nombre de archivo con caracteres de la shell no ejecuta nada.
#[test]
fn el_nombre_del_archivo_no_puede_colar_otra_orden() {
    for runner in FILE_RUNNERS {
        let path = format!(r"C:\a & calc\$(calc) & calc; {{dir}}'.{}", runner.ext);
        if let Some(line) = line(runner.ext, &path, ShellKind::Cmd, "") {
            // Fuera de las comillas dobles solo queda lo de la plantilla.
            let outside: String = line.split('"').step_by(2).collect();
            assert!(!outside.contains("calc"), "{line}");
        }
        if let Some(line) = line(runner.ext, &path, ShellKind::Powershell, "") {
            let outside: String = line.replace("''", "").split('\'').step_by(2).collect();
            assert!(!outside.contains("calc"), "{line}");
        }
        if let Some(line) = line(runner.ext, &path, ShellKind::Bash, "") {
            let outside: String = line.replace(r"'\''", "").split('\'').step_by(2).collect();
            assert!(!outside.contains("calc"), "{line}");
        }
    }
}

#[test]
fn lo_que_solo_existe_en_windows_no_se_lanza_desde_linux() {
    let from = |ext: &str, context: LaunchContext, kind: ShellKind| {
        command_line(
            runner_for(ext).unwrap(),
            &format!(r"C:\a\x.{ext}"),
            kind,
            "",
            &context,
            &all,
        )
    };
    for ext in ["wsf", "ahk", "wsl", "wsb"] {
        assert!(from(ext, here(Transport::Native), ShellKind::Cmd).is_some());
        assert!(from(ext, here(Transport::Wsl), ShellKind::Bash).is_none());
        let linux = LaunchContext {
            windows_host: Some(false),
            ..here(Transport::Native)
        };
        assert!(from(ext, linux, ShellKind::Bash).is_none());
    }
    assert!(from("jl", here(Transport::Wsl), ShellKind::Bash)
        .unwrap()
        .contains("'/mnt/c/a/x.jl'"));
}

#[test]
fn el_tipo_se_saca_del_nombre_del_archivo() {
    let ext = |path: &str| runner_for_path(path).map(|runner| runner.ext);
    assert_eq!(ext(r"C:\a.b\x.JL"), Some("jl"));
    assert_eq!(ext("/home/u/x.rs"), Some("rs"));
    assert_eq!(ext(r"C:\a.jl\x"), None);
    assert_eq!(ext(r"C:\a\.jl"), None);
    assert_eq!(ext(r"C:\a\x.txt"), None);
    assert_eq!(runner_for(".Py").map(|runner| runner.ext), Some("py"));
}

/// Con los programas que haya en este equipo: cada ejemplo se guarda, se lanza
/// con la misma orden que escribe WTerminal, en cmd, en PowerShell y en Git
/// Bash, y tiene que escribir su marca. `npm run test:runners`.
#[cfg(windows)]
#[test]
#[ignore = "ejecuta los intérpretes instalados: npm run test:runners"]
fn cada_tipo_se_ejecuta_de_verdad() {
    real::run_all();
}

#[cfg(windows)]
mod real {
    use super::*;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    /// Kotlin, Scala y Swift tardan unos 12 s cada uno.
    const LIMIT: Duration = Duration::from_secs(75);
    const THREADS: usize = 6;

    struct Shell {
        name: &'static str,
        kind: ShellKind,
        transport: Transport,
        exe: PathBuf,
    }

    pub fn git_bash() -> Option<PathBuf> {
        crate::path_env::which("git").and_then(|git| {
            git.ancestors()
                .map(|dir| dir.join(r"bin\bash.exe"))
                .find(|bash| bash.is_file())
        })
    }

    fn shells() -> Vec<Shell> {
        let system = |name: &str| {
            PathBuf::from(crate::platform::expand_env_vars(&format!(
                r"%SystemRoot%\System32\{name}"
            )))
        };
        let mut shells = vec![
            Shell {
                name: "cmd",
                kind: ShellKind::Cmd,
                transport: Transport::Native,
                exe: system("cmd.exe"),
            },
            Shell {
                name: "PowerShell",
                kind: ShellKind::Powershell,
                transport: Transport::Native,
                exe: system(r"WindowsPowerShell\v1.0\powershell.exe"),
            },
        ];
        if let Some(exe) = git_bash() {
            shells.push(Shell {
                name: "Git Bash",
                kind: ShellKind::Bash,
                transport: Transport::Msys,
                exe,
            });
        }
        shells
    }

    /// La misma orden que escribe `wterminal run`.
    fn line_for(path: &Path, shell: &Shell, args: &str) -> Option<String> {
        let context = LaunchContext {
            git_bash: crate::environments::git_bash_behind_wsl(),
            ..here(shell.transport)
        };
        let text = path.to_string_lossy();
        let runner = runner_for_path(&text)?;
        if runner.how == How::Launcher {
            let entry =
                crate::scripts::scan::describe_path(path, &crate::scripts::FileTypes::here())?;
            return crate::scripts::build_launch_command(&entry, shell.kind, false, args, &context);
        }
        let git_bash = shell.transport == Transport::Msys;
        command_line(runner, &text, shell.kind, args, &context, &|program| {
            installed_as(program, git_bash)
        })
    }

    /// Los programas que hacen falta y no están.
    fn missing(sample: &Sample, line: &str, shell: &Shell) -> Option<String> {
        let runner = runner_for(sample.ext)?;
        // Los de una shell de Unix no están en las de Windows.
        let program = line
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .trim_matches(['"', '\'']);
        if line.starts_with("WTERMINAL_RUN=") {
            return None;
        }
        if matches!(program, "call" | "&" | "cmd.exe" | "cmd" | "powershell") {
            return None;
        }
        let there = if shell.kind == ShellKind::Bash {
            Command::new(&shell.exe)
                .args(["-lc", &format!("command -v '{program}'")])
                .env("PATH", path())
                .output()
                .is_ok_and(|out| out.status.success())
        } else {
            crate::path_env::is_tool_installed(program)
        };
        (!there).then(|| format!("{} ({program})", runner.name))
    }

    fn path() -> String {
        crate::process::path_with_extra(&std::env::var("PATH").unwrap_or_default())
    }

    fn run(shell: &Shell, line: &str, dir: &Path) -> Result<(), String> {
        use std::os::windows::process::CommandExt;
        let output = dir.join(format!("salida-{}.txt", shell.name));
        let file = std::fs::File::create(&output).map_err(|error| error.to_string())?;
        let mut command = Command::new(&shell.exe);
        match shell.kind {
            // Como cmd lo quiere: la orden entera entre comillas, sin tocar.
            ShellKind::Cmd => command.raw_arg(format!("/d /s /c \"{line}\"")),
            ShellKind::Powershell => {
                command.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", line])
            }
            _ => command.args(["-lc", line]),
        };
        let mut child = command
            .current_dir(dir)
            .env("PATH", path())
            .stdin(Stdio::null())
            .stdout(file.try_clone().map_err(|error| error.to_string())?)
            .stderr(file)
            .spawn()
            .map_err(|error| error.to_string())?;
        let start = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
                break Some(status);
            }
            if start.elapsed() > LIMIT {
                let _ = Command::new("taskkill")
                    .args(["/t", "/f", "/pid", &child.id().to_string()])
                    .output();
                let _ = child.wait();
                break None;
            }
            std::thread::sleep(Duration::from_millis(40));
        };
        let text = String::from_utf8_lossy(&std::fs::read(&output).unwrap_or_default())
            .replace('\0', "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if status.is_some() && (text.contains(MARK) || left_mark(dir)) {
            return Ok(());
        }
        let short: String = text.chars().take(400).collect();
        Err(match status {
            Some(status) => format!("{status}: {short}"),
            None => format!("no terminó en {} s: {short}", LIMIT.as_secs()),
        })
    }

    enum Outcome {
        Ran,
        /// Falta su programa en esa shell.
        Absent(String),
        Failed(String),
    }

    fn try_in(sample: &Sample, shell: &Shell, root: &Path) -> Outcome {
        let dir = root.join(format!("{} {}", sample.ext, shell.name));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{}.{}", sample.stem, sample.ext));
        std::fs::write(&path, sample.source).unwrap();
        let Some(line) = line_for(&path, shell, sample.args) else {
            return Outcome::Failed("sin orden".into());
        };
        if let Some(program) = missing(sample, &line, shell) {
            return Outcome::Absent(program);
        }
        match run(shell, &line, &dir) {
            Ok(()) => Outcome::Ran,
            Err(error) => Outcome::Failed(format!("{line}\n      {error}")),
        }
    }

    /// La marca de un programa que la deja en un archivo, y a quien PowerShell no
    /// espera.
    fn left_mark(dir: &Path) -> bool {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(3) {
            if std::fs::read_to_string(dir.join("marca.txt")).is_ok_and(|text| text.contains(MARK))
            {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }

    pub fn run_all() {
        crate::packages::program_paths::refresh();
        std::fs::create_dir_all(build_dir()).unwrap();
        let root = tempfile::Builder::new()
            .prefix("wterminal tipos ")
            .tempdir()
            .unwrap();
        // `WTERMINAL_RUNNERS_ONLY=rs,kt` para repetir solo unos.
        let only = std::env::var("WTERMINAL_RUNNERS_ONLY").unwrap_or_default();
        let only: Vec<&str> = only.split(',').filter(|ext| !ext.is_empty()).collect();
        let shells = shells();
        // Un lenguaje, en una shell tras otra: Nim guarda lo compilado por el
        // nombre del archivo y dos a la vez se pisan.
        let queue = Mutex::new(
            SAMPLES
                .iter()
                .filter(|sample| only.is_empty() || only.contains(&sample.ext))
                .collect::<Vec<_>>(),
        );
        let ran = Mutex::new(Vec::new());
        let failed = Mutex::new(Vec::new());
        let absent = Mutex::new(BTreeSet::new());
        std::thread::scope(|scope| {
            for _ in 0..THREADS {
                scope.spawn(|| {
                    let next = || queue.lock().unwrap().pop();
                    while let Some(sample) = next() {
                        for shell in &shells {
                            let name = format!(".{} en {}", sample.ext, shell.name);
                            let start = Instant::now();
                            match try_in(sample, shell, root.path()) {
                                Outcome::Ran => {
                                    println!("OK    {name} ({} ms)", start.elapsed().as_millis());
                                    ran.lock().unwrap().push(name);
                                }
                                Outcome::Absent(program) => {
                                    absent.lock().unwrap().insert(format!("{name}: {program}"));
                                }
                                Outcome::Failed(error) => {
                                    println!("FALLO {name}: {error}");
                                    failed.lock().unwrap().push(name);
                                }
                            }
                        }
                    }
                });
            }
        });
        let (ran, failed) = (ran.into_inner().unwrap(), failed.into_inner().unwrap());
        println!(
            "RESUMEN: {} bien, {} mal. Sin su programa en este equipo: {}",
            ran.len(),
            failed.len(),
            absent
                .into_inner()
                .unwrap()
                .into_iter()
                .collect::<Vec<_>>()
                .join(", ")
        );
        assert!(failed.is_empty(), "no se ejecutan: {}", failed.join(", "));
        assert!(!ran.is_empty());
    }
}
