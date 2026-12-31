//! Qué clases de archivo reconoce el panel y cómo se agrupan.
//!
//! Lo que se ejecuta sale de la tabla común (`runners.rs`); aquí solo se añade
//! lo que no ejecuta ninguna orden: programas, paquetes y lo que se abre con la
//! aplicación del sistema. La ventana no tiene lista propia: pinta la que le
//! llega de [`FileTypes`].

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::runners::{Group, How, FILE_RUNNERS};
use crate::platform::script_associations::{custom_extensions, CUSTOM_GROUP};
use crate::platform::traits::HostPlatform;

/// Cómo se ejecuta (o se abre) un archivo. No es lo mismo que su extensión:
/// un archivo sin extensión con shebang `#!/bin/bash` es `Shell`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScriptType {
    Powershell,
    Batch,
    Shell,
    Fish,
    Python,
    Node,
    Vbscript,
    Ruby,
    Php,
    Perl,
    Lua,
    Rscript,
    Groovy,
    Java,
    /// Con la orden de su fila (`runners.rs`) o con la que puso el usuario.
    Runner,
    Program,
    Database,
    Registry,
    LinuxPackage,
    Html,
    Image,
    Audio,
    Video,
}

impl ScriptType {
    /// Se lanza escribiendo un comando en la terminal.
    pub fn runnable(self) -> bool {
        !matches!(
            self,
            ScriptType::Database
                | ScriptType::Registry
                | ScriptType::LinuxPackage
                | ScriptType::Html
                | ScriptType::Image
                | ScriptType::Audio
                | ScriptType::Video
        )
    }

    /// Marcado de fábrica en el panel, y lo que crea alias: lo que ejecuta el
    /// propio sistema.
    fn is_default(self, is_windows: bool) -> bool {
        if is_windows {
            matches!(
                self,
                ScriptType::Batch
                    | ScriptType::Powershell
                    | ScriptType::Vbscript
                    | ScriptType::Program
                    | ScriptType::Java
            )
        } else {
            matches!(
                self,
                ScriptType::Shell | ScriptType::Fish | ScriptType::LinuxPackage
            )
        }
    }
}

/// Extensión -> tipo, de lo que ejecuta el lanzador (`launch.rs`). El shebang
/// solo manda cuando la extensión no dice nada.
#[rustfmt::skip]
pub static SCRIPT_TYPES: &[(&str, ScriptType)] = &[
    (".ps1", ScriptType::Powershell),
    (".psm1", ScriptType::Powershell),
    (".psd1", ScriptType::Powershell),
    (".bat", ScriptType::Batch),
    (".cmd", ScriptType::Batch),
    (".sh", ScriptType::Shell),
    (".bash", ScriptType::Shell),
    (".zsh", ScriptType::Shell),
    (".ksh", ScriptType::Shell),
    (".fish", ScriptType::Fish),
    (".py", ScriptType::Python),
    (".pyw", ScriptType::Python),
    (".pyz", ScriptType::Python),
    (".js", ScriptType::Node),
    (".mjs", ScriptType::Node),
    (".cjs", ScriptType::Node),
    (".ts", ScriptType::Node),
    (".mts", ScriptType::Node),
    (".cts", ScriptType::Node),
    (".vbs", ScriptType::Vbscript),
    (".rb", ScriptType::Ruby),
    (".php", ScriptType::Php),
    (".phar", ScriptType::Php),
    (".pl", ScriptType::Perl),
    (".lua", ScriptType::Lua),
    (".r", ScriptType::Rscript),
    (".groovy", ScriptType::Groovy),
    (".jar", ScriptType::Java),
];

/// Extensión -> intérprete por defecto, cuando el archivo no trae shebang. La
/// primera de cada intérprete es la de los archivos sin extensión que lo piden
/// en su shebang.
#[rustfmt::skip]
pub static EXT_INTERPRETERS: &[(&str, &str)] = &[
    (".sh", "sh"), (".bash", "bash"), (".zsh", "zsh"), (".ksh", "ksh"),
    (".fish", "fish"), (".py", "python"), (".pyw", "python"), (".pyz", "python"),
    (".js", "node"), (".mjs", "node"), (".cjs", "node"), (".ts", "node"),
    (".mts", "node"), (".cts", "node"),
    (".ps1", "powershell"), (".rb", "ruby"), (".php", "php"), (".phar", "php"),
    (".pl", "perl"),
    (".lua", "lua"), (".r", "Rscript"), (".groovy", "groovy"), (".jar", "java"),
];

pub fn script_type_for_ext(ext: &str) -> Option<ScriptType> {
    SCRIPT_TYPES
        .iter()
        .find(|(candidate, _)| *candidate == ext)
        .map(|(_, kind)| *kind)
}

pub fn interpreter_for_ext(ext: &str) -> Option<&'static str> {
    EXT_INTERPRETERS
        .iter()
        .find(|(candidate, _)| *candidate == ext)
        .map(|(_, bin)| *bin)
}

/// Lo que no ejecuta ninguna orden de la tabla: una casilla del panel.
struct Resource {
    /// Su nombre se traduce con `scripts.filter.<id>.label`.
    id: &'static str,
    /// Un grupo de la tabla o uno de [`RESOURCE_GROUPS`].
    group: &'static str,
    label: &'static str,
    kind: ScriptType,
    extensions: &'static [&'static str],
}

/// Los grupos que no son de la tabla; se traducen con
/// `scripts.filter.<id>.label`.
const RESOURCE_GROUPS: &[(&str, &str)] = &[
    ("packages", "Paquetes y ejecutables"),
    ("content", "Web y configuración"),
    ("media", "Recursos multimedia"),
];

/// Los programas sin extensión, que en Unix se conocen por su permiso.
pub const BINARIES: &str = "packages-binary";

#[rustfmt::skip]
const RESOURCES: &[Resource] = &[
    Resource { id: "windows-registry", group: "windows", label: "Registro", kind: ScriptType::Registry, extensions: &[".reg"] },
    Resource { id: "databases-other", group: "databases", label: "MySQL / MariaDB / SQLite 2", kind: ScriptType::Database, extensions: &[".mysql", ".mariadb", ".sqlite2"] },
    Resource { id: "packages-windows", group: "packages", label: "Windows · ejecutables", kind: ScriptType::Program, extensions: &[".exe", ".com", ".msi", ".msix", ".msixbundle"] },
    Resource { id: "packages-debian", group: "packages", label: "Linux · Debian / Ubuntu", kind: ScriptType::LinuxPackage, extensions: &[".deb", ".udeb"] },
    Resource { id: "packages-rpm", group: "packages", label: "Linux · RPM", kind: ScriptType::LinuxPackage, extensions: &[".rpm"] },
    Resource { id: "packages-portable", group: "packages", label: "Linux · portables", kind: ScriptType::LinuxPackage, extensions: &[".appimage", ".run", ".ebuild", ".pkg.tar.zst", ".pkg.tar.xz", ".txz"] },
    Resource { id: "packages-sandbox", group: "packages", label: "Linux · sandbox y otros", kind: ScriptType::LinuxPackage, extensions: &[".flatpak", ".flatpakref", ".flatpakrepo", ".snap", ".xbps", ".eopkg", ".pet", ".sfs"] },
    Resource { id: BINARIES, group: "packages", label: "Binarios sin extensión", kind: ScriptType::Program, extensions: &[] },
    Resource { id: "content-web", group: "content", label: "Web", kind: ScriptType::Html, extensions: &[".html", ".htm", ".css", ".scss", ".less", ".xml", ".xsl"] },
    Resource { id: "content-config", group: "content", label: "Configuración y documentación", kind: ScriptType::Html, extensions: &[".json", ".jsonc", ".yaml", ".yml", ".toml", ".ini", ".conf", ".env", ".md", ".markdown", ".properties"] },
    Resource { id: "media-images", group: "media", label: "Imágenes", kind: ScriptType::Image, extensions: &[".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp", ".svg", ".ico"] },
    Resource { id: "media-audio", group: "media", label: "Audio", kind: ScriptType::Audio, extensions: &[".mp3", ".wav", ".flac", ".ogg", ".m4a", ".aac", ".opus"] },
    Resource { id: "media-video", group: "media", label: "Vídeo", kind: ScriptType::Video, extensions: &[".mp4", ".mkv", ".webm", ".avi", ".mov", ".m4v", ".wmv"] },
];

/// Lo que se sabe de una extensión.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownExt {
    /// La casilla del panel a la que pertenece.
    pub type_id: String,
    pub kind: ScriptType,
    pub runnable: bool,
    /// También se abre con la aplicación del sistema.
    pub openable: bool,
    /// En un proyecto es casi siempre código fuente, no algo que lanzar.
    pub is_source: bool,
}

/// Una casilla de «Tipos de archivo».
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileType {
    /// El de su primera extensión (`py`) o el del recurso (`media-audio`).
    pub id: String,
    pub label: String,
    pub extensions: Vec<String>,
    /// Marcada de fábrica.
    pub default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileGroup {
    pub id: String,
    pub label: String,
    pub types: Vec<FileType>,
}

/// Todos los tipos de archivo del panel, con lo que se sabe de cada extensión.
#[derive(Debug, Clone, Default)]
pub struct FileTypes {
    pub groups: Vec<FileGroup>,
    known: HashMap<String, KnownExt>,
}

/// De dónde sale un texto: `(clave, texto en español)` -> traducido.
type Translate<'a> = &'a dyn Fn(&str, &str) -> String;

impl FileTypes {
    /// Los de este equipo, con las órdenes que haya puesto el usuario.
    pub fn here() -> FileTypes {
        let translator = crate::i18n::Translator::new(&crate::i18n::active_language());
        FileTypes::new(
            crate::platform::host().is_windows(),
            &crate::preferences::current().script_run_commands,
            &|key, spanish| translator.t(key, spanish),
        )
    }

    /// `own` son las órdenes del usuario (`scriptRunCommands`).
    pub fn new(is_windows: bool, own: &str, translate: Translate<'_>) -> FileTypes {
        let mut types = FileTypes::default();
        let resource_text =
            |id: &str, spanish: &str| translate(&format!("scripts.filter.{id}.label"), spanish);
        let table_groups = Group::ALL.iter().map(|group| (group.id(), group.label()));
        for (id, label) in table_groups.chain([(CUSTOM_GROUP, "Las que añades tú")]) {
            types.add_group(id, translate(&format!("settings.assocGroup.{id}"), label));
        }
        for (id, label) in RESOURCE_GROUPS {
            types.add_group(id, resource_text(id, label));
        }

        for row in FILE_RUNNERS {
            if row.only_windows && !is_windows {
                continue;
            }
            let ext = format!(".{}", row.ext);
            let kind = script_type_for_ext(&ext).unwrap_or(ScriptType::Runner);
            types.add_ext(
                row.group.id(),
                (row.ext, row.name),
                &ext,
                KnownExt {
                    type_id: String::new(),
                    kind,
                    runnable: true,
                    openable: row.how != How::Launcher,
                    is_source: row.group.is_source() && kind != ScriptType::Java,
                },
                kind.is_default(is_windows),
            );
        }
        // Lo que ejecuta el lanzador sin fila propia (`.psm1`) va con la primera
        // extensión de su tipo.
        for (ext, kind) in SCRIPT_TYPES {
            if types.known.contains_key(*ext) {
                continue;
            }
            let first = SCRIPT_TYPES
                .iter()
                .filter(|(_, other)| other == kind)
                .find_map(|(other, _)| types.known.get(*other).cloned());
            if let Some(first) = first {
                types.join(ext, first);
            }
        }
        for resource in RESOURCES {
            if resource.id == BINARIES && is_windows {
                continue;
            }
            types.add_type(
                resource.group,
                resource.id,
                &resource_text(resource.id, resource.label),
                resource.kind.is_default(is_windows),
            );
            for ext in resource.extensions {
                let runnable = resource.kind.runnable();
                types.join(
                    ext,
                    KnownExt {
                        type_id: resource.id.to_string(),
                        kind: resource.kind,
                        runnable,
                        openable: !runnable,
                        is_source: false,
                    },
                );
            }
        }
        for ext in custom_extensions(own) {
            let ext_with_dot = format!(".{ext}");
            // Con una orden del usuario se ejecuta también lo que solo se abría.
            if let Some(known) = types.known.get_mut(&ext_with_dot) {
                known.runnable = true;
                continue;
            }
            types.add_ext(
                CUSTOM_GROUP,
                (&ext, &ext_with_dot),
                &ext_with_dot,
                KnownExt {
                    type_id: String::new(),
                    kind: ScriptType::Runner,
                    runnable: true,
                    openable: true,
                    is_source: false,
                },
                false,
            );
        }

        // Primero lo que viene marcado: es lo propio de cada sistema.
        types.groups.retain(|group| !group.types.is_empty());
        for group in &mut types.groups {
            group.types.sort_by_key(|file_type| !file_type.default);
        }
        types.groups.sort_by_key(|group| !group.types[0].default);
        types
    }

    fn add_group(&mut self, id: &str, label: String) {
        self.groups.push(FileGroup {
            id: id.to_string(),
            label,
            types: Vec::new(),
        });
    }

    fn add_type(&mut self, group: &str, id: &str, label: &str, default: bool) {
        let group = self
            .groups
            .iter_mut()
            .find(|candidate| candidate.id == group)
            .expect("cada tipo está en un grupo del panel");
        group.types.push(FileType {
            id: id.to_string(),
            label: label.to_string(),
            extensions: Vec::new(),
            default,
        });
    }

    /// Una extensión en la casilla de ese nombre, que se crea si es la primera.
    fn add_ext(
        &mut self,
        group: &str,
        (id, label): (&str, &str),
        ext: &str,
        mut known: KnownExt,
        default: bool,
    ) {
        let existing = self
            .groups
            .iter()
            .filter(|candidate| candidate.id == group)
            .flat_map(|candidate| &candidate.types)
            .find(|file_type| file_type.label == label)
            .map(|file_type| file_type.id.clone());
        known.type_id = existing.unwrap_or_else(|| {
            self.add_type(group, id, label, default);
            id.to_string()
        });
        self.join(ext, known);
    }

    /// Una extensión en una casilla que ya está.
    fn join(&mut self, ext: &str, known: KnownExt) {
        if let Some(file_type) = self
            .groups
            .iter_mut()
            .flat_map(|group| &mut group.types)
            .find(|file_type| file_type.id == known.type_id)
        {
            file_type.extensions.push(ext.to_string());
        }
        self.known.insert(ext.to_string(), known);
    }

    /// Lo que se sabe de una extensión, en minúsculas y con punto.
    pub fn known(&self, ext: &str) -> Option<&KnownExt> {
        self.known.get(ext)
    }

    pub fn types(&self) -> impl Iterator<Item = &FileType> {
        self.groups.iter().flat_map(|group| &group.types)
    }

    pub fn all_ids(&self) -> Vec<String> {
        self.types().map(|file_type| file_type.id.clone()).collect()
    }

    pub fn default_ids(&self) -> Vec<String> {
        self.types()
            .filter(|file_type| file_type.default)
            .map(|file_type| file_type.id.clone())
            .collect()
    }

    /// Las casillas que pide la ventana: sin lista, las de fábrica; con ella,
    /// las que existen.
    pub fn chosen(&self, raw: Option<Vec<String>>) -> Vec<String> {
        match raw {
            None => self.default_ids(),
            Some(ids) => ids
                .into_iter()
                .filter(|id| self.types().any(|file_type| file_type.id == *id))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn types(is_windows: bool, own: &str) -> FileTypes {
        FileTypes::new(is_windows, own, &|_, spanish| spanish.to_string())
    }

    fn find<'a>(types: &'a FileTypes, id: &str) -> &'a FileType {
        types
            .types()
            .find(|file_type| file_type.id == id)
            .unwrap_or_else(|| panic!("no está la casilla {id}"))
    }

    #[test]
    fn cada_extension_del_lanzador_tiene_su_tipo() {
        assert_eq!(script_type_for_ext(".ps1"), Some(ScriptType::Powershell));
        assert_eq!(script_type_for_ext(".cmd"), Some(ScriptType::Batch));
        assert_eq!(script_type_for_ext(".mjs"), Some(ScriptType::Node));
        assert_eq!(script_type_for_ext(".ts"), Some(ScriptType::Node));
        assert_eq!(script_type_for_ext(".jar"), Some(ScriptType::Java));
        assert_eq!(script_type_for_ext(".txt"), None);
    }

    /// Lo que hacía falta: el panel conoce todo lo que sabe ejecutar WTerminal.
    #[test]
    fn cada_fila_de_la_tabla_esta_en_el_panel_y_se_ejecuta() {
        let types = types(true, "");
        for row in FILE_RUNNERS {
            let ext = format!(".{}", row.ext);
            let known = types.known(&ext).unwrap_or_else(|| panic!("{ext}"));
            assert!(known.runnable, "{ext}");
            assert_eq!(known.openable, row.how != How::Launcher, "{ext}");
            let file_type = find(&types, &known.type_id);
            assert_eq!(file_type.label, row.name, "{ext}");
            assert!(file_type.extensions.contains(&ext), "{ext}");
        }
    }

    /// Las tres listas de antes se habían separado sin que nadie lo viera.
    #[test]
    fn cada_extension_conocida_sale_en_una_sola_casilla() {
        for is_windows in [true, false] {
            let types = types(is_windows, "mio=mio {file}");
            let shown: Vec<&String> = types.types().flat_map(|t| &t.extensions).collect();
            let unique: BTreeSet<&String> = shown.iter().copied().collect();
            assert_eq!(unique.len(), shown.len(), "una extensión está dos veces");
            assert_eq!(unique.len(), types.known.len());
            for (ext, known) in &types.known {
                assert!(unique.contains(ext), "{ext}");
                assert!(find(&types, &known.type_id).extensions.contains(ext));
                assert!(known.runnable || known.openable, "{ext}");
            }
            for (ext, _) in SCRIPT_TYPES {
                assert!(types.known(ext).is_some(), "{ext}");
            }
            for resource in RESOURCES {
                for ext in resource.extensions {
                    let known = types.known(ext).unwrap_or_else(|| panic!("{ext}"));
                    assert_eq!(known.type_id, resource.id, "{ext} ya es de la tabla");
                }
            }
        }
    }

    #[test]
    fn cada_casilla_tiene_un_id_propio_y_algo_dentro() {
        for is_windows in [true, false] {
            let types = types(is_windows, "mio=mio {file}");
            let ids = types.all_ids();
            let unique: BTreeSet<&String> = ids.iter().collect();
            assert_eq!(unique.len(), ids.len());
            for file_type in types.types() {
                assert!(!file_type.label.is_empty(), "{}", file_type.id);
                assert_eq!(
                    file_type.extensions.is_empty(),
                    file_type.id == BINARIES,
                    "{}",
                    file_type.id
                );
            }
        }
    }

    #[test]
    fn las_extensiones_de_un_lenguaje_van_juntas() {
        let types = types(true, "");
        assert_eq!(find(&types, "py").extensions, [".py", ".pyw", ".pyz"]);
        assert_eq!(find(&types, "ps1").extensions, [".ps1", ".psm1", ".psd1"]);
        assert_eq!(find(&types, "js").extensions, [".js", ".mjs", ".cjs"]);
        assert_eq!(find(&types, "ts").extensions, [".ts", ".mts", ".cts"]);
        assert_eq!(find(&types, "cpp").extensions, [".cpp", ".cc", ".cxx"]);
        assert_eq!(find(&types, "bat").extensions, [".bat", ".cmd"]);
        // Un `.java` es código y un `.jar`, un programa.
        assert_eq!(find(&types, "java").extensions, [".java"]);
        assert_eq!(find(&types, "jar").extensions, [".jar"]);
    }

    #[test]
    fn lo_que_se_abre_no_se_ejecuta_y_lo_de_una_orden_hace_las_dos_cosas() {
        let types = types(true, "");
        let flags = |ext: &str| {
            let known = types.known(ext).unwrap();
            (known.runnable, known.openable)
        };
        assert_eq!(flags(".ps1"), (true, false));
        assert_eq!(flags(".exe"), (true, false));
        assert_eq!(flags(".png"), (false, true));
        assert_eq!(flags(".reg"), (false, true));
        assert_eq!(flags(".mysql"), (false, true));
        assert_eq!(flags(".db"), (true, true));
        assert_eq!(flags(".rs"), (true, true));
        assert_eq!(types.known(".txt"), None);
    }

    #[test]
    fn es_codigo_fuente_lo_de_los_lenguajes_y_no_lo_de_las_shells() {
        let types = types(true, "");
        for ext in [".py", ".js", ".rs", ".java", ".hs", ".jl", ".sql", ".mk"] {
            assert!(types.known(ext).unwrap().is_source, "{ext}");
        }
        for ext in [
            ".sh", ".ps1", ".nu", ".vbs", ".ahk", ".jar", ".vbox", ".exe",
        ] {
            assert!(!types.known(ext).unwrap().is_source, "{ext}");
        }
    }

    /// Los alias salen de lo marcado de fábrica: un tipo nuevo no crea ninguno.
    #[test]
    fn de_fabrica_se_marca_lo_que_ejecuta_el_propio_sistema() {
        assert_eq!(
            types(true, "mio=mio {file}").default_ids(),
            ["bat", "ps1", "vbs", "jar", "packages-windows"]
        );
        assert_eq!(
            types(false, "").default_ids(),
            [
                "sh",
                "bash",
                "zsh",
                "ksh",
                "fish",
                "packages-debian",
                "packages-rpm",
                "packages-portable",
                "packages-sandbox"
            ]
        );
    }

    #[test]
    fn cada_sistema_ensena_primero_lo_suyo() {
        let first = |is_windows: bool| {
            let types = types(is_windows, "");
            let ids: Vec<String> = types.groups.iter().map(|group| group.id.clone()).collect();
            (types.groups[0].types[0].id.clone(), ids)
        };
        let (windows, groups) = first(true);
        assert_eq!(windows, "bat");
        assert_eq!(groups[..4], ["shells", "windows", "jvm", "packages"]);
        let (linux, groups) = first(false);
        assert_eq!(linux, "sh");
        assert_eq!(groups[..2], ["shells", "packages"]);
    }

    #[test]
    fn lo_que_solo_existe_en_windows_no_se_ofrece_fuera() {
        let linux = types(false, "");
        for ext in [".wsf", ".ahk", ".wsb", ".wsl"] {
            assert_eq!(linux.known(ext), None, "{ext}");
            assert!(types(true, "").known(ext).is_some(), "{ext}");
        }
        assert!(linux.all_ids().contains(&BINARIES.to_string()));
        assert!(!types(true, "").all_ids().contains(&BINARIES.to_string()));
    }

    #[test]
    fn las_ordenes_del_usuario_anaden_sus_extensiones() {
        let types = types(
            true,
            "mio=mio {file}\nmd=glow {file}\npy=py -3 {file}\nexe=no {file}",
        );
        let group = types.groups.iter().find(|g| g.id == CUSTOM_GROUP).unwrap();
        assert_eq!(group.types.len(), 1);
        assert_eq!(group.types[0].label, ".mio");
        assert_eq!(group.types[0].extensions, [".mio"]);
        assert!(!group.types[0].default);
        // Lo que ya tenía casilla sigue en ella, y ahora también se ejecuta.
        let markdown = types.known(".md").unwrap();
        assert_eq!(markdown.type_id, "content-config");
        assert!(markdown.runnable && markdown.openable);
        assert_eq!(types.known(".py").unwrap().type_id, "py");
        // Sin órdenes propias, el grupo no está.
        assert!(super::tests::types(true, "")
            .groups
            .iter()
            .all(|group| group.id != CUSTOM_GROUP));
    }

    #[test]
    fn una_casilla_desconocida_se_descarta_sin_tirar_las_demas() {
        let types = types(true, "");
        let ids = |values: &[&str]| Some(values.iter().map(|id| id.to_string()).collect());
        assert_eq!(types.chosen(ids(&["rs", "inventada"])), ["rs"]);
        assert_eq!(types.chosen(None), types.default_ids());
        // Una lista vacía es una elección explícita: no se ofrece nada.
        assert!(types.chosen(ids(&[])).is_empty());
    }

    #[test]
    fn cada_interprete_de_shebang_lleva_a_una_casilla() {
        let types = types(true, "");
        for (ext, interpreter) in EXT_INTERPRETERS {
            assert!(types.known(ext).is_some(), "{ext} ({interpreter})");
        }
    }

    #[test]
    fn los_nombres_se_traducen_con_su_clave() {
        let types = FileTypes::new(true, "", &|key, _| format!("<{key}>"));
        let group = |id: &str| types.groups.iter().find(|g| g.id == id).unwrap();
        assert_eq!(group("compiled").label, "<settings.assocGroup.compiled>");
        assert_eq!(group("media").label, "<scripts.filter.media.label>");
        assert_eq!(
            find(&types, "media-audio").label,
            "<scripts.filter.media-audio.label>"
        );
        // El nombre de un lenguaje es el mismo en todos los idiomas.
        assert_eq!(find(&types, "rs").label, "Rust");
    }
}
