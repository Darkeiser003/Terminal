//! Con qué se ejecuta cada tipo de archivo: una sola tabla.
//!
//! De aquí salen `wterminal run`, los menús del Explorador, «Abrir con», el
//! doble clic, la lista de Ajustes › Integración con Windows y los tipos de
//! archivo de la Biblioteca y la Ruta actual (`types.rs`). Cada fila es una
//! extensión de lo que WTerminal instala o abre (shells, lenguajes y sus REPL,
//! bases de datos, herramientas, WSL, contenedores y máquinas virtuales) con la
//! orden que la ejecuta. Añadir un tipo es añadir su fila y, en las pruebas, su
//! ejemplo: `cada_fila_tiene_su_ejemplo` falla si falta.
//!
//! La orden siempre se escribe en la pestaña, a la vista, como todo lo que
//! lanza WTerminal. `scriptRunCommands` manda sobre esta tabla.

use super::launch::{q_ps, q_unix, q_win, through_cmd, LaunchContext};
use crate::environments::{ShellKind, Transport};
use crate::shell_paths::unix_path_for;

/// Dónde se agrupa cada extensión en Ajustes y en la Biblioteca.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Group {
    Shells,
    Windows,
    Scripting,
    Jvm,
    Compiled,
    Functional,
    Math,
    Databases,
    Tools,
    Machines,
}

impl Group {
    pub const ALL: &'static [Group] = &[
        Group::Shells,
        Group::Windows,
        Group::Scripting,
        Group::Jvm,
        Group::Compiled,
        Group::Functional,
        Group::Math,
        Group::Databases,
        Group::Tools,
        Group::Machines,
    ];

    /// Su nombre se traduce con `settings.assocGroup.<id>`.
    pub fn id(self) -> &'static str {
        match self {
            Group::Shells => "shells",
            Group::Windows => "windows",
            Group::Scripting => "scripting",
            Group::Jvm => "jvm",
            Group::Compiled => "compiled",
            Group::Functional => "functional",
            Group::Math => "math",
            Group::Databases => "databases",
            Group::Tools => "tools",
            Group::Machines => "machines",
        }
    }

    /// Su nombre en español.
    pub fn label(self) -> &'static str {
        match self {
            Group::Shells => "Shells",
            Group::Windows => "Windows",
            Group::Scripting => "Lenguajes de scripts",
            Group::Jvm => "Java y la JVM",
            Group::Compiled => "Lenguajes que se compilan",
            Group::Functional => "Lenguajes funcionales y lógicos",
            Group::Math => "Cálculo y estadística",
            Group::Databases => "Bases de datos",
            Group::Tools => "Herramientas de construcción",
            Group::Machines => "Máquinas virtuales y WSL",
        }
    }

    /// En la carpeta de un proyecto, lo suyo es casi siempre código fuente y no
    /// algo que lanzar.
    pub fn is_source(self) -> bool {
        !matches!(self, Group::Shells | Group::Windows | Group::Machines)
    }
}

/// Cómo se ejecuta un archivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// Con el lanzador de scripts (`launch.rs`): la shell y el intérprete salen
    /// del tipo y del shebang.
    Launcher,
    /// Los argumentos del programa. `{file}` es el archivo (`{file/}`, con barras
    /// normales), `{dir}` su carpeta y `{stem}` su nombre sin extensión.
    Command(&'static str),
    /// Se compila en `{out}` (en la carpeta temporal) y se ejecuta el resultado:
    /// solo, o con `run`.
    Build {
        compile: &'static str,
        ext: &'static str,
        run: &'static str,
    },
}

/// Una fila de la tabla.
#[derive(Debug, Clone, Copy)]
pub struct FileRunner {
    /// La extensión, en minúsculas y sin punto.
    pub ext: &'static str,
    /// El nombre del lenguaje o la herramienta: el mismo en todos los idiomas.
    pub name: &'static str,
    pub group: Group,
    /// Los programas que lo ejecutan, por orden de preferencia. Se usa el
    /// primero que esté instalado; si no hay ninguno, el primero, que es el que
    /// instala WTerminal.
    pub programs: &'static [&'static str],
    pub how: How,
    /// Lo que separa el archivo de los argumentos que se le pasan.
    pub args_after: &'static str,
    /// Solo existe en Windows, y no se puede lanzar desde WSL.
    pub only_windows: bool,
    /// En qué versión de lo de fábrica llegó su menú (`windows_shell_extras`).
    pub menu_since: u32,
    /// En cuál se propuso para el doble clic; `None` si no va de fábrica.
    pub double_click_since: Option<u32>,
}

/// La versión de lo de fábrica que trajo los tipos que no son scripts de los de
/// siempre.
const CATALOG: u32 = 7;

const fn launcher(ext: &'static str, name: &'static str, group: Group) -> FileRunner {
    FileRunner {
        ext,
        name,
        group,
        programs: &[],
        how: How::Launcher,
        args_after: "",
        only_windows: false,
        menu_since: CATALOG,
        double_click_since: None,
    }
}

const fn command(
    ext: &'static str,
    name: &'static str,
    group: Group,
    programs: &'static [&'static str],
    args: &'static str,
) -> FileRunner {
    FileRunner {
        programs,
        how: How::Command(args),
        ..launcher(ext, name, group)
    }
}

/// Un compilador que deja un ejecutable.
const fn build(
    ext: &'static str,
    name: &'static str,
    programs: &'static [&'static str],
    compile: &'static str,
) -> FileRunner {
    FileRunner {
        programs,
        how: How::Build {
            compile,
            ext: "",
            run: "",
        },
        ..launcher(ext, name, Group::Compiled)
    }
}

impl FileRunner {
    const fn since(mut self, version: u32) -> FileRunner {
        self.menu_since = version;
        self
    }

    const fn double_click(mut self, version: u32) -> FileRunner {
        self.double_click_since = Some(version);
        self
    }

    const fn args_after(mut self, separator: &'static str) -> FileRunner {
        self.args_after = separator;
        self
    }

    const fn only_windows(mut self) -> FileRunner {
        self.only_windows = true;
        self
    }

    /// Si se puede ejecutar en este equipo: el lanzador siempre tiene con qué o
    /// lo ofrece; lo demás, si hay alguno de sus programas.
    pub fn is_ready(&self, installed: &dyn Fn(&str) -> bool) -> bool {
        self.programs.is_empty() || self.programs.iter().any(|program| installed(program))
    }
}

use Group::*;

/// Lo que se propone de fábrica para el doble clic son los scripts: un `.c`, un
/// `.db` o un `.php` se abren casi siempre para editarlos o con su programa.
#[rustfmt::skip]
pub static FILE_RUNNERS: &[FileRunner] = &[
    // Shells.
    launcher("bat", "CMD", Shells).since(1),
    launcher("cmd", "CMD", Shells).since(1),
    launcher("ps1", "PowerShell", Shells).since(1).double_click(2),
    launcher("sh", "Shell", Shells).since(1).double_click(2),
    launcher("bash", "Bash", Shells).since(5).double_click(5),
    launcher("zsh", "Zsh", Shells).since(5).double_click(5),
    launcher("ksh", "Ksh", Shells).double_click(CATALOG),
    launcher("fish", "Fish", Shells).since(5).double_click(5),
    command("nu", "Nushell", Shells, &["nu"], "{file}").double_click(CATALOG),
    command("xsh", "Xonsh", Shells, &["xonsh"], "{file}").double_click(CATALOG),
    command("elv", "Elvish", Shells, &["elvish"], "{file}").double_click(CATALOG),
    command("mysh", "mysh", Shells, &["mysh"], "{file}").since(4).double_click(4),
    // Automatización de Windows. Los `.vbe` y `.jse` van codificados y no se
    // pueden leer antes de ejecutarlos: no se ofrecen.
    launcher("vbs", "VBScript", Windows).since(5).double_click(6),
    command("wsf", "Windows Script Host", Windows, &["cscript"], "//nologo {file}").only_windows(),
    command("ahk", "AutoHotkey", Windows, &["AutoHotkey64", "AutoHotkey32", "AutoHotkey"], "{file}").only_windows(),
    // Lenguajes de script.
    launcher("py", "Python", Scripting).since(1).double_click(2),
    launcher("pyw", "Python", Scripting).double_click(CATALOG),
    launcher("pyz", "Python", Scripting),
    command("ipy", "IPython", Scripting, &["ipython"], "{file}"),
    launcher("js", "JavaScript", Scripting).since(5).double_click(6),
    launcher("mjs", "JavaScript", Scripting).since(5).double_click(CATALOG),
    launcher("cjs", "JavaScript", Scripting).double_click(CATALOG),
    launcher("ts", "TypeScript", Scripting).since(5).double_click(6),
    launcher("mts", "TypeScript", Scripting).double_click(CATALOG),
    launcher("cts", "TypeScript", Scripting).double_click(CATALOG),
    // Node no entiende JSX.
    command("jsx", "JavaScript · JSX", Scripting, &["bun"], "{file}"),
    command("tsx", "TypeScript · TSX", Scripting, &["bun"], "{file}"),
    launcher("rb", "Ruby", Scripting).since(5).double_click(6),
    launcher("php", "PHP", Scripting).since(5),
    launcher("phar", "PHP", Scripting),
    launcher("pl", "Perl", Scripting).since(5).double_click(6),
    command("raku", "Raku", Scripting, &["raku"], "{file}"),
    launcher("lua", "Lua", Scripting).since(5),
    command("fnl", "Fennel", Scripting, &["fennel"], "{file}"),
    command("janet", "Janet", Scripting, &["janet"], "{file}"),
    command("tcl", "Tcl", Scripting, &["tclsh"], "{file}"),
    command("scd", "SuperCollider", Scripting, &["sclang"], "{file}"),
    // Java y la JVM.
    command("java", "Java", Jvm, &["java"], "{file}"),
    launcher("jar", "Java · JAR", Jvm),
    command("jsh", "JShell", Jvm, &["jshell"], "{file}"),
    FileRunner {
        programs: &["kotlinc"],
        how: How::Build { compile: "{file} -include-runtime -d {out}", ext: ".jar", run: "java -jar" },
        ..launcher("kt", "Kotlin", Jvm)
    },
    // Las versiones nuevas llaman `kotlinr` al ejecutable de siempre.
    command("kts", "Kotlin", Jvm, &["kotlinr", "kotlin"], "{file}"),
    // Sin `--server=false` deja un servidor de compilación en marcha.
    command("scala", "Scala", Jvm, &["scala", "scala3"], "--server=false {file}").args_after("--"),
    command("sc", "Scala", Jvm, &["scala", "scala3"], "--server=false {file}").args_after("--"),
    launcher("groovy", "Groovy", Jvm).since(5),
    command("clj", "Clojure", Jvm, &["clojure", "clj"], "-M {file}"),
    // Lenguajes compilados: con su propio «run», o compilando en la carpeta
    // temporal. GCC antes que Clang: en Windows, Clang necesita además las
    // herramientas de Visual Studio.
    build("c", "C", &["gcc", "clang"], "-o {out} {file}"),
    build("cpp", "C++", &["g++", "clang++"], "-o {out} {file}"),
    build("cc", "C++", &["g++", "clang++"], "-o {out} {file}"),
    build("cxx", "C++", &["g++", "clang++"], "-o {out} {file}"),
    build("rs", "Rust", &["rustc"], "--edition 2021 --crate-name wterminal_run -o {out} {file}"),
    build("swift", "Swift", &["swiftc"], "-o {out} {file}"),
    build("f90", "Fortran", &["gfortran"], "-o {out} {file}"),
    build("f95", "Fortran", &["gfortran"], "-o {out} {file}"),
    command("go", "Go", Compiled, &["go"], "run {file}"),
    command("zig", "Zig", Compiled, &["zig"], "run {file}").args_after("--"),
    command("nim", "Nim", Compiled, &["nim"], "r {file}"),
    command("nims", "NimScript", Compiled, &["nim"], "e {file}"),
    command("cr", "Crystal", Compiled, &["crystal"], "run {file}").args_after("--"),
    command("v", "V", Compiled, &["v"], "run {file}"),
    command("vsh", "V", Compiled, &["v"], "run {file}"),
    command("dart", "Dart", Compiled, &["dart"], "run {file}"),
    command("cs", "C#", Compiled, &["dotnet"], "run --file {file}").args_after("--"),
    command("csx", "C#", Compiled, &["csi"], "{file}"),
    // Haxe busca la clase por su nombre, que es el del archivo.
    command("hx", "Haxe", Compiled, &["haxe"], "-p {dir} --run {stem}"),
    command("hxml", "Haxe", Compiled, &["haxe"], "{file}"),
    // Funcionales y lógicos.
    command("hs", "Haskell", Functional, &["runghc"], "{file}"),
    command("lhs", "Haskell", Functional, &["runghc"], "{file}"),
    command("ml", "OCaml", Functional, &["ocaml"], "{file}"),
    command("sml", "Standard ML", Functional, &["sml"], "{file}"),
    command("fsx", "F#", Functional, &["dotnet"], "fsi {file}"),
    command("rkt", "Racket", Functional, &["racket"], "{file}"),
    command("scm", "Scheme", Functional, &["plt-r5rs", "guile"], "{file}"),
    command("lisp", "Common Lisp", Functional, &["sbcl"], "--script {file}"),
    command("exs", "Elixir", Functional, &["elixir"], "{file}"),
    command("ex", "Elixir", Functional, &["elixir"], "{file}"),
    command("erl", "Erlang", Functional, &["escript"], "{file}"),
    command("escript", "Erlang", Functional, &["escript"], "{file}"),
    command("lean", "Lean", Functional, &["lean"], "--run {file}"),
    command("idr", "Idris 2", Functional, &["idris2"], "--exec main {file}"),
    command("prolog", "Prolog", Functional, &["swipl"], "{file}").args_after("--"),
    command("pi", "Picat", Functional, &["picat"], "{file}"),
    command("fth", "Forth", Functional, &["gforth"], "{file}"),
    // Cálculo y ciencia.
    command("jl", "Julia", Math, &["julia"], "{file}"),
    launcher("r", "R", Math).since(5),
    command("m", "GNU Octave", Math, &["octave-cli", "octave"], "{file}"),
    // Maxima toma `\` por un escape.
    command("mac", "Maxima", Math, &["maxima"], "--very-quiet -b {file/}"),
    command("gp", "PARI/GP", Math, &["gp"], "{file}"),
    command("wls", "Wolfram Language", Math, &["wolframscript"], "-file {file}"),
    command("ipynb", "Jupyter", Math, &["jupyter"], "notebook {file}"),
    // Bases de datos: las consultas se ejecutan y las bases se abren en su
    // cliente. Un `.sql`, en una base en memoria, sin tocar ninguna.
    command("sql", "SQLite", Databases, &["sqlite3"], "-batch -init {file} :memory: .quit").since(6),
    command("sqlite", "SQLite", Databases, &["sqlite3"], "{file}"),
    command("sqlite3", "SQLite", Databases, &["sqlite3"], "{file}"),
    command("db", "SQLite", Databases, &["sqlite3"], "{file}"),
    command("db3", "SQLite", Databases, &["sqlite3"], "{file}"),
    command("duckdb", "DuckDB", Databases, &["duckdb"], "{file}"),
    command("ddb", "DuckDB", Databases, &["duckdb"], "{file}"),
    command("pgsql", "PostgreSQL", Databases, &["psql"], "-f {file}"),
    command("psql", "PostgreSQL", Databases, &["psql"], "-f {file}"),
    command("cypher", "Neo4j", Databases, &["cypher-shell"], "-f {file}"),
    command("cql", "Cassandra", Databases, &["cqlsh"], "-f {file}"),
    // Herramientas.
    command("just", "just", Tools, &["just"], "--justfile {file}"),
    command("mk", "Make", Tools, &["make", "gmake", "mingw32-make"], "-f {file}"),
    command("mak", "Make", Tools, &["make", "gmake", "mingw32-make"], "-f {file}"),
    command("cmake", "CMake", Tools, &["cmake"], "-P {file}"),
    command("ninja", "Ninja", Tools, &["ninja"], "-f {file}"),
    command("rake", "Rake", Tools, &["rake"], "-f {file}"),
    command("gguf", "llama.cpp", Tools, &["llama-cli"], "-m {file}"),
    // WSL, contenedores, Android y máquinas virtuales.
    command("wsl", "WSL", Machines, &["wsl"], "--install --from-file {file}").only_windows(),
    command("dockerfile", "Docker", Machines, &["docker", "podman"], "build -f {file} {dir}"),
    command("containerfile", "Podman", Machines, &["podman", "docker"], "build -f {file} {dir}"),
    command("apk", "Android", Machines, &["adb"], "install {file}"),
    command("vbox", "VirtualBox", Machines, &["VBoxManage"], "startvm {file}"),
    command("ova", "VirtualBox", Machines, &["VBoxManage"], "import {file}"),
    command("ovf", "VirtualBox", Machines, &["VBoxManage"], "import {file}"),
    command("qcow2", "QEMU", Machines, &["qemu-system-x86_64"], "-m 2048 -hda {file}"),
    command("wsb", "Windows Sandbox", Machines, &["WindowsSandbox"], "{file}").only_windows(),
];

/// La fila de una extensión (con o sin punto, en mayúsculas o minúsculas).
pub fn runner_for(ext: &str) -> Option<&'static FileRunner> {
    let ext = ext.trim_start_matches('.');
    FILE_RUNNERS
        .iter()
        .find(|runner| runner.ext.eq_ignore_ascii_case(ext))
}

/// La fila del tipo de un archivo.
pub fn runner_for_path(path: &str) -> Option<&'static FileRunner> {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let (stem, ext) = name.rsplit_once('.')?;
    (!stem.is_empty()).then(|| runner_for(ext)).flatten()
}

fn parent_and_stem(path: &str) -> (&str, &str) {
    let (dir, name) = match path.rfind(['\\', '/']) {
        Some(index) => (&path[..index], &path[index + 1..]),
        None => (".", path),
    };
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    (dir, stem)
}

/// Una carpeta entre comillas no puede acabar en barra: `"C:\"` se come la
/// comilla de cierre.
fn folder_argument(dir: &str) -> String {
    if dir.is_empty() || dir.ends_with(':') {
        format!("{dir}{}.", if dir.is_empty() { "/" } else { "\\" })
    } else {
        dir.to_string()
    }
}

/// El nombre del resultado de compilar un archivo: siempre el mismo para ese
/// archivo, sin nada raro del suyo.
fn build_name(path: &str) -> String {
    let (_, stem) = parent_and_stem(path);
    let safe: String = stem
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(40)
        .collect();
    // FNV-1a: solo para distinguir dos archivos con el mismo nombre.
    let hash = path
        .to_lowercase()
        .bytes()
        .fold(0x811c_9dc5u32, |hash, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
        });
    format!("{safe}-{hash:08x}")
}

/// La carpeta de los compilados, en la temporal del sistema.
pub fn build_dir() -> std::path::PathBuf {
    std::env::temp_dir().join("wterminal-run")
}

/// Borra los compilados de hace más de una semana. Los que se están usando no
/// se dejan borrar y se quedan para la próxima.
pub fn clean_old_builds() {
    let old = std::time::Duration::from_secs(7 * 24 * 60 * 60);
    let Ok(entries) = std::fs::read_dir(build_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let stale = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .is_ok_and(|at| at.elapsed().is_ok_and(|age| age > old));
        if stale {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// La orden de la fila que ejecuta `path`, con los programas de este equipo.
pub fn command_line_here(
    path: &str,
    kind: ShellKind,
    args: &str,
    context: &LaunchContext,
) -> Option<String> {
    let runner = runner_for_path(path)?;
    let git_bash = context.transport == Some(Transport::Msys);
    let line = command_line(runner, path, kind, args, context, &|program| {
        installed_as(program, git_bash)
    })?;
    if matches!(runner.how, How::Build { .. }) {
        let _ = std::fs::create_dir_all(build_dir());
    }
    Some(line)
}

/// Cómo se llama a un programa instalado. Git Bash solo encuentra un `.bat` por
/// su nombre completo.
fn installed_as(program: &str, git_bash: bool) -> Option<String> {
    if !crate::path_env::is_tool_installed(program) {
        return None;
    }
    let batch = crate::path_env::which(program).filter(|path| {
        git_bash
            && path.extension().is_some_and(|ext| {
                ext.eq_ignore_ascii_case("bat") || ext.eq_ignore_ascii_case("cmd")
            })
            && !path.with_extension("").is_file()
    });
    Some(match batch.as_ref().and_then(|path| path.file_name()) {
        Some(name) => name.to_string_lossy().into_owned(),
        None => program.to_string(),
    })
}

/// El programa que le falta a este equipo para ejecutar `path`: el que se
/// ofrece instalar.
pub fn missing_program(path: &str) -> Option<&'static str> {
    let runner = runner_for_path(path)?;
    if runner.is_ready(&crate::path_env::is_tool_installed_fresh) {
        return None;
    }
    runner.programs.first().copied()
}

/// La orden que ejecuta `path` en la shell `kind`, o `None` si esa extensión la
/// ejecuta el lanzador o no se puede desde ahí. `args` va detrás tal cual (ya
/// citado para la shell) e `installed` dice cómo se llama a un programa que está
/// en el PATH.
pub fn command_line(
    runner: &FileRunner,
    path: &str,
    kind: ShellKind,
    args: &str,
    context: &LaunchContext,
    installed: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    let transport = context.transport.unwrap_or(Transport::Native);
    // Dentro de una distro, un contenedor o un móvil, los programas son otros.
    let elsewhere = matches!(
        transport,
        Transport::Wsl | Transport::Docker | Transport::Android
    );
    if runner.only_windows && (elsewhere || !context.on_windows_host()) {
        return None;
    }
    let quote_text = |text: &str| match kind {
        ShellKind::Cmd => q_win(text),
        ShellKind::Powershell => q_ps(text),
        _ => q_unix(text),
    };
    let quote = |path: &str| match kind {
        ShellKind::Cmd | ShellKind::Powershell => quote_text(path),
        _ => quote_text(&unix_path_for(path, transport)),
    };
    let path = super::launch::path_for_execution(path, context);
    let program = runner
        .programs
        .iter()
        .filter(|_| !elsewhere)
        .find_map(|program| installed(program))
        .or_else(|| runner.programs.first().map(|program| program.to_string()))?;
    let (dir, stem) = parent_and_stem(&path);
    let fill = |template: &str, out: &str| {
        let mut line = String::new();
        let mut rest = template;
        while let Some((before, after)) = rest.split_once('{') {
            let (name, after) = after.split_once('}')?;
            line.push_str(before);
            line.push_str(&match name {
                "file" => quote(&path),
                // En una shell de Unix ya las lleva.
                "file/" if matches!(kind, ShellKind::Cmd | ShellKind::Powershell) => {
                    quote(&path.replace('\\', "/"))
                }
                "file/" => quote(&path),
                "dir" => quote(&folder_argument(dir)),
                "stem" => quote_text(stem),
                "out" => out.to_string(),
                _ => return None,
            });
            rest = after;
        }
        line.push_str(rest);
        Some(line)
    };
    let with_args = |line: String| match args.trim() {
        "" => line,
        args if runner.args_after.is_empty() => format!("{line} {args}"),
        args => format!("{line} {} {args}", runner.args_after),
    };
    // Un `.bat` lo ejecuta cmd también desde Git Bash.
    let batch = std::path::Path::new(&program)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("bat") || ext.eq_ignore_ascii_case("cmd"));
    if transport == Transport::Msys && batch && runner.how != How::Launcher {
        let native = LaunchContext {
            transport: Some(Transport::Native),
            ..context.clone()
        };
        let line = command_line(runner, &path, ShellKind::Cmd, "", &native, &|_| {
            Some(program.clone())
        })?;
        return Some(with_args(through_cmd(&line)));
    }
    match runner.how {
        How::Launcher => None,
        How::Command(template) => Some(with_args(format!("{program} {}", fill(template, "")?))),
        How::Build { compile, ext, run } => {
            let name = build_name(&path);
            let ext = match ext {
                "" if context.on_windows_host() && !elsewhere => ".exe",
                other => other,
            };
            let out = if elsewhere {
                q_unix(&format!("/tmp/wterminal-{name}{ext}"))
            } else {
                quote(&build_dir().join(format!("{name}{ext}")).to_string_lossy())
            };
            let compile = format!("{program} {}", fill(compile, &out)?);
            let run = match (run, kind) {
                ("", ShellKind::Powershell) => format!("& {out}"),
                ("", _) => out,
                (run, _) => format!("{run} {out}"),
            };
            let run = with_args(run);
            Some(if kind == ShellKind::Powershell {
                // Windows PowerShell no tiene `&&`.
                format!("{compile}; if ($?) {{ {run} }}")
            } else {
                format!("{compile} && {run}")
            })
        }
    }
}

#[cfg(test)]
mod tests;
