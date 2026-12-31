//! Catálogo de acciones de "entorno y dependencias adicionales".
//!
//! Port de `electron/main/installActions.js`.
//!
//! Cada acción se limita a escribir un comando en la terminal activa: el
//! usuario ve exactamente qué se va a ejecutar y mantiene el control total
//! (puede cancelar con Ctrl+C, como cualquier otro comando). No se ejecuta
//! nada oculto ni con permisos elevados por detrás.
//!
//! Dos campos deciden cuándo se ve cada acción en el panel (ver
//! `filter_available_actions` en `commands_panels.rs`):
//!   - `check_cmd` -> se OCULTA si ese comando ya está instalado ("Instalar X"
//!     no tiene sentido cuando X ya está);
//!   - `requires_cmd` -> las acciones de ciclo de vida se muestran solo si
//!     ese comando está instalado (actualizar, verificar o usar algo que
//!     todavía no existe en el sistema). Las instalaciones base permanecen
//!     visibles para poder preparar el runtime que les falta.
//!
//! Así, para cada herramienta se ofrece "Instalar" antes y
//! "Actualizar"/"Ver" después, nunca las dos cosas a la vez.
//!
//! El catálogo se escribe en español y se traduce al generarlo: `t` resuelve
//! las etiquetas que salen de un patrón ("Instalar X (winget)", "Actualizar a
//! la última versión"...), que son la mayoría. Los ids, los comandos y el
//! orden no dependen del idioma, que es lo que el resto del sistema usa para
//! identificar una acción.

use std::collections::BTreeMap;

use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};

use crate::i18n::Translator;
use crate::wsl_env::WslContext;

use super::descriptions::action_description;

mod updates;

/// Estado de una sonda que no pudo concluir. Se serializa para que el panel
/// pueda dejar la acción visible, pero deshabilitada, sin presentarla como una
/// instalación pendiente.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DetectionStatus {
    Unknown,
}

/// Orden en el que se pintan los apartados del panel. Es fijo a propósito:
/// depende solo de qué apartados existen en este sistema, no del orden en que
/// se hayan ido añadiendo acciones al catálogo. Lo que no esté aquí va al
/// final, alfabéticamente.
#[rustfmt::skip]
pub static GROUP_ORDER: &[&str] = &[
    "Actualizaciones",
    "Shells",
    "Complementos de shell",
    "Sistema y herramientas",
    "Lenguajes",
    "Frameworks",
    "Inteligencia artificial",
    "Visores de archivos",
    "Virtualización",
    "Compatibilidad Windows",
    "WSL",
    "Contenedores y Kubernetes",
    "Android · ADB",
    "Red y acceso remoto",
];

// Nombres de los subgrupos (el plegable de segundo nivel: todas las acciones
// de UNA herramienta juntas). Se centralizan porque varias plataformas tienen
// que coincidir exactamente para no partir la misma herramienta en dos.
const ADB_SUBGROUP: &str = "ADB · Android Platform Tools";
const SSH_SUBGROUP: &str = "SSH (OpenSSH)";
const ADB_GROUP: &str = "Android · ADB";
const SSH_GROUP: &str = "Red y acceso remoto";
const DOCKER_GROUP: &str = "Contenedores y Kubernetes";
const WSL_GROUP: &str = "WSL";
/// «Activar WSL», una distribución (`wsl-distro-debian`) y un programa para
/// dentro de las elegidas (`wsl-tool-git`).
pub const WSL_BASE_ID: &str = "wsl-install-base";
pub const WSL_DISTRO: &str = "wsl-distro-";
pub const WSL_TOOL: &str = "wsl-tool-";
const VIEWER_GROUP: &str = "Visores de archivos";
const CODE_EDITORS_SUBGROUP: &str = "Editores de código";
const CODE_EDITORS_ABOUT: &str = "Programas para escribir código y texto; puedes tener varios.";
const BLESH_SUBGROUP: &str = "ble.sh · sugerencias y colores en bash";
const UPDATES_GROUP: &str = "Actualizaciones";
const SHELLS_GROUP: &str = "Shells";
/// Lo que se carga dentro de una shell que ya tienes y cambia cómo editas,
/// sugiere o colorea (Clink en cmd, PSReadLine en PowerShell, ble.sh en bash).
/// Criterio (15-12): «Shells» es lo que abre una pestaña propia en el selector
/// de entorno, sola o lanzando otras (gsudo y NSudo abren shells elevadas);
/// «Complementos de shell», lo que no abre nada y mejora una shell; el resto,
/// programas que se ejecutan dentro de una shell, va a «Sistema y herramientas».
const SHELL_ADDONS_GROUP: &str = "Complementos de shell";
const TOOLS_GROUP: &str = "Sistema y herramientas";
const LANGUAGES_GROUP: &str = "Lenguajes";
const FRAMEWORKS_GROUP: &str = "Frameworks";
const VIRTUALIZATION_GROUP: &str = "Virtualización";
const WINDOWS_COMPAT_GROUP: &str = "Compatibilidad Windows";
/// Asistentes de IA y modelos locales. El mismo nombre agrupa sus entornos
/// en el selector de pestañas (`environments::ai`).
const AI_GROUP: &str = crate::environments::ai::AI_GROUP;
const AI_CLI_SUBGROUP: &str = "Asistentes de IA en la terminal";
const AI_MODELS_SUBGROUP: &str = "Modelos locales (Ollama)";

/// Una acción del panel. `shell` es la shell que el comando necesita para
/// funcionar (`powershell` o ninguna en particular); quien la ejecuta se
/// encarga de adaptarla a la shell de la pestaña.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallAction {
    pub id: String,
    pub label: String,
    pub short_label: Option<String>,
    pub command: String,
    /// Vacío mientras el catálogo se construye: `default_group` lo rellena
    /// antes de que la acción salga de este módulo.
    pub group: String,
    pub subgroup: Option<String>,
    pub verb: Option<String>,
    /// Texto específico de cierre para acciones que no instalan nada (por
    /// ejemplo, abrir una descarga). Si falta, se usa el cierre genérico.
    pub done: Option<String>,
    pub hint: Option<String>,
    /// Finalidad del programa o paquete. Los requisitos, permisos y el origen
    /// de instalación pertenecen a `hint`, no a este texto.
    pub description: Option<String>,
    pub shell: Option<String>,
    pub check_cmd: Option<String>,
    pub requires_cmd: Option<String>,
    /// Lo declara el catálogo solo cuando lo sabe por otra vía que no sea
    /// `check_cmd`/`requires_cmd` (las distros WSL, que vienen del inventario
    /// de la sonda). El resto lo deduce el filtro.
    pub installed: Option<bool>,
    /// `Unknown` cuando el comando de detección agotó el plazo o no pudo
    /// consultarse. Nunca debe interpretarse como «no instalado».
    pub detection_status: Option<DetectionStatus>,
    /// La clave de traducción del apartado. La rellena `translated`, en la
    /// frontera con el frontend: el catálogo no conoce los idiomas.
    pub group_key: Option<String>,
    /// La del verbo, también de `translated`: con el texto, el panel solo
    /// reconocía «Instalar» en español y en inglés (27-12).
    pub verb_key: Option<String>,
    /// Explica qué hace la herramienta del acordeón. Solo se usa en los
    /// apartados que necesitan distinguir varias utilidades parecidas.
    pub subgroup_description: Option<String>,
    /// Nombre del framework dentro de un ecosistema padre (por ejemplo,
    /// `Paket` dentro de `.NET`).
    pub subgroup_item: Option<String>,
    /// Necesita administrador en Windows (`windows_command_needs_admin`). Si
    /// WTerminal no lo es, `install_run` la lanza con gsudo o el sudo de
    /// Windows, o explica cómo conseguirlo (21-11).
    #[serde(default)]
    pub admin: bool,
}

/// Órdenes de Windows que solo funcionan como administrador. Se deduce del
/// comando, no se marca a mano, para que ninguna acción nueva se quede fuera
/// (21-11: «Instalar cliente SSH» fallaba sin decir por qué).
pub fn windows_command_needs_admin(command: &str) -> bool {
    const PATTERNS: &[&str] = &[
        "add-windowscapability",
        "remove-windowscapability",
        "enable-windowsoptionalfeature",
        "disable-windowsoptionalfeature",
        "dism ",
        "dism.exe",
        "wsl --install --no-distribution",
        "wsl.exe --install --no-distribution",
        "wsl --update",
        "wsl.exe --update",
        "-scope allusers",
        "--scope machine",
        "set-executionpolicy -scope localmachine",
    ];
    let lower = command.to_ascii_lowercase();
    PATTERNS.iter().any(|pattern| lower.contains(pattern))
}

fn mark_admin(mut action: InstallAction) -> InstallAction {
    action.admin = action.admin || windows_command_needs_admin(&action.command);
    action
}

/// Los textos de las acciones en inglés, por su texto en español. Los demás
/// idiomas leen estos: antes veían el panel entero en español (26-12).
/// shortcut: solo hay inglés; con `actions/<idioma>.json` cada uno tendría el suyo.
static ENGLISH_PHRASES: Lazy<BTreeMap<String, String>> = Lazy::new(|| {
    serde_json::from_str(include_str!("../../locales/actions/en.json")).unwrap_or_default()
});

/// La frase entera o, si lleva una de las coletillas que se añaden a otras
/// («… · seguridad de GitHub Actions (winget)», «… Necesita Node.js y npm»:
/// empiezan por un espacio), por partes.
pub(crate) fn english_phrase(spanish: &str) -> Option<String> {
    if let Some(text) = ENGLISH_PHRASES.get(spanish) {
        return Some(text.clone());
    }
    // «Ensamblador · NASM (apt)»: el origen no se traduce.
    if let Some((base, source)) = spanish.rsplit_once(" (") {
        if let Some(text) = ENGLISH_PHRASES.get(base) {
            return Some(format!("{text} ({source}"));
        }
    }
    ENGLISH_PHRASES
        .iter()
        .take_while(|(tail, _)| tail.starts_with(' '))
        .find_map(|(tail, english)| {
            let (base, rest) = spanish.split_once(tail.as_str())?;
            let base = english_phrase(base).unwrap_or_else(|| base.to_string());
            Some(base + english + rest)
        })
}

/// Lo que escriben las órdenes («No se pudo instalar…»), en inglés.
static COMMAND_MESSAGES: Lazy<BTreeMap<String, String>> = Lazy::new(|| {
    serde_json::from_str(include_str!("../../locales/actions/commands-en.json")).unwrap_or_default()
});

/// Primero los más largos: unos trozos están dentro de otros.
static COMMAND_MESSAGE: Lazy<regex::Regex> = Lazy::new(|| {
    let mut found: Vec<&String> = COMMAND_MESSAGES.keys().collect();
    found.sort_by_key(|text| std::cmp::Reverse(text.len()));
    let any: Vec<String> = found.iter().map(|text| regex::escape(text)).collect();
    regex::Regex::new(&any.join("|")).expect("son textos escapados")
});

/// Una orden con sus mensajes en el idioma del usuario: en español como está,
/// en los demás en inglés, como las explicaciones del catálogo.
pub(crate) fn command_in(language: &str, command: &str) -> String {
    if language == "es" {
        return command.to_string();
    }
    COMMAND_MESSAGE
        .replace_all(command, |found: &regex::Captures| {
            COMMAND_MESSAGES[&found[0]].as_str()
        })
        .into_owned()
}

/// El nombre de una herramienta en el idioma en el que se genera el catálogo.
fn tool_label(key: Option<&str>, label: &str, t: &Translator) -> String {
    match key {
        Some(key) => t.t(key, label),
        None if t.language == "es" => label.to_string(),
        None => english_phrase(label).unwrap_or_else(|| label.to_string()),
    }
}

/// «Actualizar X», «Ver versión de X»: se componen en el idioma del usuario.
const LABEL_VERBS: &[(&str, &str)] = &[
    ("Instalar ", "action.wslInsideInstallShort"),
    ("Actualizar ", "action.update"),
    ("Desinstalar ", "action.uninstall"),
    ("Descargar ", "action.download"),
    ("Borrar ", "action.delete"),
    ("Ver versión de ", "action.version"),
];

/// Lo que se lee de una acción sin clave propia en un idioma que no es el
/// español.
fn untranslated(language: &str, spanish: &str) -> Option<String> {
    ENGLISH_PHRASES
        .get(spanish)
        .cloned()
        .or_else(|| {
            LABEL_VERBS.iter().find_map(|(verb, key)| {
                let tool = spanish.strip_prefix(verb)?;
                let tool = english_phrase(tool).unwrap_or_else(|| tool.to_string());
                Some(crate::i18n::translate(
                    language,
                    key,
                    &[("tool", tool)],
                    spanish,
                ))
            })
        })
        .or_else(|| english_phrase(spanish))
}

impl InstallAction {
    pub(crate) fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        command: impl Into<String>,
    ) -> Self {
        InstallAction {
            id: id.into(),
            label: label.into(),
            short_label: None,
            command: command.into(),
            group: String::new(),
            subgroup: None,
            verb: None,
            done: None,
            hint: None,
            description: None,
            shell: None,
            check_cmd: None,
            requires_cmd: None,
            installed: None,
            detection_status: None,
            group_key: None,
            verb_key: None,
            subgroup_description: None,
            subgroup_item: None,
            admin: false,
        }
    }

    /// Traducción de una acción concreta del panel. Port de `translateAction`
    /// de `electron/main/i18n.js`; vive aquí, y no en `i18n`, porque el
    /// catálogo de traducciones no tiene por qué conocer el tipo de una acción:
    /// la dependencia va en un único sentido.
    ///
    /// Las claves se derivan del identificador estable de la acción
    /// (`pkg-pwsh` -> `action.pkg-pwsh.label`), de modo que traducir una acción
    /// no obliga a tocar el catálogo ni a reordenar nada. Lo que no esté
    /// traducido se queda en español, que es el idioma en el que está escrito.
    pub fn translated(&self, language: &str) -> InstallAction {
        let campo = |nombre: &str, actual: &Option<String>| -> Option<String> {
            let actual = actual.as_deref()?;
            let clave = format!("action.{}.{nombre}", self.id);
            let texto = crate::i18n::translate(language, &clave, &[], actual);
            if !tiene_hueco(&texto) && texto != actual {
                return Some(texto);
            }
            // En español el texto de la acción ya es el bueno.
            if language == "es" {
                return Some(actual.to_string());
            }
            if let Some(own) = untranslated(language, actual) {
                return Some(own);
            }
            if nombre == "hint" {
                if self.id.contains("git-pull") {
                    let fb = crate::i18n::translate(language, "action.gitPull.hint", &[], actual);
                    if fb != actual {
                        return Some(fb);
                    }
                }
                if self.id.ends_with("-uninstall") || self.id.ends_with("-remove") {
                    let fb = crate::i18n::translate(language, "action.uninstall.hint", &[], actual);
                    if fb != actual {
                        return Some(fb);
                    }
                }
            }
            Some(if tiene_hueco(&texto) {
                actual.to_string()
            } else {
                texto
            })
        };
        let nombre = |clave: String, actual: &str| {
            let texto = crate::i18n::translate(language, &clave, &[], actual);
            if language != "es" && texto == actual {
                return english_phrase(actual).unwrap_or(texto);
            }
            texto
        };
        let translated_description = campo("description", &self.description);
        let subgroup_description = self
            .subgroup
            .as_deref()
            .zip(self.subgroup_description.as_deref())
            .map(|(subgroup, fallback)| {
                if self.description.as_deref() == Some(fallback) {
                    return translated_description
                        .clone()
                        .unwrap_or_else(|| fallback.to_string());
                }
                nombre(format!("action.subgroupDescription.{subgroup}"), fallback)
            });
        let subgroup_item = self
            .subgroup_item
            .as_deref()
            .map(|item| nombre(format!("action.subgroup.{item}"), item));
        let verb_key = self.verb.as_deref().and_then(crate::i18n::verb_key_for);
        InstallAction {
            label: campo("label", &Some(self.label.clone())).unwrap_or_default(),
            short_label: campo("shortLabel", &self.short_label),
            hint: campo("hint", &self.hint),
            command: command_in(language, &self.command),
            description: translated_description,
            verb: self.verb.as_deref().map(|verb| match verb_key {
                Some(clave) => crate::i18n::translate(language, clave, &[], verb),
                None => verb.to_string(),
            }),
            verb_key: verb_key.map(str::to_string),
            done: campo("done", &self.done),
            subgroup: self
                .subgroup
                .as_deref()
                .map(|subgroup| nombre(format!("action.subgroup.{subgroup}"), subgroup)),
            group_key: crate::i18n::group_key_for(&self.group).map(str::to_string),
            subgroup_description,
            subgroup_item,
            ..self.clone()
        }
    }

    fn short(mut self, short_label: impl Into<String>) -> Self {
        self.short_label = Some(short_label.into());
        self
    }

    fn group(mut self, group: impl Into<String>) -> Self {
        self.group = group.into();
        self
    }

    fn subgroup(mut self, subgroup: impl Into<String>) -> Self {
        self.subgroup = Some(subgroup.into());
        self
    }

    fn subgroup_description(mut self, description: impl Into<String>) -> Self {
        self.subgroup_description = Some(description.into());
        self
    }

    /// Cómo se llama lo que instala, sin el verbo ni el origen: «Go», no
    /// «Instalar Go (winget)».
    pub fn name(&self, language: &str) -> String {
        let own = self.translated(language);
        match (own.subgroup_item, own.subgroup) {
            (Some(item), _) => item,
            (None, Some(tool)) if self.label.starts_with("Instalar ") => tool,
            _ => own.label,
        }
    }

    fn subgroup_item(mut self, item: impl Into<String>) -> Self {
        self.subgroup_item = Some(item.into());
        self
    }

    fn verb(mut self, verb: &str) -> Self {
        self.verb = Some(verb.to_string());
        self
    }

    fn done(mut self, done: impl Into<String>) -> Self {
        self.done = Some(done.into());
        self
    }

    fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Marca el comando como script de PowerShell: cmdlets y variables `$` que
    /// hay que envolver antes de escribirlos en una shell que no sea esa.
    fn powershell(mut self) -> Self {
        self.shell = Some("powershell".to_string());
        self
    }

    /// Necesita administrador aunque su orden no lo delate
    /// (`windows_command_needs_admin` se queda con lo que sí se ve en ella).
    fn needs_admin(mut self) -> Self {
        self.admin = true;
        self
    }

    fn check(mut self, cmd: Option<&str>) -> Self {
        self.check_cmd = cmd.map(str::to_string);
        self
    }

    fn requires(mut self, cmd: Option<&str>) -> Self {
        self.requires_cmd = cmd.map(str::to_string);
        self
    }

    fn installed(mut self, installed: bool) -> Self {
        self.installed = Some(installed);
        self
    }
}

/// Contexto del sistema que necesita el catálogo para no ofrecer nada
/// imposible. Lo calcula quien atiende `install_list` e `install_run`, igual
/// en los dos, para que la acción que se ejecuta sea exactamente la que se
/// mostró.
#[derive(Debug, Clone, Default)]
pub struct InstallContext {
    /// El valor de `std::env::consts::OS`: `windows`, `linux` o `macos`.
    pub platform: String,
    pub pkg_manager: Option<String>,
    pub wsl: Option<WslContext>,
    pub has_snap: bool,
    /// Flatpak permite ofrecer aplicaciones que no existen en los repositorios
    /// de la distribución, como Bottles en Arch/CachyOS.
    pub has_flatpak: bool,
    /// `paru` o `yay` si alguno está instalado (solo Arch).
    pub aur_helper: Option<String>,
    pub projects_folder: String,
    /// Con qué pide permisos este Linux (root, sudo, doas, run0, pkexec).
    /// `None` deja el `sudo` que escribe el catálogo.
    pub privilege: Option<super::system_profile::Privilege>,
    /// Raíz de solo lectura (ostree, NixOS, `/usr` montado `ro`): el gestor
    /// del sistema no es la mejor vía para instalar.
    pub read_only: Option<ReadOnlySystem>,
    /// Homebrew en Linux: instala en el usuario, también con la raíz de
    /// solo lectura.
    pub has_brew: bool,
}

/// Disponible en los tres SO con la misma sintaxis: solo lee, no instala nada,
/// así que sirve para verificar el estado de Docker sin riesgo.
fn docker_check_action() -> InstallAction {
    InstallAction::new(
        "docker-check",
        "Verificar Docker (version + daemon)",
        "docker --version && docker info",
    )
    .short("Verificar versión y daemon")
    .verb("Verificar")
    .requires(Some("docker"))
    .group(DOCKER_GROUP)
}

/// Ver qué imágenes y contenedores hay: son justo los que la app convierte en
/// entornos del selector, así que sirve para entender qué va a aparecer ahí.
fn docker_list_action() -> InstallAction {
    InstallAction::new(
        "docker-list",
        "Ver imágenes y contenedores Docker",
        "docker image ls && docker ps -a",
    )
    .short("Ver imágenes y contenedores")
    .verb("Ver")
    .requires(Some("docker"))
    .group(DOCKER_GROUP)
}

/// Instalación de ADB en Windows desde la descarga oficial de Google.
///
/// Por qué no winget: el paquete `Google.PlatformTools` apunta a una URL que
/// Google reescribe con cada release SIN cambiar el número de versión, así que
/// el hash del manifiesto queda obsoleto y winget aborta con "el hash del
/// instalador no coincide" — y encima se niega a permitir saltárselo cuando se
/// ejecuta como administrador. La descarga directa desde el dominio oficial de
/// Google evita el problema y siempre trae la última versión.
///
/// IMPORTANTE: este script se escribe tal cual (`shell: powershell`, ver
/// `wrap_powershell_command`), así que no puede contener comillas DOBLES: se
/// envuelve entre comillas dobles al invocarlo desde cmd.exe.
#[rustfmt::skip]
static ADB_INSTALL_PS: Lazy<String> = Lazy::new(|| {
    [
        // adb.exe bloquea su propio archivo mientras el servidor está vivo.
        "Get-Process adb -ErrorAction SilentlyContinue | Stop-Process -Force",
        "$dest = Join-Path $env:LOCALAPPDATA 'Android'",
        // La carpeta de descargas de WTerminal (`entornos\descargas`) si está
        // activa; si no, el temporal de siempre.
        "$downloads = if ($env:WTERMINAL_DOWNLOADS) { $env:WTERMINAL_DOWNLOADS } else { $env:TEMP }",
        "New-Item -ItemType Directory -Force -Path $downloads | Out-Null",
        "$zip = Join-Path $downloads 'platform-tools-latest.zip'",
        "New-Item -ItemType Directory -Force -Path $dest | Out-Null",
        "Invoke-WebRequest -Uri 'https://dl.google.com/android/repository/platform-tools-latest-windows.zip' -OutFile $zip",
        "Expand-Archive -Path $zip -DestinationPath $dest -Force",
        "Remove-Item $zip -Force",
        "$tools = Join-Path $dest 'platform-tools'",
        // PATH persistente del USUARIO (no el de máquina): no requiere permisos
        // de administrador y basta para que adb funcione desde cualquier ruta.
        // Si el valor no existe todavía, GetEnvironmentVariable devuelve null y
        // concatenar dejaría un ';' inicial: por eso el if en vez de concatenar
        // directamente.
        "$userPath = [Environment]::GetEnvironmentVariable('Path','User')",
        "if (-not $userPath) { $userPath = '' }",
        "if (($userPath -split ';') -notcontains $tools) { $nuevo = if ($userPath) { $userPath.TrimEnd(';') + ';' + $tools } else { $tools }; [Environment]::SetEnvironmentVariable('Path', $nuevo, 'User') }",
        // ...y también en la sesión actual, para que quien lance esto desde una
        // pestaña de PowerShell pueda usar adb ahí mismo, sin abrir otra.
        "if (($env:Path -split ';') -notcontains $tools) { $env:Path = $env:Path.TrimEnd(';') + ';' + $tools }",
        "& (Join-Path $tools 'adb.exe') version",
        "Write-Host ('ADB instalado en ' + $tools + ' y añadido al PATH - abre una pestaña nueva para usar adb desde cualquier ruta') -ForegroundColor Green",
    ]
    .join("; ")
});

/// Desinstalación de ADB: solo deshace lo que instaló la acción de esta app —
/// la carpeta en `%LOCALAPPDATA%\Android\platform-tools` y su entrada en el
/// PATH del usuario. Una instalación de Android Studio no se toca.
#[rustfmt::skip]
static ADB_UNINSTALL_PS: Lazy<String> = Lazy::new(|| {
    [
        "Get-Process adb -ErrorAction SilentlyContinue | Stop-Process -Force",
        "$tools = Join-Path $env:LOCALAPPDATA 'Android\\platform-tools'",
        "if (Test-Path $tools) { Remove-Item -Recurse -Force $tools; Write-Host ('Eliminado ' + $tools) -ForegroundColor Green } else { Write-Host 'No hay una instalacion propia de platform-tools en LOCALAPPDATA.' -ForegroundColor Yellow }",
        "$userPath = [Environment]::GetEnvironmentVariable('Path','User')",
        "if ($userPath) { $limpio = ($userPath -split ';' | Where-Object { $_ -and $_ -ne $tools }) -join ';'; [Environment]::SetEnvironmentVariable('Path', $limpio, 'User') }",
    ]
    .join("; ")
});

/// Kotlin en Windows desde la release oficial de JetBrains en GitHub,
/// comprobando la suma SHA-256 que publica junto al zip.
///
/// Por qué no Chocolatey: su paquete `kotlinc` se quedó en la 1.5.20 (2021),
/// que no arranca con un JDK reciente («IllegalArgumentException: 27» al
/// leer la versión de Java). Va a `WTERMINAL_PROGRAMS\kotlin` (Programas de
/// la carpeta propia) o, sin ella, a `%LOCALAPPDATA%\Programs\kotlin`, y su
/// `bin` al PATH del usuario. Sin comillas dobles, como `ADB_INSTALL_PS`.
#[rustfmt::skip]
static KOTLIN_INSTALL_PS: Lazy<String> = Lazy::new(|| {
    [
        "$ErrorActionPreference = 'Stop'",
        "[System.Net.ServicePointManager]::SecurityProtocol = [System.Net.ServicePointManager]::SecurityProtocol -bor 3072",
        "$release = Invoke-RestMethod -Uri 'https://api.github.com/repos/JetBrains/kotlin/releases/latest' -Headers @{ 'User-Agent' = 'WTerminal' }",
        "$asset = $release.assets | Where-Object { $_.name -match '^kotlin-compiler-[0-9.]+\\.zip$' } | Select-Object -First 1",
        "if (-not $asset) { throw ('La version ' + $release.tag_name + ' de JetBrains/kotlin no trae kotlin-compiler-*.zip') }",
        "$sumAsset = $release.assets | Where-Object { $_.name -eq ($asset.name + '.sha256') } | Select-Object -First 1",
        "if (-not $sumAsset) { throw ('La version ' + $release.tag_name + ' no publica la suma SHA-256 del compilador') }",
        "$base = if ($env:WTERMINAL_PROGRAMS) { $env:WTERMINAL_PROGRAMS } else { Join-Path $env:LOCALAPPDATA 'Programs' }",
        "$dest = Join-Path $base 'kotlin'",
        "$downloads = if ($env:WTERMINAL_DOWNLOADS) { $env:WTERMINAL_DOWNLOADS } else { $env:TEMP }",
        "New-Item -ItemType Directory -Force -Path $downloads | Out-Null",
        "$zip = Join-Path $downloads $asset.name",
        "Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $zip -UseBasicParsing",
        // GitHub sirve el .sha256 como binario: PowerShell lo devuelve en bytes.
        "$raw = (Invoke-WebRequest -Uri $sumAsset.browser_download_url -UseBasicParsing).Content",
        "if ($raw -is [byte[]]) { $raw = [System.Text.Encoding]::ASCII.GetString($raw) }",
        "$expected = ($raw.Trim() -split '\\s+')[0].ToLowerInvariant()",
        "$actual = (Get-FileHash -Algorithm SHA256 -Path $zip).Hash.ToLowerInvariant()",
        "if ($actual -ne $expected) { Remove-Item $zip -Force; throw ('La suma SHA-256 de ' + $asset.name + ' no coincide: se ha borrado la descarga') }",
        "if (Test-Path $dest) { Remove-Item -Recurse -Force $dest }",
        "Expand-Archive -Path $zip -DestinationPath $dest -Force",
        "Remove-Item $zip -Force",
        "$bin = Join-Path $dest 'kotlinc\\bin'",
        "$userPath = [Environment]::GetEnvironmentVariable('Path','User')",
        "if (-not $userPath) { $userPath = '' }",
        "if (($userPath -split ';') -notcontains $bin) { $nuevo = if ($userPath) { $userPath.TrimEnd(';') + ';' + $bin } else { $bin }; [Environment]::SetEnvironmentVariable('Path', $nuevo, 'User') }",
        "if (($env:Path -split ';') -notcontains $bin) { $env:Path = $bin + ';' + $env:Path }",
        "& (Join-Path $bin 'kotlinc.bat') -version",
        // Con un Java 8 delante (el que deja Chocolatey como dependencia de
        // Maven o Ant), kotlinc funciona pero avisa con «error:» y sale con 1,
        // y la acción salía en rojo con Kotlin bien instalado (20-12). Se
        // avisa de instalar un JDK nuevo; otro fallo sí lo es.
        "$kotlinRc = $LASTEXITCODE",
        "if ($kotlinRc -ne 0) { $javaText = (cmd /c 'java -version 2>&1') -join ' '; if ($javaText -match 'version .1\\.[0-8]\\.') { Write-Host ('Aviso: el Java del PATH es el 8 (' + (Get-Command java).Source + '). Kotlin 2.5 ya exige JDK 17 o superior: instala Java (JDK) 21 desde Lenguajes y abre una pestana nueva.') -ForegroundColor Yellow; $global:LASTEXITCODE = 0 } else { throw ('kotlinc -version fallo con el codigo ' + $kotlinRc) } }",
        // El paquete viejo de Chocolatey sigue antes en el PATH de máquina y
        // taparía a este: se avisa, no se borra por su cuenta.
        "$viejo = Get-Command kotlinc.exe -ErrorAction SilentlyContinue",
        "if ($viejo -and $viejo.Source -like '*chocolatey*') { Write-Host ('Aviso: ' + $viejo.Source + ' (kotlinc 1.5 de Chocolatey) va antes en el PATH. Quitalo con: choco uninstall kotlinc -y') -ForegroundColor Yellow }",
        "Write-Host ('Kotlin ' + $release.tag_name + ' instalado en ' + $dest + ' y añadido al PATH - abre una pestaña nueva para usar kotlinc') -ForegroundColor Green",
    ]
    .join("; ")
});

/// Desinstalación de Kotlin: solo lo que instaló `KOTLIN_INSTALL_PS`.
#[rustfmt::skip]
static KOTLIN_UNINSTALL_PS: Lazy<String> = Lazy::new(|| {
    [
        "$base = if ($env:WTERMINAL_PROGRAMS) { $env:WTERMINAL_PROGRAMS } else { Join-Path $env:LOCALAPPDATA 'Programs' }",
        "$dest = Join-Path $base 'kotlin'",
        "$bin = Join-Path $dest 'kotlinc\\bin'",
        "if (Test-Path $dest) { Remove-Item -Recurse -Force $dest; Write-Host ('Eliminado ' + $dest) -ForegroundColor Green } else { Write-Host 'No hay una instalacion propia de Kotlin.' -ForegroundColor Yellow }",
        "$userPath = [Environment]::GetEnvironmentVariable('Path','User')",
        "if ($userPath) { $limpio = ($userPath -split ';' | Where-Object { $_ -and $_ -ne $bin }) -join ';'; [Environment]::SetEnvironmentVariable('Path', $limpio, 'User') }",
    ]
    .join("; ")
});

fn windows_kotlin_actions() -> Vec<InstallAction> {
    in_subgroup(
        LANGUAGES_GROUP,
        "Kotlin",
        vec![
            InstallAction::new(
                "kotlin-install",
                "Instalar Kotlin (descarga oficial de JetBrains)",
                KOTLIN_INSTALL_PS.clone(),
            )
            .short("Instalar (descarga oficial de JetBrains)")
            .powershell()
            .hint(
                "Descarga la última versión del compilador desde las releases de JetBrains en \
                 GitHub y comprueba su SHA-256. Necesita un JDK. No usa el paquete de Chocolatey: \
                 se quedó en Kotlin 1.5.20, que no arranca con un JDK reciente.",
            )
            .check(Some("kotlinc")),
            InstallAction::new(
                "kotlin-update",
                "Actualizar Kotlin a la última versión",
                KOTLIN_INSTALL_PS.clone(),
            )
            .short("Actualizar a la última versión")
            .powershell()
            .verb("Actualizar")
            .requires(Some("kotlinc")),
            InstallAction::new(
                "kotlin-version",
                "Ver versión de Kotlin",
                "kotlinc -version",
            )
            .short("Ver versión instalada")
            .verb("Versión")
            .requires(Some("kotlinc")),
            InstallAction::new(
                "kotlin-uninstall",
                "Desinstalar Kotlin",
                KOTLIN_UNINSTALL_PS.clone(),
            )
            .short("Desinstalar del sistema")
            .powershell()
            .verb("Desinstalar")
            .requires(Some("kotlinc"))
            .hint("Borra la carpeta que instaló esta app y limpia su entrada del PATH de usuario."),
        ],
    )
}

/// El compilador de AutoHotkey, bajo el mismo plegable que AutoHotkey v2:
/// su instalador ya no lo incluye y solo lo descarga si se pide.
fn windows_ahk2exe_actions() -> Vec<InstallAction> {
    in_subgroup(
        LANGUAGES_GROUP,
        "AutoHotkey v2",
        vec![
            InstallAction::new(
                "ahk2exe-install",
                "Instalar Ahk2Exe (compilador de AutoHotkey)",
                AHK2EXE_INSTALL,
            )
            .short("Instalar el compilador Ahk2Exe")
            .subgroup_item("Ahk2Exe")
            .powershell()
            .hint(
                "Convierte scripts .ahk en .exe. AutoHotkey v2 no lo incluye: se descarga con \
                 el propio instalador de AutoHotkey desde sus releases de GitHub. En una \
                 instalación para todo el equipo pide permisos de administrador.",
            )
            .check(Some(AHK2EXE_DETECT))
            .requires(Some(AUTOHOTKEY_DETECT)),
            InstallAction::new("ahk2exe-version", "Ver versión de Ahk2Exe", AHK2EXE_VERSION)
                .short("Ver versión del compilador")
                .subgroup_item("Ahk2Exe")
                .powershell()
                .verb("Versión")
                .requires(Some(AHK2EXE_DETECT)),
            InstallAction::new(
                "ahk2exe-uninstall",
                "Desinstalar Ahk2Exe",
                AHK2EXE_UNINSTALL,
            )
            .short("Desinstalar el compilador")
            .subgroup_item("Ahk2Exe")
            .powershell()
            .verb("Desinstalar")
            .requires(Some(AHK2EXE_DETECT))
            .hint("Borra la carpeta Compiler de AutoHotkey; el intérprete sigue instalado."),
        ],
    )
}

/// `true` si el texto conserva un parámetro sin sustituir (`{source}`).
fn tiene_hueco(texto: &str) -> bool {
    let bytes = texto.as_bytes();
    bytes.iter().enumerate().any(|(inicio, byte)| {
        *byte == b'{'
            && bytes[inicio + 1..]
                .iter()
                .position(|b| *b == b'}')
                .is_some_and(|largo| {
                    largo > 0
                        && bytes[inicio + 1..inicio + 1 + largo]
                            .iter()
                            .all(|b| b.is_ascii_alphanumeric() || *b == b'_')
                })
    })
}

/// Identificador estable a partir de un nombre libre (el de una distro WSL).
/// Solo minúsculas, dígitos y guiones, sin guiones sueltos en los extremos.
pub(crate) fn safe_id(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            out.extend(ch.to_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

/// Entrecomillado literal de PowerShell: dentro de comillas simples nada se
/// interpola y la propia comilla se escribe duplicada.
fn ps_single(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

/// Entrecomillado literal POSIX: se cierra la comilla, se escapa la comilla
/// suelta y se vuelve a abrir.
fn sh_single(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

// ---- Herramientas de Windows (winget) ----

/// `cmd` es el ejecutable que decide si la herramienta está presente; `verify`
/// es el comando que muestra la versión instalada.
///
/// `no_detect` es para aplicaciones de escritorio que no dejan ningún
/// ejecutable en el PATH (ImageGlass, VLC, SumatraPDF...). Ahí no se puede
/// saber si están instaladas mirando el PATH. La sonda usa el inventario de
/// WinGet por identificador y no vuelve a ofrecer «Instalar» si ya figuran.
struct WindowsTool {
    /// Se conserva tal cual porque `command_not_found` apunta a él para
    /// sugerir la instalación cuando la shell responde "comando no encontrado".
    install_id: &'static str,
    label_key: Option<&'static str>,
    label: &'static str,
    cmd: &'static str,
    pkg: &'static str,
    /// Sonda alternativa para aplicaciones que instalan el ejecutable fuera
    /// del PATH (QEMU y VirtualBox).
    detect: Option<&'static str>,
    verify: Option<&'static str>,
    /// Paquete de Chocolatey que se intenta solo si WinGet no puede instalar
    /// el paquete primario. Se usa para PostgreSQL porque algunas fuentes de
    /// Windows publican el ID versionado con retraso o no lo tienen todavía.
    choco_fallback: Option<&'static str>,
    group: &'static str,
    hint: Option<&'static str>,
    no_detect: bool,
}

const fn win(
    install_id: &'static str,
    label: &'static str,
    cmd: &'static str,
    pkg: &'static str,
    verify: Option<&'static str>,
    group: &'static str,
) -> WindowsTool {
    WindowsTool {
        install_id,
        label_key: None,
        label,
        cmd,
        pkg,
        detect: None,
        verify,
        choco_fallback: None,
        group,
        hint: None,
        no_detect: false,
    }
}

// Estas son órdenes de ejecución, no sondas del filtro: no llevan el prefijo
// interno `powershell:` porque la acción ya está marcada como PowerShell.
/// Carpetas que un programa dejó registradas en «Aplicaciones instaladas»
/// (claves `Uninstall` de HKLM, WOW6432Node y HKCU) según su `DisplayName`.
/// Con `winget --location` o un instalador al que se le cambió la carpeta,
/// el programa no está en `Program Files` ni en el PATH y esta es la única
/// pista fiable de dónde está. Las claves se leen una vez por proceso
/// (`$global:wtUninstallEntries`): en el proceso único de sondas las comparten
/// todas.
macro_rules! registered_install_dirs {
    ($pattern:literal) => {
        concat!(
            "@(& { if (-not $global:wtUninstallEntries) { $global:wtUninstallEntries = @(Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*', 'HKLM:\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*', 'HKCU:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*' -ErrorAction SilentlyContinue) }; $global:wtUninstallEntries } | Where-Object { $_.DisplayName -like '",
            $pattern,
            "' } | ForEach-Object { if ($_.InstallLocation) { $_.InstallLocation.Trim('\"') } elseif ($_.DisplayIcon) { Split-Path (($_.DisplayIcon -split ',')[0].Trim('\"')) } } | Where-Object { $_ })"
        )
    };
}

/// Raíces posibles de MSYS2: las de siempre, la de la carpeta propia
/// (`centralized_install` la deja en `<WTERMINAL_PROGRAMS>\MSYS2.MSYS2`) y la
/// que registró su instalador. 28-11, VM nueva: MSYS2 respetó la carpeta
/// propia y la acción decía «se instaló, pero no se encontró su raíz».
macro_rules! msys2_roots {
    () => {
        concat!(
            "$roots = @(@('C:\\msys64', (Join-Path $env:ProgramFiles 'MSYS2'), (Join-Path $env:LOCALAPPDATA 'msys64'), $(if ($env:WTERMINAL_PROGRAMS) { Join-Path $env:WTERMINAL_PROGRAMS 'MSYS2.MSYS2' })) + ",
            registered_install_dirs!("MSYS2*"),
            ") | Where-Object { $_ };"
        )
    };
}

/// `pacman -Syu` de MSYS2 en dos pasadas: si la primera actualiza el núcleo,
/// MSYS2 cierra todos sus procesos (también esta bash) y sale con error; la
/// segunda termina la actualización. Sin ella, la primera instalación de
/// OCaml fallaba siempre en un MSYS2 recién instalado (28-11).
const MSYS2_CORE_UPDATE: &str = "& $bash -lc 'pacman -Syu --noconfirm'; ";
const MSYS2_ROOTS: &str = msys2_roots!();

/// El SDK de .NET, no solo `dotnet.exe`: otros programas instalan los runtimes
/// (8, 9 y 10 en la VM nueva, 28-11) y el SDK se daba por instalado sin estar;
/// nunca se ofrecía y `dotnet tool install` (dotnet-ef, CSharpier, NSwag,
/// Paket…) fallaba con «No .NET SDKs were found». Y un SDK 10 o posterior: las
/// herramientas del catálogo (dotnet-ef 11, CSharpier 1.4, Paket 12, ASP.NET
/// Code Generator 10) solo se publican para net10.0, y con el SDK 8 fallaban
/// con «DotnetToolSettings.xml no se encontró en el paquete» (29-11). Con solo
/// el 8, la acción se ofrece para instalar el 10 a su lado.
const DOTNET_SDK_DETECT: &str = "powershell:$d = (Get-Command dotnet.exe -ErrorAction SilentlyContinue).Source; if (-not $d) { $d = Join-Path $env:ProgramFiles 'dotnet\\dotnet.exe' }; if ((Test-Path $d) -and @((& $d --list-sdks 2>$null) | Where-Object { $_ -match '^(\\d+)\\.' -and [int]$Matches[1] -ge 10 }).Count) { exit 0 } else { exit 1 }";

const QEMU_VERSION: &str = concat!("$qemu = Get-Command qemu-system-x86_64.exe -ErrorAction SilentlyContinue; if ($qemu) { & $qemu.Source --version } else { $path = @(@($env:ProgramFiles, ${env:ProgramFiles(x86)}) | ForEach-Object { Join-Path $_ 'qemu' }) + ", registered_install_dirs!("QEMU*"), " | ForEach-Object { Join-Path $_ 'qemu-system-x86_64.exe' } | Where-Object { Test-Path $_ } | Select-Object -First 1; if ($path) { & $path --version } else { throw 'QEMU no está instalado.' } }");
const VIRTUALBOX_VERSION: &str = concat!("$vbox = Get-Command VBoxManage.exe -ErrorAction SilentlyContinue; if ($vbox) { & $vbox.Source --version } else { $path = @(@($env:ProgramFiles, ${env:ProgramFiles(x86)}) | ForEach-Object { Join-Path $_ 'Oracle\\VirtualBox' }) + ", registered_install_dirs!("Oracle VirtualBox*"), " | ForEach-Object { Join-Path $_ 'VBoxManage.exe' } | Where-Object { Test-Path $_ } | Select-Object -First 1; if ($path) { & $path --version } else { throw 'VirtualBox no está instalado.' } }");
// AutoHotkey se instala con ejecutables que no siempre quedan en PATH. La
// sonda cubre la instalación normal de v2, instalaciones por usuario y v1/v2,
// pero no da por instalado cualquier archivo llamado "ahk".
const AUTOHOTKEY_DETECT: &str = concat!("powershell:$paths = @((Join-Path $env:ProgramFiles 'AutoHotkey\\AutoHotkey64.exe'), (Join-Path $env:ProgramFiles 'AutoHotkey\\v2\\AutoHotkey64.exe'), (Join-Path $env:ProgramFiles 'AutoHotkey\\v2\\AutoHotkey.exe'), (Join-Path $env:LOCALAPPDATA 'Programs\\AutoHotkey\\AutoHotkey64.exe'), (Join-Path $env:LOCALAPPDATA 'Programs\\AutoHotkey\\v2\\AutoHotkey64.exe'), (Join-Path ${env:ProgramFiles(x86)} 'AutoHotkey\\AutoHotkey.exe'), (Join-Path ${env:ProgramFiles(x86)} 'AutoHotkey\\v2\\AutoHotkey.exe')) + ", registered_install_dirs!("AutoHotkey*"), " | ForEach-Object { if ($_ -like '*.exe') { $_ } else { Join-Path $_ 'v2\\AutoHotkey64.exe'; Join-Path $_ 'AutoHotkey64.exe' } }; if ((Get-Command AutoHotkey64.exe -ErrorAction SilentlyContinue) -or (Get-Command AutoHotkey.exe -ErrorAction SilentlyContinue) -or ($paths | Where-Object { Test-Path $_ })) { exit 0 } else { exit 1 }");
const AUTOHOTKEY_VERSION: &str = concat!("$command = Get-Command AutoHotkey64.exe -ErrorAction SilentlyContinue; if (-not $command) { $command = Get-Command AutoHotkey.exe -ErrorAction SilentlyContinue }; if ($command) { (Get-Item $command.Source).VersionInfo.ProductVersion } else { $paths = @((Join-Path $env:ProgramFiles 'AutoHotkey\\AutoHotkey64.exe'), (Join-Path $env:ProgramFiles 'AutoHotkey\\v2\\AutoHotkey64.exe'), (Join-Path $env:ProgramFiles 'AutoHotkey\\v2\\AutoHotkey.exe'), (Join-Path $env:LOCALAPPDATA 'Programs\\AutoHotkey\\AutoHotkey64.exe'), (Join-Path $env:LOCALAPPDATA 'Programs\\AutoHotkey\\v2\\AutoHotkey64.exe'), (Join-Path ${env:ProgramFiles(x86)} 'AutoHotkey\\AutoHotkey.exe'), (Join-Path ${env:ProgramFiles(x86)} 'AutoHotkey\\v2\\AutoHotkey.exe')) + ", registered_install_dirs!("AutoHotkey*"), " | ForEach-Object { if ($_ -like '*.exe') { $_ } else { Join-Path $_ 'v2\\AutoHotkey64.exe'; Join-Path $_ 'AutoHotkey64.exe' } }; $path = $paths | Where-Object { Test-Path $_ } | Select-Object -First 1; if ($path) { (Get-Item $path).VersionInfo.ProductVersion } else { throw 'AutoHotkey no está instalado.' } }");
// AutoHotkey v2 ya no trae el compilador: su instalación deja
// `UX\install-ahk2exe.ahk`, que el Dash usa para descargar Ahk2Exe de
// GitHub (AutoHotkey/Ahk2Exe) a `Compiler\`. Se usa ese mismo script con un
// argumento para que no pregunte; en una instalación para todo el equipo
// escribe en su carpeta y necesita permisos de administrador.
macro_rules! ahk_install_dir {
    () => {
        "$ahkDir = @('HKCU:\\SOFTWARE\\AutoHotkey', 'HKLM:\\SOFTWARE\\AutoHotkey') | ForEach-Object { $key = Get-ItemProperty $_ -ErrorAction SilentlyContinue; if ($key.InstallDir) { [pscustomobject]@{ Dir = $key.InstallDir; Machine = $_ -like 'HKLM*' } } } | Where-Object { Test-Path (Join-Path $_.Dir 'UX\\install-ahk2exe.ahk') } | Select-Object -First 1; "
    };
}
const AHK2EXE_DETECT: &str = concat!("powershell:", ahk_install_dir!(), "if ($ahkDir -and (Test-Path (Join-Path $ahkDir.Dir 'Compiler\\Ahk2Exe.exe'))) { exit 0 } else { exit 1 }");
const AHK2EXE_INSTALL: &str = concat!("$ErrorActionPreference = 'Stop'; ", ahk_install_dir!(), "if (-not $ahkDir) { throw 'AutoHotkey v2 no está instalado: instálalo antes que su compilador.' }; $ux = Join-Path $ahkDir.Dir 'UX\\AutoHotkeyUX.exe'; $script = Join-Path $ahkDir.Dir 'UX\\install-ahk2exe.ahk'; $compiler = Join-Path $ahkDir.Dir 'Compiler\\Ahk2Exe.exe'; $admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator); $start = @{ FilePath = $ux; ArgumentList = @(('\"' + $script + '\"'), '/Y'); PassThru = $true }; if ($ahkDir.Machine -and -not $admin) { $start.Verb = 'RunAs' }; Write-Host 'Descargando Ahk2Exe con el instalador de AutoHotkey...'; $process = Start-Process @start; if (-not $process.WaitForExit(300000)) { throw 'El instalador de Ahk2Exe no terminó en 5 minutos.' }; if (-not (Test-Path $compiler)) { throw 'El instalador de AutoHotkey terminó sin dejar Compiler\\Ahk2Exe.exe.' }; Start-Sleep -Seconds 2; Get-Process Ahk2Exe -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $compiler } | Stop-Process -Force; Write-Host ('Ahk2Exe ' + (Get-Item $compiler).VersionInfo.FileVersion + ' instalado en ' + (Split-Path $compiler))");
const AHK2EXE_VERSION: &str = concat!(ahk_install_dir!(), "$compiler = if ($ahkDir) { Join-Path $ahkDir.Dir 'Compiler\\Ahk2Exe.exe' }; if ($compiler -and (Test-Path $compiler)) { (Get-Item $compiler).VersionInfo.FileVersion } else { throw 'Ahk2Exe no está instalado.' }");
const AHK2EXE_UNINSTALL: &str = concat!("$ErrorActionPreference = 'Stop'; ", ahk_install_dir!(), "$folder = if ($ahkDir) { Join-Path $ahkDir.Dir 'Compiler' }; if (-not $folder -or -not (Test-Path $folder)) { Write-Host 'Ahk2Exe no está instalado.'; exit 0 }; Get-Process Ahk2Exe -ErrorAction SilentlyContinue | Where-Object { $_.Path -like ($folder + '\\*') } | Stop-Process -Force; $admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator); if ($ahkDir.Machine -and -not $admin) { $process = Start-Process -FilePath powershell.exe -Verb RunAs -Wait -PassThru -ArgumentList @('-NoProfile', '-Command', ('Remove-Item -LiteralPath ''' + $folder + ''' -Recurse -Force')); if ($process.ExitCode -ne 0) { throw 'No se pudo borrar la carpeta del compilador.' } } else { Remove-Item -LiteralPath $folder -Recurse -Force }; if (Test-Path $folder) { throw 'La carpeta del compilador sigue ahí.' }; Write-Host 'Ahk2Exe desinstalado; AutoHotkey v2 sigue instalado.'");
const MSYS2_DETECT: &str = concat!("powershell:", msys2_roots!(), " $bins = $roots | ForEach-Object { Join-Path $_ 'ucrt64\\bin' }; if ($bins | Where-Object { (Test-Path (Join-Path $_ 'gcc.exe')) -and (Test-Path (Join-Path $_ 'gfortran.exe')) -and (Test-Path (Join-Path $_ 'gdb.exe')) }) { exit 0 } else { exit 1 }");
const MSYS2_PACKAGES: &str =
    "mingw-w64-ucrt-x86_64-gcc mingw-w64-ucrt-x86_64-gcc-fortran mingw-w64-ucrt-x86_64-gdb";
const MSYS2_OCAML_PACKAGE: &str = "mingw-w64-ucrt-x86_64-ocaml";
const MSYS2_OCAML_DETECT: &str = concat!("powershell:", msys2_roots!(), " $bins = $roots | ForEach-Object { Join-Path $_ 'ucrt64\\bin' }; if ($bins | Where-Object { Test-Path (Join-Path $_ 'ocaml.exe') }) { exit 0 } else { exit 1 }");
const GHCUP_TOOLCHAIN_DETECT: &str = "powershell:$paths = @((Join-Path $env:USERPROFILE '.ghcup\\bin\\ghci.exe'), 'C:\\ghcup\\bin\\ghci.exe', $(if ($env:WTERMINAL_PROGRAMS) { Join-Path $env:WTERMINAL_PROGRAMS 'Haskell.GHCup\\ghcup\\bin\\ghci.exe' })); if ((Get-Command ghci.exe -ErrorAction SilentlyContinue) -or ($paths | Where-Object { Test-Path $_ })) { exit 0 } else { exit 1 }";
const GHCUP_MANAGER_DETECT: &str = "powershell:$paths = @((Join-Path $env:USERPROFILE '.ghcup\\bin\\ghcup.exe'), 'C:\\ghcup\\bin\\ghcup.exe', $(if ($env:WTERMINAL_PROGRAMS) { Join-Path $env:WTERMINAL_PROGRAMS 'Haskell.GHCup\\ghcup\\bin\\ghcup.exe' })); if ((Get-Command ghcup.exe -ErrorAction SilentlyContinue) -or ($paths | Where-Object { Test-Path $_ })) { exit 0 } else { exit 1 }";
/// Tras `cabal install` en Windows: su carpeta de programas al PATH del
/// usuario. GHCup fija `CABAL_DIR=C:\cabal` y cabal deja hlint, ormolu y
/// fourmolu en `C:\cabal\bin`, que nadie añadía: se instalaban y la detección
/// los veía, pero escribirlos en una terminal decía «no se reconoce» (29-11).
/// Va por cmd: PowerShell entre comillas dobles y sin comillas dobles ni `%`
/// dentro. Sin `cabal path` (anterior a 3.12), `CABAL_DIR\bin`.
const CABAL_INSTALLDIR_ON_PATH: &str = " && powershell -NoProfile -ExecutionPolicy Bypass -Command \"$d = (cabal path --installdir 2>$null | Select-Object -First 1); if (-not $d -and $env:CABAL_DIR) { $d = Join-Path $env:CABAL_DIR 'bin' }; if ($d) { $d = $d.Trim(); $p = [Environment]::GetEnvironmentVariable('Path', 'User'); if (-not (($p -split ';') -contains $d)) { [Environment]::SetEnvironmentVariable('Path', (($p.TrimEnd(';') + ';' + $d).Trim(';')), 'User'); Write-Host ('Carpeta de programas de cabal en el PATH del usuario (abre una pestaña nueva para usarla): ' + $d) } }\"";

/// ` && powershell …` que añade al PATH del usuario la carpeta que imprime
/// `probe` (con `/` pasadas a `\`), si aún no está. Va por cmd, como
/// [`CABAL_INSTALLDIR_ON_PATH`]: sin comillas dobles ni `%` en `probe`.
fn user_path_append(probe: &str, sub: &str, label: &str) -> String {
    let join = if sub.is_empty() {
        String::new()
    } else {
        format!("; $d = Join-Path $d '{sub}'")
    };
    format!(
        " && powershell -NoProfile -ExecutionPolicy Bypass -Command \"$d = ({probe} 2>$null | Select-Object -First 1); if ($d) {{ $d = $d.Trim() -replace '/', '\\'{join}; $p = [Environment]::GetEnvironmentVariable('Path', 'User'); if (-not (($p -split ';') -contains $d)) {{ [Environment]::SetEnvironmentVariable('Path', (($p.TrimEnd(';') + ';' + $d).Trim(';')), 'User'); Write-Host ('{label} en el PATH del usuario: ' + $d) }} }}\""
    )
}

/// 20-12, instalación real: el Lua de WinGet (DEVCOM) trae `luarocks.exe`
/// autónomo, que se toma a sí mismo por el intérprete. Al crear los lanzadores
/// (`busted.bat`, `luacheck.bat`) llamaba a `luarocks.exe -e …` («unknown
/// option '-e'») y se quedaban sin `.bat`: instalados, pero no se podían
/// ejecutar. Solo se cambia si el intérprete es luarocks.
const LUAROCKS_INTERPRETER_FIX: &str = "powershell -NoProfile -ExecutionPolicy Bypass -Command \"if ((luarocks config lua_interpreter 2>$null) -match 'luarocks') { luarocks config --scope user lua_interpreter lua.exe | Out-Null; Write-Host 'LuaRocks usaba luarocks.exe como intérprete de Lua: ahora usa lua.exe.' }\" && ";

/// HLS instalado por GHCup: el wrapper elige el servidor de la versión de GHC
/// del proyecto entre los que deja GHCup en su carpeta `bin`.
/// Quitar HLS instalado con GHCup: cada versión instalada, con `ghcup rm hls`
/// (en la salida en bruto de `ghcup list`, la versión es la palabra con forma
/// de número de versión).
const GHCUP_HLS_REMOVE: &str = "$wtGhcup = @((Join-Path $env:USERPROFILE '.ghcup\\bin\\ghcup.exe'), 'C:\\ghcup\\bin\\ghcup.exe', $(if ($env:WTERMINAL_PROGRAMS) { Join-Path $env:WTERMINAL_PROGRAMS 'Haskell.GHCup\\ghcup\\bin\\ghcup.exe' })) | Where-Object { Test-Path $_ } | Select-Object -First 1; if (-not $wtGhcup) { $wtGhcup = (Get-Command ghcup.exe -ErrorAction SilentlyContinue).Source }; if (-not $wtGhcup) { throw 'GHCup no está instalado: HLS se instaló por otra vía y no se toca.' }; $wtVersions = @(& $wtGhcup list -t hls -c installed -r | ForEach-Object { @(\"$_\" -split '\\s+') | Where-Object { $_ -match '^\\d+(\\.\\d+)+$' } | Select-Object -First 1 } | Where-Object { $_ }); if ($wtVersions.Count -eq 0) { throw 'GHCup no tiene ninguna versión de HLS instalada.' }; foreach ($wtVersion in $wtVersions) { & $wtGhcup rm hls $wtVersion; if ($LASTEXITCODE -ne 0) { throw ('GHCup no pudo quitar HLS ' + $wtVersion) } }";

const GHCUP_HLS_DETECT: &str ="powershell:$paths = @((Join-Path $env:USERPROFILE '.ghcup\\bin\\haskell-language-server-wrapper.exe'), 'C:\\ghcup\\bin\\haskell-language-server-wrapper.exe', $(if ($env:WTERMINAL_PROGRAMS) { Join-Path $env:WTERMINAL_PROGRAMS 'Haskell.GHCup\\ghcup\\bin\\haskell-language-server-wrapper.exe' })); if ((Get-Command haskell-language-server-wrapper.exe -ErrorAction SilentlyContinue) -or ($paths | Where-Object { Test-Path $_ })) { exit 0 } else { exit 1 }";
const ERLANG_WINGET_ID: &str = "Erlang.ErlangOTP";
// El instalador de Clink no siempre añade su carpeta al PATH: se busca en las
// rutas de instalación habituales (las mismas que usa la inicialización de cmd).
const CLINK_DETECT: &str = concat!("powershell:$paths = @((Join-Path ${env:ProgramFiles(x86)} 'clink\\clink.bat'), (Join-Path $env:ProgramFiles 'clink\\clink.bat'), (Join-Path $env:LOCALAPPDATA 'clink\\clink.bat'), (Join-Path $env:LOCALAPPDATA 'Programs\\clink\\clink.bat')) + ", registered_install_dirs!("Clink*"), " | ForEach-Object { if ($_ -like '*.bat') { $_ } else { Join-Path $_ 'clink.bat' } }; if ((Get-Command clink -ErrorAction SilentlyContinue) -or ($paths | Where-Object { Test-Path $_ })) { exit 0 } else { exit 1 }");
const CLINK_VERSION: &str = concat!("$paths = @((Join-Path ${env:ProgramFiles(x86)} 'clink\\clink.bat'), (Join-Path $env:ProgramFiles 'clink\\clink.bat'), (Join-Path $env:LOCALAPPDATA 'clink\\clink.bat'), (Join-Path $env:LOCALAPPDATA 'Programs\\clink\\clink.bat')) + ", registered_install_dirs!("Clink*"), " | ForEach-Object { if ($_ -like '*.bat') { $_ } else { Join-Path $_ 'clink.bat' } }; $clink = Get-Command clink -ErrorAction SilentlyContinue; if ($clink) { & $clink.Source --version } else { $path = $paths | Where-Object { Test-Path $_ } | Select-Object -First 1; if ($path) { & $path --version } else { throw 'Clink no está instalado.' } }");
// Windows PowerShell 5.1 trae PSReadLine 2.0, sin predicciones. La versión
// actual se instala para el usuario en Windows PowerShell aunque la acción se
// lance desde una pestaña de PowerShell 7 (que ya la incluye y tiene su
// propia carpeta de módulos).
const PSREADLINE_INSTALL_BLOCK: &str = "[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12; Install-PackageProvider -Name NuGet -MinimumVersion 2.8.5.201 -Scope CurrentUser -Force | Out-Null; Install-Module PSReadLine -Scope CurrentUser -Force -SkipPublisherCheck -AllowClobber; Write-Host ('PSReadLine ' + (Get-Module -ListAvailable PSReadLine | Sort-Object Version -Descending | Select-Object -First 1).Version)";
/// Quitar la PSReadLine que instaló `PSREADLINE_INSTALL_BLOCK` (PowerShellGet
/// solo desinstala lo que instaló él: la de Windows no la toca).
const PSREADLINE_UNINSTALL_BLOCK: &str = "$wtMine = @(Get-InstalledModule PSReadLine -AllVersions -ErrorAction SilentlyContinue); if ($wtMine.Count -eq 0) { Write-Host 'No hay una PSReadLine instalada para tu usuario: la que queda es la de Windows y no se quita.' -ForegroundColor Yellow; exit 0 }; try { Uninstall-Module PSReadLine -AllVersions -Force -ErrorAction Stop; Write-Host ('PSReadLine quitada; queda la de Windows: ' + (Get-Module -ListAvailable PSReadLine | Sort-Object Version -Descending | Select-Object -First 1).Version) -ForegroundColor Green } catch { Write-Host ('No se pudo quitar: ' + $_.Exception.Message + ' Cierra las pestañas de Windows PowerShell (la tienen cargada) y vuelve a pulsar.') -ForegroundColor Red; exit 1 }";
const PSREADLINE_DETECT: &str = "powershell:$m = Get-Module -ListAvailable PSReadLine | Sort-Object Version -Descending | Select-Object -First 1; if ($m -and $m.Version -ge [version]'2.2.0') { exit 0 } else { exit 1 }";
const OLLAMA_HINT: &str = "Ejecuta modelos de IA en tu equipo, sin conexión y sin cuenta. Descarga modelos desde «Modelos locales (Ollama)»; para cualquier otro (incluidas las variantes de la comunidad), escribe `ollama pull <nombre>` en una pestaña. Cada modelo descargado aparece en el selector de pestañas como un chat.";
const CLAUDE_CODE_HINT: &str = "CLI oficial de Anthropic. Se abre como una pestaña más; inicia sesión con tu cuenta de Claude (Pro o Max) o usa una clave de API de Anthropic. No tiene nivel gratuito.";
const OPENSSH_CLIENT_CAPABILITY: &str = "windowscapability:OpenSSH.Client~~~~0.0.1.0|ssh";
/// La capacidad de Windows y nada más: un `ssh` de otro origen en el PATH
/// (WinGet, Git) no cuenta. Es lo único que «Desinstalar» puede quitar.
const OPENSSH_CLIENT_CAPABILITY_ONLY: &str = "windowscapability:OpenSSH.Client~~~~0.0.1.0";
/// 21-12: en Ubuntu, `apt install -y default-mysql-client` quitó sin preguntar
/// el mariadb-client que acababa de instalarse (los paquetes se excluyen).
const MYSQL_MARIADB_HINT: &str = "Los clientes de MySQL y de MariaDB pueden excluirse entre sí: en Debian y Ubuntu, instalar uno quita el otro. El de MariaDB también responde a mysql y sirve para los dos servidores.";

const ZSH_PLUGIN_HINT: &str = "WTerminal lo carga en sus pestañas de zsh si está instalado y la opción «Sugerencias y colores en la línea de órdenes» (y la de zsh) está activa. No hace falta tocar tu .zshrc.";

// ble.sh no está en los repositorios de las distribuciones: se instala para el
// usuario, sin sudo, desde una versión fijada de su repositorio oficial y
// comprobando su SHA-256. «Actualizar» vuelve a instalar la versión fijada de
// esta versión de WTerminal con el mismo script: el actualizador propio de
// ble.sh (`ble-update`) extrae con `tar`, que falla en Ubuntu sobre WSL 1.
const BLESH_URL: &str = "https://github.com/akinomyoga/ble.sh/releases/download/nightly/ble-nightly-20260908%2Bd81fd54.tar.xz";
const BLESH_SHA256: &str = "7a2445f138e7f099dd5dee749391a8b045646d1b8a605975885be5b34b6b5f7e";
const BLESH_DIR_IN_TARBALL: &str = "ble-nightly-20260908+d81fd54";
const BLESH_HINT: &str = "Se instala para tu usuario en ~/.local/share/blesh, sin tocar tu .bashrc, desde el repositorio oficial y comprobando su SHA-256. Necesita curl o wget, tar con xz o Python 3, y awk; en WSL, lo que falte se instala antes y puede pedirte la contraseña.";

/// Órdenes que ble.sh exige al cargarse (`_ble_init_posix_command_list` de
/// la versión fijada). Si falta alguna, `ble.sh --install` no termina nunca:
/// avisa de «insane environment» y se queda en un bucle de errores
/// aritméticos. FedoraLinux-44 de WSL recién instalada no trae `awk`.
const BLESH_REQUIRED_COMMANDS: &str =
    "sed date rm mkdir mkfifo sleep stty tty sort awk chmod grep cat wc mv sh od cp ps";

/// Los paquetes que dan a ble.sh lo que necesita (descargar, descomprimir y
/// sus órdenes) y la orden que los instala con el gestor de la distro, con
/// `$S` delante (vacío si ya es root, `sudo` si no). `None` si no se conoce
/// el gestor.
fn blesh_package_install(package_manager: Option<&str>) -> Option<(&'static str, &'static str)> {
    Some(match package_manager? {
        "apt" => (
            "curl tar xz-utils gawk procps",
            "$S env DEBIAN_FRONTEND=noninteractive apt-get update && $S env DEBIAN_FRONTEND=noninteractive apt-get install -y curl tar xz-utils gawk procps",
        ),
        "dnf" => (
            "curl tar xz gawk procps-ng",
            "$S dnf install -y curl tar xz gawk procps-ng",
        ),
        "zypper" => (
            "curl tar xz gawk procps",
            "$S zypper --non-interactive install curl tar xz gawk procps",
        ),
        // Arch no admite instalar sin sincronizar y actualizar (`-Syu`).
        "pacman" => (
            "curl tar xz gawk procps-ng",
            "$S pacman -Syu --needed --noconfirm curl tar xz gawk procps-ng",
        ),
        "apk" => (
            "bash curl tar xz gawk procps",
            "$S apk add bash curl tar xz gawk procps",
        ),
        "xbps" => (
            "curl tar xz gawk procps-ng",
            "$S xbps-install -Sy curl tar xz gawk procps-ng",
        ),
        _ => return None,
    })
}

/// Antes de instalar ble.sh dentro de una distro WSL: si le falta un
/// descargador, tar+xz (o Python 3 de respaldo) o alguna orden que ble.sh
/// exige, lo instala con su gestor de paquetes, como root o con `sudo` (que
/// pide la contraseña en la propia pestaña), y vuelve a comprobar. Medido en
/// WSL recién instalado: Debian no trae curl, wget, xz ni Python; openSUSE
/// Tumbleweed no trae tar ni Python; Fedora 44 no trae awk (13-11, Romen:
/// solo Kali, Ubuntu y Arch lo instalaban; antes esto se detenía diciendo
/// qué instalar). Sin comillas, paréntesis en los mensajes ni tildes, por la
/// misma razón que `blesh_install_script`.
fn blesh_prerequisites(package_manager: Option<&str>) -> String {
    let check = format!(
        "need=; if ! command -v curl >/dev/null 2>&1 && ! command -v wget >/dev/null 2>&1; then need=1; fi; if {{ ! command -v tar >/dev/null 2>&1 || ! command -v xz >/dev/null 2>&1; }} && ! command -v python3 >/dev/null 2>&1; then need=1; fi; for c in {BLESH_REQUIRED_COMMANDS}; do command -v $c >/dev/null 2>&1 || need=1; done; "
    );
    let install = match blesh_package_install(package_manager) {
        Some((packages, command)) => format!(
            "if test ${{#need}} -gt 0; then if test $(id -u) -eq 0; then S=; elif command -v sudo >/dev/null 2>&1; then S=sudo; elif command -v doas >/dev/null 2>&1; then S=doas; else echo Faltan paquetes para ble.sh y no hay sudo ni doas: instala como root {packages} >&2; exit 1; fi; echo Instalando lo que le falta a la distro para ble.sh: {packages}; {command} || {{ echo No se pudieron instalar {packages}: revisa la salida de arriba >&2; exit 1; }}; fi; "
        ),
        None => "if test ${#need} -gt 0; then echo Faltan programas para ble.sh: instala curl o wget, tar y xz, awk y ps con el gestor de paquetes de la distro >&2; exit 1; fi; ".to_string(),
    };
    // Después de instalar, la misma comprobación: si aún falta algo, no se
    // sigue (sin awk, `ble.sh --install` se queda en un bucle).
    format!(
        "{check}{install}{check}if test ${{#need}} -gt 0; then echo Siguen faltando programas para ble.sh: revisa la salida de arriba >&2; exit 1; fi; "
    )
}

/// Script de instalación de ble.sh en una sola línea, sin comillas de ningún
/// tipo: se escribe tal cual dentro de `bash -c '…'` (Linux) y de
/// `wsl.exe … --exec bash -lc '…'` (Windows PowerShell 5.1 no sabe pasar
/// comillas dobles a un programa). `$tmp` sale de `mktemp` y no tiene
/// espacios; `~` se expande como una sola palabra aunque la carpeta personal
/// los tenga.
///
/// Si `tar` falla se extrae con `python3 -m tarfile`: el GNU tar 1.35 de
/// Ubuntu no puede crear subcarpetas en WSL 1 («Cannot mkdir: Function not
/// implemented»), y el de Arch sí. Comprobado en las dos distros.
fn blesh_install_script() -> String {
    format!(
        "tmp=$(mktemp -d) && {{ if command -v curl >/dev/null 2>&1; then curl -fsSL -o $tmp/ble.tar.xz {BLESH_URL}; else wget -qO $tmp/ble.tar.xz {BLESH_URL}; fi; }} && sha256sum $tmp/ble.tar.xz | grep -q ^{BLESH_SHA256} && {{ tar -xJf $tmp/ble.tar.xz -C $tmp 2>/dev/null || python3 -m tarfile -e $tmp/ble.tar.xz $tmp; }} && bash $tmp/{BLESH_DIR_IN_TARBALL}/ble.sh --install ~/.local/share; status=$?; rm -rf $tmp; if [ $status -eq 0 ]; then echo ble.sh instalado en ~/.local/share/blesh; else echo No se pudo instalar ble.sh: revisa la descarga, la suma SHA-256 o tar/xz >&2; fi; exit $status"
    )
}

/// La instalación, su caché y su estado (historial propio de ble.sh).
const BLESH_UNINSTALL_SCRIPT: &str =
    "rm -rf ~/.local/share/blesh ~/.cache/blesh ~/.local/state/blesh && echo ble.sh desinstalado";

/// gsudo es opcional: solo hace de puente para NSudo (y para `gsudo <orden>`)
/// cuando WTerminal no es administrador.
const GSUDO_HINT: &str = "Opcional. Con gsudo, las shells TrustedInstaller de NSudo se abren en la misma pestaña sin reiniciar WTerminal como administrador: Windows pide el UAC solo para esa pestaña. También sirve para `gsudo <orden>` en cualquier shell. Es lo mismo que el sudo de Windows en modo «En línea»; si ese ya está activo, no hace falta.";

#[rustfmt::skip]
static WINDOWS_TOOLS: Lazy<Vec<WindowsTool>> = Lazy::new(|| vec![
    win("winget-pwsh",   "PowerShell 7",    "pwsh",   "Microsoft.PowerShell",           Some("pwsh -v"),                      SHELLS_GROUP),
    win("winget-nushell", "Nushell",        "nu",     "Nushell.Nushell",                Some("nu --version"),                  SHELLS_GROUP),
    win("winget-xonsh",  "Xonsh",           "xonsh",  "xonsh.xonsh-winget",             Some("xonsh --version"),               SHELLS_GROUP),
    win("winget-elvish", "Elvish",          "elvish", "elves.elvish",                   Some("elvish -version"),               SHELLS_GROUP),
    WindowsTool {
        detect: Some(CLINK_DETECT),
        hint: Some("Añade a cmd sugerencias del historial en gris (→ para aceptarlas), colores para órdenes y argumentos y autocompletado. WTerminal lo carga en sus pestañas de cmd si está instalado y la opción «Sugerencias y colores en la línea de órdenes» está activa."),
        ..win("winget-clink", "Clink · sugerencias y colores en cmd", "clink", "chrisant996.Clink", Some(CLINK_VERSION), SHELL_ADDONS_GROUP)
    },
    WindowsTool {
        hint: Some(GSUDO_HINT),
        ..win("winget-gsudo", "gsudo · administrador en la misma pestaña", "gsudo", "gerardog.gsudo", Some("gsudo --version"), SHELLS_GROUP)
    },
    WindowsTool {
        hint: Some(OLLAMA_HINT),
        ..win("winget-ollama", "Ollama · modelos de IA locales", "ollama", "Ollama.Ollama", Some("ollama --version"), AI_GROUP)
    },
    WindowsTool {
        hint: Some(CLAUDE_CODE_HINT),
        ..win("winget-claude-code", "Claude Code", "claude", "Anthropic.ClaudeCode", Some("claude --version"), AI_GROUP)
    },
    WindowsTool {
        no_detect: true,
        hint: Some("Aplicación de escritorio para descargar y ejecutar modelos locales con interfaz gráfica; también ofrece un servidor compatible con la API de OpenAI."),
        ..win("winget-lmstudio", "LM Studio", "lms", "ElementLabs.LMStudio", None, AI_GROUP)
    },
    WindowsTool {
        hint: Some("Agente de programación de Charm para la terminal. Funciona con muchos proveedores y con modelos locales (Ollama, LM Studio)."),
        ..win("winget-crush", "Crush", "crush", "charmbracelet.crush", Some("crush --version"), AI_GROUP)
    },
    WindowsTool {
        hint: Some("Chat y prompts desde la terminal, también con tuberías (`git diff | mods 'resume los cambios'`). Admite muchos proveedores y Ollama."),
        ..win("winget-mods", "mods", "mods", "charmbracelet.mods", Some("mods --version"), AI_GROUP)
    },
    WindowsTool {
        hint: Some("Chat, REPL y ejecución de órdenes con más de 20 proveedores, incluidos Ollama y servidores compatibles con OpenAI."),
        ..win("winget-aichat", "AIChat", "aichat", "sigoden.AIChat", Some("aichat --version"), AI_GROUP)
    },
    WindowsTool {
        hint: Some("El motor en el que se basa Ollama: ejecuta modelos GGUF directamente (`llama-cli -m modelo.gguf`) y ofrece `llama-server`, compatible con la API de OpenAI."),
        ..win("winget-llamacpp", "llama.cpp", "llama-cli", "ggml.llamacpp", Some("llama-cli --version"), AI_GROUP)
    },
    WindowsTool { label_key: Some("tool.gitBash"), ..win("winget-git", "Git + Git Bash", "git", "Git.Git", Some("git --version"), TOOLS_GROUP) },
    win("winget-git-lfs", "Git LFS", "git-lfs", "GitHub.GitLFS", Some("git lfs version"), TOOLS_GROUP),
    win("winget-gh", "GitHub CLI", "gh", "GitHub.cli", Some("gh --version"), TOOLS_GROUP),
    win("winget-wt",     "Windows Terminal", "wt",    "Microsoft.WindowsTerminal",      None,                                 TOOLS_GROUP),
    win("winget-ripgrep", "ripgrep", "rg", "BurntSushi.ripgrep.MSVC", Some("rg --version"), TOOLS_GROUP),
    win("winget-fd", "fd", "fd", "sharkdp.fd", Some("fd --version"), TOOLS_GROUP),
    win("winget-fzf", "fzf", "fzf", "junegunn.fzf", Some("fzf --version"), TOOLS_GROUP),
    win("winget-bat", "bat", "bat", "sharkdp.bat", Some("bat --version"), TOOLS_GROUP),
    win("winget-eza", "eza", "eza", "eza-community.eza", Some("eza --version"), TOOLS_GROUP),
    win("winget-just", "just", "just", "Casey.Just", Some("just --version"), TOOLS_GROUP),
    // 06-12: los dos escáneres de los workflows que `npm run check` pasa si
    // están (`scripts/verify-github-security.mjs`); en CI van fijados.
    win("winget-actionlint", "actionlint · workflows de GitHub", "actionlint", "rhysd.actionlint", Some("actionlint -version"), TOOLS_GROUP),
    win("winget-zizmor", "zizmor · seguridad de GitHub Actions", "zizmor", "zizmor.zizmor", Some("zizmor --version"), TOOLS_GROUP),
    WindowsTool { label_key: Some("tool.nodeLts"), ..win("winget-node", "Node.js LTS", "node", "OpenJS.NodeJS.LTS", Some("node -v; npm -v"), LANGUAGES_GROUP) },
    WindowsTool {
        detect: Some(AUTOHOTKEY_DETECT),
        hint: Some("Instala AutoHotkey v2 para crear y ejecutar scripts .ahk: el intérprete, el panel AutoHotkey Dash y Window Spy. El compilador Ahk2Exe se instala aparte y el editor se elige aparte."),
        ..win("winget-autohotkey", "AutoHotkey v2", "AutoHotkey64.exe", "AutoHotkey.AutoHotkey", Some(AUTOHOTKEY_VERSION), LANGUAGES_GROUP)
    },
    // Estas familias sí tienen instaladores Windows mantenidos en WinGet; no
    // se deben perder solo porque no estén en el repositorio de paquetes de
    // Linux. `check:winget` valida todos estos IDs en el build nativo.
    win("winget-haxe", "Haxe", "haxe", "HaxeFoundation.Haxe", Some("haxe --version"), LANGUAGES_GROUP),
    win("winget-octave", "GNU Octave", "octave", "GNU.Octave", Some("octave --version"), LANGUAGES_GROUP),
    win("winget-maxima", "Maxima", "maxima", "MaximaTeam.Maxima", Some("maxima --version"), LANGUAGES_GROUP),
    WindowsTool {
        // El manifiesto de WinGet de Racket 9.3 quedó con un hash que no
        // coincide con el instalador publicado (desde el 24-10-2026; seguía
        // igual el 29-11). El plan B es el instalador oficial
        // (`RACKET_OFFICIAL_INSTALL`): el de Chocolatey se quedó en Racket 9.0.
        hint: Some("Usa WinGet; si su manifiesto falla (hash del instalador desactualizado), descarga el instalador oficial de download.racket-lang.org y solo lo ejecuta si coincide con el SHA-256 que publica Racket."),
        ..win("winget-racket", "Racket", "racket", "Racket.Racket", Some("racket --version"), LANGUAGES_GROUP)
    },
    win("winget-sbcl", "Common Lisp · SBCL", "sbcl", "SBCL.SBCL", Some("sbcl --version"), LANGUAGES_GROUP),
    win("winget-sml", "Standard ML · SML/NJ", "sml", "SMLNJ.SMLNJ.Legacy", Some("'' | sml"), LANGUAGES_GROUP),
    win("winget-janet", "Janet", "janet", "JanetLang.Janet", Some("janet -v"), LANGUAGES_GROUP),
    win("winget-raku", "Raku · Rakudo", "raku", "Rakudo.Rakudo", Some("raku --version"), LANGUAGES_GROUP),
    win("winget-crystal", "Crystal", "crystal", "CrystalLang.Crystal", Some("crystal --version"), LANGUAGES_GROUP),
    WindowsTool {
        hint: Some("Instala elan, el gestor oficial de versiones, y con él la última Lean 4 estable: unos 3,6 GB en la carpeta de toolchains. Al desinstalar se borran también las versiones descargadas."),
        ..win("winget-lean", "Lean · elan", "lean", "Lean.Elan", Some("lean --version"), LANGUAGES_GROUP)
    },
    win("winget-supercollider", "SuperCollider", "sclang", "SuperCollider.SuperCollider", Some("sclang -v"), LANGUAGES_GROUP),
    win("winget-swipl", "Prolog · SWI", "swipl", "SWI-Prolog.SWI-Prolog", Some("swipl --version"), LANGUAGES_GROUP),
    win("winget-sqlite", "SQLite", "sqlite3", "SQLite.SQLite", Some("sqlite3 --version"), LANGUAGES_GROUP),
    win("winget-mariadb", "MariaDB + InnoDB", "mariadb", "MariaDB.Server", Some("mariadb --version"), LANGUAGES_GROUP),
    win("winget-mysql", "MySQL + InnoDB", "mysql", "Oracle.MySQL", Some("mysql --version"), LANGUAGES_GROUP),
    WindowsTool {
        choco_fallback: Some("postgresql"),
        hint: Some("Usa PostgreSQL 18 desde WinGet; si esa fuente no lo ofrece, intenta el paquete postgresql de Chocolatey. Comprueba el origen antes de confirmar."),
        ..win("winget-postgresql", "PostgreSQL + psql", "psql", "PostgreSQL.PostgreSQL.18", Some("psql --version"), LANGUAGES_GROUP)
    },
    win("winget-zig", "Zig", "zig", "zig.zig", Some("zig version"), LANGUAGES_GROUP),
    win("winget-swift", "Swift", "swift", "Swift.Toolchain", Some("swift --version"), LANGUAGES_GROUP),
    win("winget-mongosh", "MongoDB · mongosh", "mongosh", "MongoDB.Shell", Some("mongosh --version"), LANGUAGES_GROUP),
    win("winget-redis-cli", "Redis · redis-cli", "redis-cli", "Redis.Redis", Some("redis-cli --version"), LANGUAGES_GROUP),
    win("winget-python", "Python",          "python", "Python.Python.3.12",             Some("python --version"),             LANGUAGES_GROUP),
    win("winget-ruby",   "Ruby",            "ruby",   "RubyInstallerTeam.Ruby.3.3",     Some("ruby -v"),                      LANGUAGES_GROUP),
    WindowsTool {
        label_key: Some("tool.java"),
        hint: Some("Instala un JDK completo: incluye jshell, que es el REPL que aparece en el selector de entorno."),
        // 21-12: se comprueba `javac`, no `java`. Un JRE suelto (el Java 8 de
        // Oracle que dejan otros instaladores en `Common Files\Oracle\Java`)
        // responde a `java -version` y la tarjeta daba el JDK por instalado:
        // nunca se instalaba el 21 y Kotlin 2.5, que exige JDK 17+, fallaba.
        ..win("winget-java", "Java (JDK)", "javac", "EclipseAdoptium.Temurin.21.JDK", Some("javac -version"), LANGUAGES_GROUP)
    },
    // Las versiones antiguas desaparecen del directorio activo de descargas
    // de PHP. El manifiesto 8.3.32 de winget conserva una URL sin `/archives/`
    // y devuelve 404; la rama estable actual usa las URLs archivadas válidas.
    win("winget-php",    "PHP",             "php",    "PHP.PHP.8.5",                    Some("php -v"),                       LANGUAGES_GROUP),
    win("winget-go",     "Go",              "go",     "GoLang.Go",                      Some("go version"),                   LANGUAGES_GROUP),
    win("winget-rust",   "Rust (rustup)",   "rustc",  "Rustlang.Rustup",                Some("rustc --version; cargo --version"), LANGUAGES_GROUP),
    win("winget-perl",   "Perl",            "perl",   "StrawberryPerl.StrawberryPerl",  Some("perl -v"),                      LANGUAGES_GROUP),
    win("winget-lua",    "Lua",             "lua",    "DEVCOM.Lua",                     Some("lua -v"),                       LANGUAGES_GROUP),
    win("winget-deno",   "Deno",            "deno",   "DenoLand.Deno",                  Some("deno --version"),               LANGUAGES_GROUP),
    win("winget-bun",    "Bun",             "bun",    "Oven-sh.Bun",                    Some("bun --version"),                LANGUAGES_GROUP),
    win("winget-julia",  "Julia",           "julia",  "Julialang.Julia",               Some("julia --version"),              LANGUAGES_GROUP),
    // `R.exe` y no `R`: la acción corre en PowerShell, donde `r` es el alias
    // de Invoke-History y «R --version» fallaba (06-12, real-install).
    win("winget-r",      "R",               "R",      "RProject.R",                     Some("R.exe --version"),              LANGUAGES_GROUP),
    win("winget-erlang", "Erlang/OTP", "erl", ERLANG_WINGET_ID, Some("erl -noshell -eval \"erlang:display(erlang:system_info(otp_release)), halt().\""), LANGUAGES_GROUP),
    WindowsTool {
        detect: Some(DOTNET_SDK_DETECT),
        ..win("winget-dotnet", "C#/F# · .NET SDK", "dotnet", "Microsoft.DotNet.SDK.10",       Some("dotnet --info"),                LANGUAGES_GROUP)
    },
    win("winget-llvm",   "C/C++ · Clang/LLVM", "clang", "LLVM.LLVM",                    Some("clang --version; clang++ --version"), LANGUAGES_GROUP),
    win("winget-cmake",  "C/C++ · CMake",   "cmake",  "Kitware.CMake",                  Some("cmake --version"),               LANGUAGES_GROUP),
    win("winget-bazel",  "C/C++ · Bazel",  "bazel",  "Bazel.Bazel",                     Some("bazel --version"),               LANGUAGES_GROUP),
    win("winget-ninja",  "C/C++ · Ninja",  "ninja",  "Ninja-build.Ninja",               Some("ninja --version"),               LANGUAGES_GROUP),
    win("winget-meson",  "C/C++ · Meson",  "meson",  "mesonbuild.meson",                Some("meson --version"),               LANGUAGES_GROUP),
    win("winget-groovy", "Groovy",          "groovysh", "Apache.Groovy.4",              Some("groovy --version"),              LANGUAGES_GROUP),
    win("winget-jq",     "jq · JSON",        "jq",     "jqlang.jq",                      Some("jq --version"),                  TOOLS_GROUP),
    win("winget-yq",     "yq · YAML",        "yq",     "MikeFarah.yq",                   Some("yq --version"),                  TOOLS_GROUP),
    win("winget-openvpn", "OpenVPN",         "openvpn", "OpenVPNTechnologies.OpenVPN",   Some("openvpn --version"),             SSH_GROUP),
    win("winget-wireguard", "WireGuard",     "wg",      "WireGuard.WireGuard",            Some("wg --version"),                  SSH_GROUP),
    win("winget-tailscale", "Tailscale",     "tailscale", "Tailscale.Tailscale",          Some("tailscale version"),             SSH_GROUP),
    win("winget-kubectl", "Kubernetes · kubectl", "kubectl", "Kubernetes.kubectl",       Some("kubectl version --client"),      DOCKER_GROUP),
    win("winget-helm",    "Kubernetes · Helm", "helm", "Helm.Helm",                     Some("helm version --short"),          DOCKER_GROUP),
    win("winget-k9s",     "Kubernetes · k9s (interactivo)", "k9s", "Derailed.k9s",       Some("k9s version --short"),           DOCKER_GROUP),
    win("winget-minikube", "Kubernetes · minikube", "minikube", "Kubernetes.minikube", Some("minikube version --short"), DOCKER_GROUP),
    win("winget-kind", "Kubernetes · kind", "kind", "Kubernetes.kind", Some("kind version"), DOCKER_GROUP),
    win("winget-kustomize", "Kubernetes · Kustomize", "kustomize", "Kubernetes.kustomize", Some("kustomize version --short"), DOCKER_GROUP),
    win("winget-podman", "Podman", "podman", "RedHat.Podman", Some("podman --version"), DOCKER_GROUP),
    win("winget-terraform", "Terraform", "terraform", "Hashicorp.Terraform", Some("terraform version"), TOOLS_GROUP),
    win("winget-opentofu", "OpenTofu", "tofu", "OpenTofu.Tofu", Some("tofu version"), TOOLS_GROUP),
    win("winget-aws-cli", "AWS CLI", "aws", "Amazon.AWSCLI", Some("aws --version"), TOOLS_GROUP),
    win("winget-azure-cli", "Azure CLI", "az", "Microsoft.AzureCLI", Some("az version"), TOOLS_GROUP),
    WindowsTool {
        detect: Some(concat!("powershell:$paths = @(@($env:ProgramFiles, ${env:ProgramFiles(x86)}) | ForEach-Object { Join-Path $_ 'qemu' }) + ", registered_install_dirs!("QEMU*"), " | ForEach-Object { Join-Path $_ 'qemu-system-x86_64.exe' }; if ((Get-Command qemu-system-x86_64.exe -ErrorAction SilentlyContinue) -or ($paths | Where-Object { Test-Path $_ })) { exit 0 } else { exit 1 }")),
        ..win("winget-qemu", "QEMU", "qemu-system-x86_64", "SoftwareFreedomConservancy.QEMU", Some(QEMU_VERSION), VIRTUALIZATION_GROUP)
    },
    WindowsTool {
        detect: Some(concat!("powershell:$paths = @(@($env:ProgramFiles, ${env:ProgramFiles(x86)}) | ForEach-Object { Join-Path $_ 'Oracle\\VirtualBox' }) + ", registered_install_dirs!("Oracle VirtualBox*"), " | ForEach-Object { Join-Path $_ 'VBoxManage.exe' }; if ((Get-Command VBoxManage.exe -ErrorAction SilentlyContinue) -or ($paths | Where-Object { Test-Path $_ })) { exit 0 } else { exit 1 }")),
        ..win("winget-virtualbox", "Oracle VirtualBox", "VBoxManage", "Oracle.VirtualBox", Some(VIRTUALBOX_VERSION), VIRTUALIZATION_GROUP)
    },
    WindowsTool {
        hint: Some("Requiere WSL2 y normalmente pide reiniciar Windows antes de poder usarse."),
        ..win("winget-docker", "Docker Desktop", "docker", "Docker.DockerDesktop", Some("docker --version"), DOCKER_GROUP)
    },
]);

/// Visores propuestos cuando el sistema no sabe abrir un archivo (ver
/// `file_viewers`). Aparecen también en el panel para poder instalarlos sin
/// esperar a que algo falle; los ids los referencia `file_viewers`.
#[rustfmt::skip]
static WINDOWS_VIEWERS: Lazy<Vec<WindowsTool>> = Lazy::new(|| vec![
    // Aplicaciones de escritorio: se detectan por el inventario de WinGet
    // porque normalmente no dejan ejecutable en el PATH.
    WindowsTool { label_key: Some("tool.viewerImage"),       no_detect: true, ..win("viewer-image",    "ImageGlass (imágenes, SVG)",           "", "DuongDieuPhap.ImageGlass", None, VIEWER_GROUP) },
    WindowsTool { label_key: Some("tool.viewerMediaWin"),    no_detect: true, ..win("viewer-media",    "VLC (audio y vídeo)",                  "", "VideoLAN.VLC",             None, VIEWER_GROUP) },
    WindowsTool { label_key: Some("tool.viewerDocumentWin"), no_detect: true, ..win("viewer-document", "SumatraPDF (PDF y libros)",            "", "SumatraPDF.SumatraPDF",    None, VIEWER_GROUP) },
    WindowsTool { label_key: Some("tool.viewerArchiveWin"),  no_detect: true, ..win("viewer-archive",  "7-Zip (comprimidos)",                  "", "7zip.7zip",                None, VIEWER_GROUP) },
]);

/// Herramientas cuyo manifiesto dejó de estar en el catálogo público de
/// WinGet. Chocolatey mantiene paquetes utilizables para ellas, pero no se da
/// por instalado: cada comando prepara Chocolatey si hace falta y luego
/// comprueba el ejecutable resultante al refrescar el panel.
struct ChocolateyTool {
    install_id: &'static str,
    label: &'static str,
    cmd: &'static str,
    pkg: &'static str,
    verify: &'static str,
    group: &'static str,
}

#[rustfmt::skip]
static WINDOWS_CHOCOLATEY_TOOLS: &[ChocolateyTool] = &[
    ChocolateyTool { install_id: "choco-nsudo",  label: "NSudo · elevación avanzada", cmd: "NSudoLC", pkg: "nsudo", verify: "NSudoLC -?", group: SHELLS_GROUP },
    ChocolateyTool { install_id: "choco-dart",   label: "Dart",         cmd: "dart",   pkg: "dart-sdk", verify: "dart --version",  group: LANGUAGES_GROUP },
    ChocolateyTool { install_id: "choco-maven",  label: "Java · Maven", cmd: "mvn",     pkg: "maven",  verify: "mvn --version",    group: LANGUAGES_GROUP },
    ChocolateyTool { install_id: "choco-gradle", label: "JVM · Gradle", cmd: "gradle",  pkg: "gradle", verify: "gradle --version", group: LANGUAGES_GROUP },
    ChocolateyTool { install_id: "choco-ant",    label: "Java · Ant",   cmd: "ant",     pkg: "ant",    verify: "ant -version",     group: LANGUAGES_GROUP },
    ChocolateyTool { install_id: "choco-elixir", label: "Elixir",       cmd: "elixir",  pkg: "elixir", verify: "elixir --version",  group: LANGUAGES_GROUP },
    ChocolateyTool { install_id: "choco-nim",    label: "Nim",          cmd: "nim",     pkg: "nim",    verify: "nim --version",     group: LANGUAGES_GROUP },
    ChocolateyTool { install_id: "choco-scala",  label: "Scala 3",      cmd: "scala",   pkg: "scala",  verify: "scala -version",    group: LANGUAGES_GROUP },
];

/// Los programas que instala en Windows una acción con otro nombre: los que
/// vienen con otra herramienta o no salen de las tablas de arriba.
#[rustfmt::skip]
static WINDOWS_PROVIDED: &[(&str, &str, &str)] = &[
    ("java",           "Java (JDK)",         "winget-java"),
    ("jshell",         "Java (JDK)",         "winget-java"),
    ("kotlinr",        "Kotlin",             "kotlin-install"),
    ("kotlin",         "Kotlin",             "kotlin-install"),
    ("kotlinc",        "Kotlin",             "kotlin-install"),
    ("groovy",         "Groovy",             "winget-groovy"),
    ("cargo",          "Rust (rustup)",      "winget-rust"),
    ("rustup",         "Rust (rustup)",      "winget-rust"),
    ("swiftc",         "Swift",              "winget-swift"),
    ("clang++",        "C/C++ · Clang/LLVM", "winget-llvm"),
    ("gcc",            "GCC (MSYS2)",        "windows-msys2-toolchain"),
    ("g++",            "GCC (MSYS2)",        "windows-msys2-toolchain"),
    ("gfortran",       "Fortran (MSYS2)",    "windows-msys2-toolchain"),
    ("ocaml",          "OCaml (MSYS2)",      "windows-msys2-ocaml"),
    ("runghc",         "Haskell · GHCup",    "windows-ghcup"),
    ("ghc",            "Haskell · GHCup",    "windows-ghcup"),
    ("ghci",           "Haskell · GHCup",    "windows-ghcup"),
    ("cabal",          "Haskell · GHCup",    "windows-ghcup"),
    ("plt-r5rs",       "Racket",             "winget-racket"),
    ("escript",        "Erlang/OTP",         "winget-erlang"),
    ("iex",            "Elixir",             "choco-elixir"),
    ("mix",            "Elixir",             "choco-elixir"),
    ("rscript",        "R",                  "winget-r"),
    ("octave-cli",     "GNU Octave",         "winget-octave"),
    ("irb",            "Ruby",               "winget-ruby"),
    ("gem",            "Ruby",               "winget-ruby"),
    ("rake",           "Ruby",               "winget-ruby"),
    ("npx",            "Node.js LTS",        "winget-node"),
    ("pip",            "Python",             "winget-python"),
    ("jupyter",        "Jupyter",            "framework-jupyter"),
    ("ipython",        "Jupyter (IPython)",  "framework-jupyter"),
    ("windowssandbox", "Windows Sandbox",    "windows-sandbox-enable"),
    ("adb",            "Android · ADB",      "adb-install"),
    ("wsl",            "WSL",                "wsl-install-base"),
];

/// Con qué se instala un programa que falta: el nombre de la herramienta y el
/// id de su acción. Sale del catálogo, así que cada herramienta nueva se
/// ofrece sola cuando su orden no se encuentra.
pub fn installer_of(program: &str, windows: bool) -> Option<(&'static str, &'static str)> {
    let same = |cmd: &str| {
        cmd.strip_suffix(".exe")
            .unwrap_or(cmd)
            .eq_ignore_ascii_case(program)
    };
    if !windows {
        return LINUX_TOOLS
            .iter()
            .find(|tool| same(tool.cmd))
            .map(|tool| (tool.label, tool.id));
    }
    WINDOWS_PROVIDED
        .iter()
        .find(|(name, _, _)| same(name))
        .map(|(_, label, id)| (*label, *id))
        .or_else(|| {
            WINDOWS_TOOLS
                .iter()
                .find(|tool| same(tool.cmd))
                .map(|tool| (tool.label, tool.install_id))
        })
        .or_else(|| {
            WINDOWS_CHOCOLATEY_TOOLS
                .iter()
                .find(|tool| same(tool.cmd))
                .map(|tool| (tool.label, tool.install_id))
        })
}

/// Chocolatey se instala desde su procedimiento oficial y queda invocable en
/// la misma sesión. El comando es visible en la terminal y se puede cancelar
/// antes de aceptarlo, igual que el resto del catálogo.
///
/// Con «Programas» en la carpeta propia (`WTERMINAL_PROGRAMS`), Chocolatey se
/// instala en `<carpeta>\chocolatey` y sus herramientas sueltas (`C:\tools` de
/// siempre) en `<carpeta>\chocolatey-tools`, salvo que ya estén definidas.
/// `ChocolateyToolsLocation` se guarda además para el usuario si no la tiene:
/// los guiones de los paquetes la leen del registro, no de este proceso, y sin
/// ella Chocolatey guardaba `C:\tools` por su cuenta. Entonces «Desinstalar
/// Nim» buscaba en `C:\tools\Nim` lo que «Instalar» había dejado en la carpeta
/// propia y fallaba (06-12, suite destructiva).
///
/// `Set-ExecutionPolicy -Scope Process` va en un `try`: si una directiva
/// (GPO) fija la de Windows PowerShell, lanza `ExecutionPolicyOverride` aunque
/// los scripts ya puedan ejecutarse, y la acción moría ahí (28-11, VM nueva:
/// el plan B de Racket por Chocolatey).
///
/// Con Chocolatey ya instalado desde otra pestaña, `ChocolateyInstall` no
/// está en el entorno de esta: se deduce de dónde está `choco.exe`. Sin ello,
/// el paso de Elixir (`ELIXIR_PATH_SETUP`) hacía `Join-Path` sobre una ruta
/// nula (28-11).
fn chocolatey_command(arguments: &str) -> String {
    format!(
        "if ($env:WTERMINAL_PROGRAMS) {{ \
         if (-not $env:ChocolateyInstall -and -not (Get-Command choco.exe -ErrorAction SilentlyContinue)) {{ $env:ChocolateyInstall = Join-Path $env:WTERMINAL_PROGRAMS 'chocolatey' }}; \
         if (-not $env:ChocolateyToolsLocation) {{ $env:ChocolateyToolsLocation = Join-Path $env:WTERMINAL_PROGRAMS 'chocolatey-tools' }}; \
         if (-not [Environment]::GetEnvironmentVariable('ChocolateyToolsLocation', 'User') -and -not [Environment]::GetEnvironmentVariable('ChocolateyToolsLocation', 'Machine')) {{ [Environment]::SetEnvironmentVariable('ChocolateyToolsLocation', $env:ChocolateyToolsLocation, 'User') }} }}; \
         $choco = Get-Command choco.exe -ErrorAction SilentlyContinue; \
         if ($choco -and -not $env:ChocolateyInstall) {{ $wtChocoDir = Split-Path $choco.Source -Parent; if ((Split-Path $wtChocoDir -Leaf) -eq 'bin') {{ $wtChocoDir = Split-Path $wtChocoDir -Parent }}; $env:ChocolateyInstall = $wtChocoDir }}; \
         if (-not $choco) {{ try {{ Set-ExecutionPolicy Bypass -Scope Process -Force -ErrorAction Stop }} catch {{ }}; \
         [System.Net.ServicePointManager]::SecurityProtocol = \
         [System.Net.ServicePointManager]::SecurityProtocol -bor 3072; \
         Invoke-Expression ((New-Object Net.WebClient).DownloadString(\
         'https://community.chocolatey.org/install.ps1')); \
         $env:Path = $env:ChocolateyInstall + '\\bin;' + $env:Path; \
         $choco = Get-Command choco.exe -ErrorAction SilentlyContinue }}; \
         if (-not $choco) {{ throw 'Chocolatey no se pudo instalar o no está disponible en PATH.' }}; \
         & $choco.Source {arguments}"
    )
}

fn chocolatey_tool_actions(tool: &ChocolateyTool, t: &Translator) -> Vec<InstallAction> {
    let subgroup = tool.label;
    let capability = format!("chocolatey:{}|{}", tool.pkg, tool.cmd);
    // Actualizar y desinstalar con Chocolatey solo tienen sentido con SU
    // paquete puesto, no con el mismo programa de otra fuente: WinSlim trae
    // NSudo en C:WSCore y, tras quitar el paquete, el panel seguía ofreciendo
    // «Desinstalar NSudo» (06-12, suite destructiva). «Ver versión» sí vale
    // con cualquiera.
    let package_only = format!("chocolatey:{}|__package__", tool.pkg);
    let install = InstallAction::new(
        tool.install_id,
        t.tp(
            "action.install",
            &[
                ("tool", tool.label.to_string()),
                ("source", "Chocolatey".to_string()),
            ],
            "Instalar {tool} ({source})",
        ),
        if tool.pkg == "elixir" {
            format!(
                "{}; {ELIXIR_PATH_SETUP}",
                chocolatey_install_command(tool.pkg)
            )
        } else {
            chocolatey_install_command(tool.pkg)
        },
    )
    .short(t.tp(
        "action.installShort",
        &[("source", "Chocolatey".to_string())],
        "Instalar con {source}",
    ))
    .subgroup(subgroup)
    .powershell()
    // Chocolatey instala, actualiza y desinstala como administrador: sus
    // paquetes escriben variables y PATH de máquina o lanzan instaladores que
    // piden elevación. Sin ella avisaba «not running from an elevated command
    // shell» y fallaban Maven, Gradle, Ant, Elixir (Erlang) y Nim (MinGW)
    // (28-11, VM nueva). `install_run` la pide con gsudo o el sudo de Windows.
    .needs_admin()
    .group(tool.group)
    .check(Some(&capability))
    .hint(
        "Usa un paquete de la comunidad de Chocolatey porque este componente no tiene un \
         manifiesto actual de WinGet. Revisa el comando y acepta la instalación solo si \
         confías en esa fuente.",
    );
    let update = InstallAction::new(
        format!("{}-update", tool.install_id),
        t.tp(
            "action.update",
            &[("tool", tool.label.to_string())],
            "Actualizar {tool}",
        ),
        chocolatey_command(&format!("upgrade {} -y --no-progress", tool.pkg)),
    )
    .short(t.t("action.updateShort", "Actualizar a la última versión"))
    .subgroup(subgroup)
    .powershell()
    .needs_admin()
    .group(tool.group)
    .verb("Actualizar")
    .requires(Some(&package_only));
    let uninstall = InstallAction::new(
        format!("{}-uninstall", tool.install_id),
        t.tp(
            "action.uninstall",
            &[("tool", tool.label.to_string())],
            "Desinstalar {tool}",
        ),
        chocolatey_command(&format!("uninstall {} -y --no-progress", tool.pkg)),
    )
    .short(t.t("action.uninstallShort", "Desinstalar del sistema"))
    .subgroup(subgroup)
    .powershell()
    .needs_admin()
    .group(tool.group)
    .verb("Desinstalar")
    .requires(Some(&package_only))
    .hint(
        "Quita el paquete de Chocolatey. Si lo instalaste por otra vía, revisa el origen antes \
         de confirmar.",
    );
    let version = InstallAction::new(
        format!("{}-version", tool.install_id),
        t.tp(
            "action.version",
            &[("tool", tool.label.to_string())],
            "Ver versión de {tool}",
        ),
        tool.verify,
    )
    .short(t.t("action.versionShort", "Ver versión instalada"))
    .subgroup(subgroup)
    .powershell()
    .group(tool.group)
    .verb("Versión")
    .requires(Some(&capability));
    vec![install, update, uninstall, version]
}

const WINGET_INSTALL_FLAGS: &str = "-e --source winget --accept-source-agreements --accept-package-agreements --disable-interactivity";
const WINGET_QUERY_FLAGS: &str =
    "-e --source winget --accept-source-agreements --disable-interactivity";

/// Instalar con WinGet. Con «Programas (WinGet)» activo en Entornos y
/// descargas, WTerminal pasa `WTERMINAL_PROGRAMS` a sus pestañas
/// (`config::toolchain_store`) y la instalación va a `<esa carpeta>\<id>` con
/// `--location`. Muchos instaladores lo respetan; los que no (Octave, .NET,
/// Julia o Swift en la VM con todo el catálogo) acaban en Program Files o en
/// `%LOCALAPPDATA%\Programs`: la acción lo detecta comparando esas carpetas
/// antes y después, lo dice y ofrece moverlos a la carpeta propia dejando una
/// unión en su sitio (rutas, accesos directos y registro siguen valiendo).
/// Mover pide permisos de administrador una vez. Sin la variable, la orden es
/// la de siempre.
///
/// 21-11: si el instalador falla con la carpeta propia (WinGet devuelve
/// `0x8A150006`, «falló el instalador»), se repite una vez sin `--location`:
/// hay instaladores que la rechazan. Los que se sabe que la rechazan
/// ([`WINGET_SYSTEM_LOCATION`]) ni lo intentan.
fn winget_install_command(pkg: &str) -> String {
    centralized_install(
        pkg,
        "--location",
        &format!("winget install --id {pkg} {WINGET_INSTALL_FLAGS} @wtLocation"),
        !WINGET_SYSTEM_LOCATION.contains(&pkg),
    )
}

/// Paquetes de WinGet que solo se instalan en su carpeta de siempre: ni se
/// les pasa la carpeta propia ni se ofrece moverlos después.
///
/// - VirtualBox (21-11, Romen): su instalador rechaza cualquier carpeta en la
///   que un usuario normal pueda escribir («Invalid installation directory
///   specified!», error 1603 en el Visor de eventos) y su protección carga
///   sus controladores solo desde una carpeta segura, así que tampoco vale
///   moverlo y dejar una unión.
const WINGET_SYSTEM_LOCATION: &[&str] = &["Oracle.VirtualBox"];

/// El PHP de WinGet llega sin `php.ini`: sin intl, mbstring, openssl, zip o
/// curl, Composer no puede instalar casi ningún framework del catálogo
/// (CakePHP pide intl, Laravel zip…; comprobado en la VM con todo instalado).
/// Tras instalarlo se crea `php.ini` a partir de `php.ini-production` con
/// esas extensiones, solo si no existe ya uno.
const PHP_INI_SETUP: &str = r#"if ($LASTEXITCODE -eq 0) { $wtPhpDirs = @(@($wtTarget) + @((Join-Path $env:LOCALAPPDATA 'Microsoft\WinGet\Packages'), (Join-Path $env:ProgramFiles 'WinGet\Packages')) | Where-Object { $_ -and (Test-Path $_) } | ForEach-Object { Get-ChildItem -LiteralPath $_ -Recurse -Depth 2 -Filter 'php.ini-production' -ErrorAction SilentlyContinue } | Where-Object { $_.FullName -match 'PHP' -or $wtTarget } | ForEach-Object DirectoryName | Select-Object -Unique); foreach ($wtPhpDir in $wtPhpDirs) { $wtIni = Join-Path $wtPhpDir 'php.ini'; if (-not (Test-Path $wtIni)) { $wtText = Get-Content (Join-Path $wtPhpDir 'php.ini-production') -Raw; $wtText = $wtText -replace '(?m)^;\s*extension_dir\s*=\s*"ext"', 'extension_dir = "ext"'; foreach ($wtExt in 'intl', 'mbstring', 'openssl', 'zip', 'curl', 'fileinfo', 'pdo_sqlite', 'sqlite3', 'sodium', 'gd') { $wtText = $wtText -replace "(?m)^;\s*extension\s*=\s*$wtExt\s*$", "extension=$wtExt" }; Set-Content -LiteralPath $wtIni -Value $wtText -Encoding Ascii; Write-Host "php.ini preparado con intl, mbstring, openssl, zip y curl: $wtIni" } } }"#;

/// Chocolatey despliega Elixir en `lib\elixir\tools\bin` sin añadirlo al
/// PATH: `elixir` y `mix` no se encontraban tras instalarlo (comprobado en la
/// VM) y el panel seguía ofreciendo instalarlo. Se añade al PATH del usuario.
const ELIXIR_PATH_SETUP: &str = r#"$wtElixir = Join-Path $env:ChocolateyInstall 'lib\elixir\tools\bin'; if ($env:ChocolateyInstall -and (Test-Path (Join-Path $wtElixir 'elixir.bat'))) { $wtUserPath = [Environment]::GetEnvironmentVariable('Path', 'User'); if (-not (($wtUserPath -split ';') -contains $wtElixir)) { [Environment]::SetEnvironmentVariable('Path', (($wtUserPath.TrimEnd(';') + ';' + $wtElixir).Trim(';')), 'User') }; $env:Path = $wtElixir + ';' + $env:Path; Write-Host "Elixir añadido al PATH: $wtElixir" }"#;

/// Instalar con Chocolatey. `--install-directory` es una opción de las
/// ediciones de pago (la libre la rechaza: comprobado en la VM), así que no
/// se pasa: los paquetes portables ya quedan en la carpeta propia porque
/// Chocolatey vive en `<carpeta>\chocolatey` y sus herramientas sueltas en
/// `<carpeta>\chocolatey-tools` ([`chocolatey_command`]); si un paquete trae un
/// instalador que va a Program Files, la acción ofrece moverlo a
/// `<carpeta>\<paquete>` como con WinGet.
fn chocolatey_install_command(pkg: &str) -> String {
    centralized_install(
        pkg,
        "",
        &chocolatey_command(&format!("install {pkg} -y --no-progress")),
        true,
    )
}

/// Envuelve una orden de instalación que admite una carpeta de destino:
/// `__INSTALL__` recibe `@wtLocation` (vacío sin `WTERMINAL_PROGRAMS`, o
/// `<opción> <carpeta>\<nombre>`). Después comprueba si el instalador la
/// respetó y, si no, ofrece moverlo dejando una unión en su sitio. Con
/// `own_folder` falso, el programa va a su carpeta de siempre y no se toca.
fn centralized_install(leaf: &str, flag: &str, install: &str, own_folder: bool) -> String {
    CENTRALIZED_INSTALL
        .replace("__OWN__", if own_folder { "1" } else { "" })
        .replace("__LEAF__", leaf)
        .replace("__FLAG__", flag)
        .replace("__INSTALL__", install)
}

/// Mientras corre el instalador, con la categoría de descargas activa
/// (`WTERMINAL_DOWNLOADS`), `TEMP` y `TMP` apuntan a `descargas\winget` de la
/// carpeta propia: WinGet descarga ahí el instalador (cientos de MB) en vez de
/// en C:, aunque la carpeta propia esté en otro disco. Se restauran después,
/// porque en una pestaña de PowerShell el script corre en la propia sesión,
/// y en un `finally`: con Ctrl+C durante la descarga PowerShell corta la
/// línea entera y la pestaña se quedaba con `TEMP` en la carpeta propia.
///
/// Plantilla de [`centralized_install`]; sin `format!` para no duplicar cada
/// llave de PowerShell.
const CENTRALIZED_INSTALL: &str = r#"$wtStart = Get-Date; $wtTarget = $null; $wtBefore = @(); $wtWatch = @($env:ProgramFiles, ${env:ProgramFiles(x86)}, (Join-Path $env:LOCALAPPDATA 'Programs')) | Where-Object { $_ -and (Test-Path $_) }; if ($env:WTERMINAL_PROGRAMS -and '__OWN__') { $wtTarget = Join-Path $env:WTERMINAL_PROGRAMS '__LEAF__'; $wtBefore = @($wtWatch | ForEach-Object { Get-ChildItem -LiteralPath $_ -Directory -Force -ErrorAction SilentlyContinue | ForEach-Object FullName }) }; $wtLocation = @(); if ($wtTarget -and '__FLAG__') { $wtLocation = @('__FLAG__', $wtTarget) }; $wtOldTemp = $env:TEMP; $wtOldTmp = $env:TMP; if ($env:WTERMINAL_DOWNLOADS) { $wtDl = Join-Path (Split-Path $env:WTERMINAL_DOWNLOADS -Parent) 'winget'; New-Item -ItemType Directory -Force -Path $wtDl -ErrorAction SilentlyContinue | Out-Null; if (Test-Path -LiteralPath $wtDl) { $env:TEMP = $wtDl; $env:TMP = $wtDl } }; try { __INSTALL__; $wtCode = $LASTEXITCODE; if ($wtCode -eq -1978335226 -and $wtLocation.Count) { Write-Host "El instalador de __LEAF__ no aceptó la carpeta propia ($wtTarget); se instala en su carpeta de siempre."; $wtLocation = @(); $wtTarget = $null; __INSTALL__; $wtCode = $LASTEXITCODE } } finally { $env:TEMP = $wtOldTemp; $env:TMP = $wtOldTmp }; if ($wtCode -in @(-1978335189, -1978335135)) { Write-Host '__LEAF__ ya estaba instalado y no hay una versión más nueva: no había nada que hacer.'; $wtCode = 0; $global:LASTEXITCODE = 0 }; if ($wtCode -ne 0) { $wtWhy = @(Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = 'MsiInstaller'; StartTime = $wtStart } -ErrorAction SilentlyContinue | Where-Object { $_.Id -in @(10005, 11708, 11603, 11722, 11920) } | ForEach-Object { ($_.Message -split "`r?`n")[0].Trim() } | Where-Object { $_ } | Select-Object -Unique -First 3); if ($wtWhy.Count) { Write-Host 'Windows Installer explica el fallo:'; $wtWhy | ForEach-Object { Write-Host "  $_" } } elseif ($wtCode -eq -1978335226) { Write-Host 'El instalador del programa falló por su cuenta; su registro está en %LOCALAPPDATA%\Packages\Microsoft.DesktopAppInstaller_8wekyb3d8bbwe\LocalState\DiagOutputDir.' } }; if ($wtTarget -and $wtCode -eq 0 -and -not (Get-ChildItem -LiteralPath $wtTarget -Force -ErrorAction SilentlyContinue | Select-Object -First 1)) { $wtNew = @($wtWatch | ForEach-Object { Get-ChildItem -LiteralPath $_ -Directory -Force -ErrorAction SilentlyContinue } | Where-Object { $wtBefore -notcontains $_.FullName -and -not $_.LinkType } | ForEach-Object FullName); if ($wtNew.Count -eq 0) { if ('__FLAG__') { Write-Host "__LEAF__ no usó la carpeta propia ($wtTarget) y no se encontró una carpeta nueva en Program Files ni en LOCALAPPDATA\Programs." } } else { Write-Host "__LEAF__ no se instaló en la carpeta propia; está en: $($wtNew -join ', ')"; $wtAnswer = Read-Host '¿Moverlo a la carpeta propia y dejar una unión en su sitio? Pide permisos de administrador (s/N)'; if ($wtAnswer -match '^[sSyY]') { $wtQuote = { param($text) "'" + ($text -replace "'", "''") + "'" }; $wtFlags = '/E /MOVE /IS /IT /COPY:DAT /DCOPY:DAT /R:1 /W:1 /NFL /NDL /NJH /NJS /NP'; $wtLines = @(); foreach ($wtDir in $wtNew) { $wtDest = Join-Path $wtTarget (Split-Path $wtDir -Leaf); Get-Process | Where-Object { $_.Path -like "$wtDir\*" } | Stop-Process -Force -ErrorAction SilentlyContinue; $wtSrc = & $wtQuote $wtDir; $wtDst = & $wtQuote $wtDest; $wtLines += "robocopy $wtSrc $wtDst $wtFlags | Out-Null; if (@(Get-ChildItem -LiteralPath $wtSrc -Recurse -File -Force -ErrorAction SilentlyContinue).Count -eq 0) { Remove-Item -LiteralPath $wtSrc -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Junction -Path $wtSrc -Target $wtDst | Out-Null } else { robocopy $wtDst $wtSrc $wtFlags | Out-Null }" }; $wtScript = Join-Path $env:TEMP ('wterminal-move-' + [guid]::NewGuid().ToString() + '.ps1'); Set-Content -LiteralPath $wtScript -Value $wtLines -Encoding UTF8; Start-Process -FilePath powershell.exe -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$wtScript`"" -Verb RunAs -Wait -WindowStyle Hidden; Remove-Item -LiteralPath $wtScript -ErrorAction SilentlyContinue; foreach ($wtDir in $wtNew) { $wtItem = Get-Item -LiteralPath $wtDir -Force -ErrorAction SilentlyContinue; if ($wtItem -and $wtItem.LinkType -eq 'Junction') { Write-Host "Movido: $wtDir -> $(@($wtItem.Target)[0])" } else { Write-Host "No se pudo mover $wtDir (¿algún archivo en uso?): sigue en su sitio." } } } } }; $global:LASTEXITCODE = $wtCode"#;

/// gsudo que WinGet da por instalado y no está (11-12, Christian: WTerminal le
/// ofrecía instalarlo, lo instalaba y se lo seguía ofreciendo). Con su registro
/// en «Aplicaciones instaladas» y sin sus archivos (una carpeta borrada a mano,
/// una limpieza), `winget install` responde «ya está instalado» (0x8A15002B),
/// la acción lo daba por bueno y gsudo seguía sin estar; desinstalarlo tampoco
/// sirve (el MSI necesita sus archivos y falla con 1603). Probado en la VM: lo
/// que funciona es repararlo (`winget install --force`, que vuelve a dejar los
/// archivos en `<carpeta>\<versión>`) y rehacer la unión `Current` a la que
/// apunta el PATH, que la reparación no crea. Sin permiso para crearla (en
/// Program Files), se crea con el propio gsudo recién reparado.
const GSUDO_REPAIR: &str = r#"$env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User') + ';' + $env:Path; if ($LASTEXITCODE -eq 0 -and -not (Get-Command gsudo.exe -ErrorAction SilentlyContinue)) { Write-Host 'WinGet da gsudo por instalado, pero no está en este equipo (queda el registro de una instalación cuyos archivos ya no están): se repara.' -ForegroundColor Yellow; winget install --id gerardog.gsudo --exact --source winget --force --accept-source-agreements --accept-package-agreements --disable-interactivity; $wtRoots = @(@($env:WTERMINAL_PROGRAMS | Where-Object { $_ } | ForEach-Object { Join-Path $_ 'gerardog.gsudo' }) + @(@($env:ProgramFiles, ${env:ProgramFiles(x86)}) | Where-Object { $_ } | ForEach-Object { Join-Path $_ 'gsudo' })) | Where-Object { Test-Path -LiteralPath $_ }; foreach ($wtRoot in $wtRoots) { $wtCurrent = Join-Path $wtRoot 'Current'; if (-not (Test-Path -LiteralPath (Join-Path $wtCurrent 'gsudo.exe'))) { $wtVer = Get-ChildItem -LiteralPath $wtRoot -Directory -ErrorAction SilentlyContinue | Where-Object { $_.Name -ne 'Current' -and (Test-Path -LiteralPath (Join-Path $_.FullName 'gsudo.exe')) } | Sort-Object { $wtV = $null; if ([version]::TryParse($_.Name, [ref]$wtV)) { $wtV } else { [version]'0.0' } } -Descending | Select-Object -First 1; if ($wtVer) { if (Get-Item -LiteralPath $wtCurrent -Force -ErrorAction SilentlyContinue) { cmd /c rmdir "$wtCurrent" }; New-Item -ItemType Junction -Path $wtCurrent -Target $wtVer.FullName -ErrorAction SilentlyContinue | Out-Null; if (-not (Test-Path -LiteralPath (Join-Path $wtCurrent 'gsudo.exe'))) { & (Join-Path $wtVer.FullName 'gsudo.exe') cmd /c mklink /J "$wtCurrent" "$($wtVer.FullName)" | Out-Null } } } }; $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User') + ';' + $env:Path; if (Get-Command gsudo.exe -ErrorAction SilentlyContinue) { Write-Host ('gsudo reparado: ' + (Get-Command gsudo.exe).Source) -ForegroundColor Green; $global:LASTEXITCODE = 0 } else { Write-Host 'gsudo sigue sin aparecer después de repararlo: reinicia WTerminal como administrador para lo que lo necesite.' -ForegroundColor Red; $global:LASTEXITCODE = 1 } }"#;

/// Cómo se quita en silencio lo que describe `$wtEntry` (con su
/// `UninstallString` en `$wtU`): deja la orden en `$wtQuiet`.
macro_rules! quiet_uninstall_rules {
    () => {
        r##"if ($wtEntry.QuietUninstallString) { $wtQuiet = "$($wtEntry.QuietUninstallString)" } elseif ($wtU -match 'MsiExec\.exe\s*/[IX]\s*(\{[0-9A-Fa-f-]{36}\})') { $wtCode = $Matches[1]; $wtQuiet = 'msiexec.exe /x ' + $wtCode + ' /qn /norestart' } elseif ($wtU -match '^"?([^"]*\\unins\d+\.exe)"?') { $wtQuiet = '"' + $Matches[1] + '" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART' } elseif ($wtU -match '^"?([^"]*\\uninstall-[^"\\]+\.exe)"?') { $wtQuiet = '"' + $Matches[1] + '" --mode unattended' } elseif ($wtU -match '^"?([^"]*\.exe)"?' -and (Test-Path -LiteralPath ($wtExe = $Matches[1])) -and ([Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($wtExe)) -match 'Nullsoft')) { $wtQuiet = '"' + $wtExe + '" /S' }"##
    };
}

/// Antes de actualizar con WinGet lo que nombra `$wtRows` (27-12, Romen:
/// «algunas herramientas, al actualizar, piden desinstalar, la terminal las da
/// por desinstaladas y se quedan ahí esperándome»). Dos cosas que WinGet no
/// hace solo:
/// - **La carpeta de siempre.** `winget upgrade` no conserva la de
///   `--location`: Deno, PHP, Racket… pasaban de la carpeta propia a `C:`, y
///   su configuración (`php.ini`) se quedaba atrás. En `$wtPlace` queda
///   `Id → carpeta` de lo que tiene `<…>\\programas\\<Id>`, en la carpeta
///   propia de ahora o en una anterior que siga en uso.
/// - **El desinstalador en silencio.** Si la versión nueva pide quitar antes la
///   vieja, WinGet usa su `QuietUninstallString` y, si el programa no la
///   registró (Racket, SWI-Prolog, QEMU, VLC…), abre la ventana; como el NSIS se
///   copia a TEMP y termina enseguida, además la da por quitada. Se le escribe
///   esa orden; con `_?=` el desinstalador NSIS no se copia y WinGet lo espera.
macro_rules! winget_prepare {
    () => {
        concat!(
            r##"$wtTable = New-Object System.Collections.Generic.List[string]; $wtIn = $false; foreach ($wtLine in $wtRows) { if ($wtLine -match '^-{10,}\s*$') { $wtIn = $true } elseif ($wtIn) { if ($wtLine -match '^\s*$' -or $wtLine -match '^\d+\s') { break }; $wtTable.Add($wtLine) } }; "##,
            r##"$wtPlace = @{}; $wtFix = @(); $wtEntries = @(); $wtOldQuiet = 'La ventana de su desinstalador puede abrirse: respóndela para que la actualización siga.'; "##,
            r##"if ($wtTable.Count -gt 0) { $wtEntries = @(Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*','HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*','HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*' -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName }) }; "##,
            r##"$wtBases = @(@($env:WTERMINAL_PROGRAMS) + @($wtEntries | ForEach-Object { if ("$($_.InstallLocation) $($_.UninstallString)" -match '([A-Za-z]:\\[^"<>|]*?\\entornos\\programas)\\') { $Matches[1] } }) | Where-Object { $_ } | Select-Object -Unique); "##,
            r##"foreach ($wtLine in $wtTable) { foreach ($wtTok in ($wtLine.Trim() -split '\s+')) { if ($wtTok -match '^[A-Za-z0-9][\w+-]*\.[\w.+-]+$' -and -not $wtPlace.ContainsKey($wtTok)) { foreach ($wtBase in $wtBases) { $wtDir = Join-Path $wtBase $wtTok; if (Get-ChildItem -LiteralPath $wtDir -Force -ErrorAction SilentlyContinue | Select-Object -First 1) { $wtPlace[$wtTok] = $wtDir; break } } } } }; "##,
            r##"foreach ($wtEntry in $wtEntries) { $wtU = "$($wtEntry.UninstallString)"; if (-not $wtU -or $wtEntry.QuietUninstallString -or $wtU -match 'msiexec|^winget ') { continue }; $wtName = "$($wtEntry.DisplayName)"; $wtHead = $wtName.Substring(0, [Math]::Min(20, $wtName.Length)); if (-not @($wtTable | Where-Object { $_.StartsWith($wtHead) }).Count) { continue }; $wtQuiet = $null; "##,
            quiet_uninstall_rules!(),
            r##"; if ($wtQuiet) { if ($wtQuiet.EndsWith(' /S')) { $wtQuiet = $wtQuiet + ' _?=' + (Split-Path $wtExe -Parent) }; $wtSet = 'Set-ItemProperty -LiteralPath ''' + $wtEntry.PSPath.Replace("'", "''") + ''' -Name QuietUninstallString -Value ''' + $wtQuiet.Replace("'", "''") + ''' -ErrorAction Stop'; try { & ([scriptblock]::Create($wtSet)) } catch { $wtFix += $wtSet } } }; "##,
            r##"if ($wtFix.Count -gt 0) { $wtEnc = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($wtFix -join '; ')); $wtGsudo = Get-Command gsudo -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source; try { if ($wtGsudo) { & $wtGsudo powershell -NoProfile -ExecutionPolicy Bypass -EncodedCommand $wtEnc; $wtSetCode = $LASTEXITCODE } else { $wtSetCode = (Start-Process -FilePath powershell.exe -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-EncodedCommand', $wtEnc -Verb RunAs -Wait -PassThru -WindowStyle Hidden).ExitCode } } catch { $wtSetCode = 1 }; if ($wtSetCode -ne 0) { Write-Host $wtOldQuiet -ForegroundColor Yellow } }; "##,
            r##"if ($wtPlace.Count -gt 0) { Write-Host ('Se actualizan en la carpeta que ya tenían: ' + (@($wtPlace.Keys | Sort-Object) -join ', ')) }; "##
        )
    };
}

/// «Actualizar todo con winget». WinGet no se eleva solo cuando un MSIX pide
/// administrador: ChatGPT (`OpenAI.ChatGPT`) fallaba con 0x80073D28 («hacen
/// falta privilegios de administrador») y la acción acababa en error (07-12).
/// La pasada normal sigue sin elevar, para que lo instalado para el usuario se
/// quede del usuario. Su salida se lee línea a línea (WinGet la escribe sin
/// barras de progreso y en la página de códigos de la consola, la misma con
/// que la lee PowerShell): cada paquete se anuncia con su `[Id]` y los que
/// fallan por administrador (0x80073D28 de MSIX, 1925 de MSI) se reintentan
/// elevados, solo ellos y por su Id, con gsudo, el sudo de Windows en línea o,
/// si no hay ninguno, una ventana de administrador cuya salida se copia aquí.
/// `upgrade --all` solo dice «terminó con fallos» (0x8A15002C), así que, tras
/// el reintento, lo reintentado vale por lo que responde WinGet elevado, y del
/// resto se mira si sigue con una actualización pendiente (`winget list --id …
/// --upgrade-available`): si no, ✔. Lo reintentado no se mira en la lista: un
/// MSIX abierto (ChatGPT) queda preparado y WinGet responde «Reinicie la
/// aplicación para completar la actualización»; hasta reiniciarlo, la lista lo
/// sigue dando por pendiente y la acción acababa en ✘ aunque se había
/// actualizado (07-12, en el equipo de Romen). La tabla del principio también
/// se lee: lo que WinGet lista pero no llega a intentar (QuickLook, cuya
/// versión nueva «no se aplica a su sistema o requisitos») acababa en
/// «completado» sin una palabra; ahora se pide por su Id y, si la versión nueva
/// usa otro tipo de instalador, se reinstala (Romen, 29-12: «si pedí actualizar
/// todo y sabe hacerlo, ¿por qué no hacerlo?»; se apaga con
/// `updateReinstall`, ver `winget_upgrade_all`). Y desde el 11-12 (prueba real en la VM, 18 pendientes): el
/// veredicto se da siempre que algo no acabe limpio, no solo tras reintentar
/// elevado (si nada pedía administrador acababa en ✘ sin una palabra); dice
/// qué sigue pendiente, por qué y dónde está el registro de su instalador; lo
/// que espera a reiniciarse («Reinicie la aplicación», PowerShell 7 en uso)
/// cuenta como hecho; y un MSI para el usuario que falla porque su carpeta se
/// creó elevada (1603 con 1304, 1310, 1926… en su registro: MongoDB Shell) se
/// reintenta elevado como los MSIX. El comentario del principio es lo que
/// enseña la cabecera.
pub(crate) const WINGET_UPGRADE_ALL: &str = concat!(
    r##"<# winget upgrade --all --include-unknown --source winget --accept-source-agreements --accept-package-agreements --disable-interactivity #> "##,
    // Lo que se va viendo: la tabla, cada paquete intentado, los que piden
    // administrador, los que se aplican al reiniciar y el porqué de cada fallo
    // (con el registro de su instalador, si WinGet lo dice).
    r##"$wtSeen = New-Object System.Collections.Generic.List[string]; $wtAdmin = New-Object System.Collections.Generic.List[string]; $wtListed = New-Object System.Collections.Generic.List[string]; $wtDeferred = New-Object System.Collections.Generic.List[string]; $wtRemade = @(); $wtPending = @(); $wtVer = @{}; $wtClock = [Diagnostics.Stopwatch]::StartNew(); $wtWhy = @{}; $wtLogs = @{}; $wtInTable = $false; $wtPkg = $null; $wtRetry = $null; $wtRetried = $false; $wtRows = @(winget upgrade --include-unknown --source winget --accept-source-agreements --disable-interactivity | ForEach-Object { "$_" }); "##,
    winget_prepare!(),
    r##"& { foreach ($wtId in @($wtPlace.Keys | Sort-Object)) { winget upgrade --id $wtId -e --include-unknown --source winget --location $wtPlace[$wtId] --accept-source-agreements --accept-package-agreements --disable-interactivity }; winget upgrade --all --include-unknown --source winget --accept-source-agreements --accept-package-agreements --disable-interactivity } | ForEach-Object { $wtLine = "$_"; "##,
    r##"if ($wtLine -match '^-{10,}\s*$') { $wtInTable = $true } elseif ($wtInTable) { if ($wtLine -match '^\s*$' -or $wtLine -match '^\d+\s') { $wtInTable = $false } else { $wtTok = @($wtLine.Trim() -split '\s+'); if ($wtTok.Count -ge 4 -and $wtTok[-1] -match '^(winget|msstore)$') { $wtTok = $wtTok[0..($wtTok.Count - 2)] }; if ($wtTok.Count -ge 4 -and $wtTok[-3] -match '^[A-Za-z0-9][\w+-]*\.[\w.+-]+$' -and -not $wtListed.Contains($wtTok[-3])) { $wtListed.Add($wtTok[-3]); $wtVer[$wtTok[-3]] = @($wtTok[-2], $wtTok[-1]) } } }; "##,
    r##"if ($wtLine -match '\[(?<id>[A-Za-z0-9][\w.+-]*)\]\s+\S+\s+\S+\s*$') { $wtPkg = $Matches['id']; if (-not $wtSeen.Contains($wtPkg)) { $wtSeen.Add($wtPkg) } }; "##,
    r##"if ($wtPkg -and $wtLine -match '(?i)0x80073d28|:\s*1925(\s|$)') { if (-not $wtAdmin.Contains($wtPkg)) { $wtAdmin.Add($wtPkg) }; $wtWhy[$wtPkg] = $wtLine.Trim(); Write-Host $wtLine -ForegroundColor Red } else { "##,
    r##"if ($wtPkg -and $wtLine -match '(?i)reinici|restart the app|neu ?start|red.marr|riavvi') { if (-not $wtDeferred.Contains($wtPkg)) { $wtDeferred.Add($wtPkg) } } elseif ($wtPkg -and $wtLine -match '(?i)c.digo de salida|exit code|error') { $wtWhy[$wtPkg] = $wtLine.Trim() }; "##,
    r##"if ($wtPkg -and $wtLine -match '(?<log>[A-Za-z]:\\[^"<>|]*?\.log)\s*$') { $wtLogs[$wtPkg] = $Matches['log'] }; Write-Host $wtLine } }; $wtCode = $LASTEXITCODE; "##,
    // Un MSI para el usuario cuya carpeta se creó elevada alguna vez no puede
    // reescribirla sin elevar: falla con 1603 y su registro dice 1304, 1310,
    // 1926… Elevado sí puede (11-12, MongoDB Shell en la VM).
    r##"foreach ($wtId in @($wtWhy.Keys)) { if (-not $wtAdmin.Contains($wtId) -and $wtLogs.ContainsKey($wtId) -and (Test-Path -LiteralPath $wtLogs[$wtId])) { if (Select-String -LiteralPath $wtLogs[$wtId] -Pattern '\b(1303|1304|1310|1925|1926|1730)\.' -Quiet) { $wtAdmin.Add($wtId); $wtWhy[$wtId] = $wtWhy[$wtId] + ' (sin permiso para escribir en su carpeta)' } } }; "##,
    // Lo que la tabla nombra y `--all` no intenta se pide por su Id: WinGet lo
    // actualiza o dice por qué no. Si la versión nueva usa otro tipo de
    // instalador (0x8A15008E; los WinGet anteriores solo lo dicen con palabras)
    // se reinstala: primero se descarga la nueva y, si algo falla después,
    // vuelve la anterior. Lo que WTerminal está usando no se desinstala nunca.
    r##"$wtSkipped = @($wtListed | Where-Object { -not $wtSeen.Contains($_) }); $wtLeft = @(); $wtLost = @(); $wtOwn = @('Microsoft.PowerShell', 'Microsoft.AppInstaller', 'Microsoft.EdgeWebView2Runtime'); foreach ($wtId in $wtSkipped) { $wtOld, $wtNew = $wtVer[$wtId]; Write-Host ''; Write-Host ($wtId + ' (de ' + $wtOld + ' a ' + $wtNew + ') no entra en la actualización conjunta: se intenta aparte.') -ForegroundColor Cyan; $wtAt = @(); if ($wtPlace[$wtId]) { $wtAt = @('--location', $wtPlace[$wtId]) }; $wtText = @(winget upgrade --id $wtId -e --include-unknown --source winget @wtAt --accept-source-agreements --accept-package-agreements --disable-interactivity | ForEach-Object { Write-Host "$_"; "$_" }) -join ' '; $wtRes = $LASTEXITCODE; "##,
    r##"if ($wtRes -eq 0) { $wtSeen.Add($wtId) } elseif ($wtText -match '(?i)0x80073d28|:\s*1925(\s|$)') { $wtSeen.Add($wtId); $wtAdmin.Add($wtId); $wtWhy[$wtId] = 'pide administrador'; if ($wtCode -eq 0) { $wtCode = $wtRes } } elseif ($wtRes -eq -1978335090 -or $wtText -match '(?i)te(c|ch)nolog.*(uninstall|desinstal|d.{1,3}sinstall|deinstall|disinstal)') { "##,
    r##"if ($wtOwn -contains $wtId -or $wtReinstall -eq $false) { $wtLeft += $wtId; if ($wtOwn -contains $wtId) { Write-Host 'Hay que reinstalarlo y WTerminal lo está usando: no se toca. Hazlo desde otra terminal, con WTerminal cerrada:' -ForegroundColor Yellow } else { Write-Host 'Hay que reinstalarlo, y lo tienes apagado en Ajustes › Aplicación. Las órdenes:' -ForegroundColor Yellow }; Write-Host ('  winget uninstall --id ' + $wtId + ' -e'); Write-Host ('  winget install --id ' + $wtId + ' -e') } else { "##,
    r##"Write-Host 'La versión nueva usa otro tipo de instalador: se reinstala. Primero se descarga la nueva.' -ForegroundColor Cyan; $wtDir = Join-Path $env:TEMP ('wterminal-reinstalar-' + [guid]::NewGuid().ToString()); winget download --id $wtId -e --source winget --download-directory $wtDir --accept-source-agreements --accept-package-agreements --disable-interactivity | ForEach-Object { Write-Host "$_" }; if ($LASTEXITCODE -ne 0) { $wtLeft += $wtId; Write-Host 'No se pudo descargar la versión nueva: se queda la que tienes, sin tocar.' -ForegroundColor Yellow } else { "##,
    r##"winget uninstall --id $wtId -e --silent --accept-source-agreements --disable-interactivity | ForEach-Object { Write-Host "$_" }; $wtRes = $LASTEXITCODE; if ($wtRes -ne 0) { $wtText = winget list --id $wtId -e --accept-source-agreements --disable-interactivity | Out-String; if ($wtText -notmatch [regex]::Escape($wtId)) { $wtRes = 0 } }; if ($wtRes -ne 0) { $wtLeft += $wtId; Write-Host ('Su desinstalador no terminó (código ' + $wtRes + '): no se instala la nueva.') -ForegroundColor Yellow } else { "##,
    r##"winget install --id $wtId -e --source winget @wtAt --accept-source-agreements --accept-package-agreements --disable-interactivity | ForEach-Object { Write-Host "$_" }; $wtRes = $LASTEXITCODE; if ($wtRes -eq 0) { $wtSeen.Add($wtId); $wtRemade += $wtId } else { Write-Host ('La versión nueva no se instaló (código ' + $wtRes + '). Se vuelve a poner la ' + $wtOld + '.') -ForegroundColor Yellow; winget install --id $wtId -e --version $wtOld --source winget @wtAt --accept-source-agreements --accept-package-agreements --disable-interactivity | ForEach-Object { Write-Host "$_" }; "##,
    r##"if ($LASTEXITCODE -eq 0) { $wtLeft += $wtId; Write-Host ('Vuelves a tener la ' + $wtOld + '.') -ForegroundColor Yellow } else { $wtLost += $wtId; Write-Host ('Tampoco se pudo volver a poner la anterior: ' + $wtId + ' se ha quedado sin instalar. El instalador de la nueva está en ' + $wtDir) -ForegroundColor Red } } } }; if ($wtLost -notcontains $wtId) { Remove-Item -LiteralPath $wtDir -Recurse -Force -ErrorAction SilentlyContinue } } } "##,
    r##"elseif ($wtRes -eq -1978335189) { $wtLeft += $wtId; Write-Host 'WinGet dice que la versión nueva no sirve para este equipo: se queda la que tienes. No la desinstales, porque quizá no puedas poner la otra.' -ForegroundColor Yellow } elseif ($wtRes -eq -1978335128) { $wtLeft += $wtId; Write-Host 'Lo tienes fijado en WinGet (winget pin): se respeta.' -ForegroundColor Yellow } else { $wtLeft += $wtId; Write-Host ('No se actualizó (código ' + $wtRes + '); el motivo está arriba. Para reintentarlo: winget upgrade --id ' + $wtId + ' -e') -ForegroundColor Yellow } }; $global:wtLeft = $wtLeft + $wtLost; "##,
    r##"$wtIsAdmin =([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator); if ($wtCode -ne 0 -and $wtAdmin.Count -gt 0 -and -not $wtIsAdmin) { $wtRetried = $true; Write-Host ''; Write-Host ('Necesitan permisos de administrador: ' + ($wtAdmin -join ', ') + '. Se vuelven a intentar elevados; Windows puede pedir confirmación.') -ForegroundColor Yellow; $wtLog = Join-Path $env:TEMP ('wterminal-winget-admin-' + [guid]::NewGuid().ToString() + '.log'); $wtInner = '$ProgressPreference = ''SilentlyContinue''; $wtPlace = @{' + ((@($wtAdmin | Where-Object { $wtPlace.ContainsKey($_) }) | ForEach-Object { "'" + $_ + "' = '" + $wtPlace[$_].Replace("'", "''") + "'" }) -join '; ') + '}; $wtFail = 0; foreach ($wtId in @(' + (($wtAdmin | ForEach-Object { "'" + $_ + "'" }) -join ', ') + ')) { $wtAt = @(); if ($wtPlace[$wtId]) { $wtAt = @(''--location'', $wtPlace[$wtId]) }; winget upgrade --id $wtId -e --include-unknown --source winget @wtAt --accept-source-agreements --accept-package-agreements --disable-interactivity __TEE__; if ($LASTEXITCODE -ne 0) { $wtFail = $LASTEXITCODE } }; exit $wtFail'; $wtGsudo = Get-Command gsudo -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source; $wtSudo = Join-Path $env:SystemRoot 'System32\sudo.exe'; $wtSudoInline = (Test-Path -LiteralPath $wtSudo) -and ((Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Sudo' -Name Enabled -ErrorAction SilentlyContinue).Enabled -eq 3); if ($wtGsudo -or $wtSudoInline) { $wtEnc = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($wtInner.Replace('__TEE__', ''))); $wtVia = if ($wtGsudo) { $wtGsudo } else { $wtSudo }; & $wtVia powershell -NoProfile -ExecutionPolicy Bypass -EncodedCommand $wtEnc; $wtRetry = $LASTEXITCODE } else { Write-Host 'No hay gsudo ni el sudo de Windows en línea: se abre una ventana de administrador y su salida se copia aquí al terminar.'; $wtEnc = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($wtInner.Replace('__TEE__', ('| ForEach-Object { $_; Add-Content -LiteralPath ''' + $wtLog.Replace("'", "''") + ''' -Value $_ }')))); try { $wtRetry = (Start-Process -FilePath powershell.exe -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-EncodedCommand', $wtEnc -Verb RunAs -Wait -PassThru).ExitCode } catch { Write-Host 'No se concedieron los permisos de administrador.' -ForegroundColor Red; $wtRetry = 1 }; if (Test-Path -LiteralPath $wtLog) { Get-Content -LiteralPath $wtLog | ForEach-Object { Write-Host $_ }; Remove-Item -LiteralPath $wtLog -ErrorAction SilentlyContinue } } }; "##,
    // El veredicto, siempre que algo no acabó limpio (11-12: si nada pedía
    // administrador, la acción acababa en ✘ sin una palabra). Lo reintentado
    // con éxito vale por WinGet elevado, y lo que espera a reiniciarse ya está
    // aplicado; del resto se pregunta a la lista. Pendiente es que la lista lo
    // nombre: WinGet responde «No se encontró ningún paquete» con código 0
    // (11-12, bat recién actualizado salía como «Siguen sin actualizar»).
    r##"if ($wtCode -ne 0) { $wtDone = @(); if ($wtRetried -and $wtRetry -eq 0) { $wtDone = @($wtAdmin) }; $wtPending = @($wtSeen | Where-Object { $wtDone -notcontains $_ -and -not $wtDeferred.Contains($_) } | Where-Object { $wtList = winget list --id $_ -e --upgrade-available --source winget --accept-source-agreements --disable-interactivity | Out-String; $LASTEXITCODE -eq 0 -and $wtList -match [regex]::Escape($_) }); "##,
    r##"if ($wtDeferred.Count -gt 0) { Write-Host ''; Write-Host ('Se aplican al volver a abrirlas (o al reiniciar el equipo, si WinGet lo pidió): ' + ($wtDeferred -join ', ') + '.') -ForegroundColor Yellow }; "##,
    r##"if ($wtPending.Count -eq 0) { Write-Host 'Actualizado. Si WinGet pidió reiniciar alguna aplicación, la versión nueva se aplica al volver a abrirla.' -ForegroundColor Green; $wtCode = 0 } else { Write-Host ''; Write-Host ('Siguen sin actualizar: ' + ($wtPending -join ', ') + '.') -ForegroundColor Yellow; foreach ($wtId in $wtPending) { $wtText = if ($wtWhy.ContainsKey($wtId)) { $wtWhy[$wtId] } else { 'WinGet no dijo por qué; la salida de arriba lo cuenta.' }; if ($wtLogs.ContainsKey($wtId)) { $wtText = $wtText + ' Registro: ' + $wtLogs[$wtId] }; Write-Host ('  ' + $wtId + ': ' + $wtText) -ForegroundColor Yellow }; Write-Host 'Si un programa abierto lo está usando (una pestaña de Git Bash, por ejemplo), ciérralo y vuelve a pulsar Actualizar.' } }; "##,
    // Qué cambió, de qué versión a cuál y cuánto tardó.
    r##"$wtOk = @($wtSeen | Where-Object { $wtPending -notcontains $_ -and -not $wtDeferred.Contains($_) }); if ($wtOk.Count -gt 0) { Write-Host ''; Write-Host ('Actualizados: ' + $wtOk.Count + ', en ' + [int][Math]::Floor($wtClock.Elapsed.TotalMinutes) + ' min ' + $wtClock.Elapsed.Seconds + ' s.') -ForegroundColor Green; foreach ($wtId in $wtOk) { $wtText = '  ' + $wtId; if ($wtVer[$wtId]) { $wtText += ': de ' + $wtVer[$wtId][0] + ' a ' + $wtVer[$wtId][1] }; if ($wtRemade -contains $wtId) { $wtText += ' (reinstalado)' }; Write-Host $wtText } }; if ($wtLost.Count -gt 0) { $wtCode = 1 }; $global:LASTEXITCODE = $wtCode"##
);

/// RubyGems compila las extensiones nativas de muchas gemas (Rails, Jekyll,
/// Puma, Sidekiq, Nokogiri…) con el `make` y el gcc de MSYS2 que activa
/// RubyInstaller (`ridk`). La acción de Ruby deja preparado ese DevKit con
/// `ridk install 1 2 3`: MSYS2 si no encuentra ninguno (usa el del catálogo si
/// existe), su actualización y la toolchain UCRT64 con `make`. Antes instalaba
/// GnuWin32.Make, que no llegaba a la compilación y, aunque llegara, faltaba el
/// resto: «make failed: No such file or directory - make» al instalar Rails,
/// Jekyll, Puma y Sidekiq (29-11, VM nueva).
fn ruby_install_command() -> String {
    format!(
        "{}; if ($LASTEXITCODE -eq 0) {{ {RUBY_DEVKIT_SETUP} }}",
        winget_install_command("RubyInstallerTeam.Ruby.3.3")
    )
}

/// Racket desde su web, cuando el manifiesto de WinGet falla: la versión
/// estable de `version.txt`, el instalador de 64 bits y su SHA-256 tal como lo
/// publica la página de esa versión. Si no se encuentra la suma o no coincide,
/// no se ejecuta nada. Instala en silencio (NSIS, `/S /D=`) en
/// `<carpeta propia>\Racket.Racket` (o `%LOCALAPPDATA%\Programs\Racket`) y
/// pone esa carpeta en el PATH del usuario (29-11).
/// Como Composer, en un bloque que para en el primer error.
const RACKET_OFFICIAL_INSTALL: &str = r#"& { $ErrorActionPreference = 'Stop'; [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor 3072; $wtVersion = [regex]::Match((Invoke-WebRequest 'https://download.racket-lang.org/version.txt' -UseBasicParsing).Content, '\(stable "([0-9.]+)"\)').Groups[1].Value; if (-not $wtVersion) { throw 'No se pudo leer la versión estable de Racket en download.racket-lang.org.' }; $wtFile = "racket-$wtVersion-x86_64-win32-cs.exe"; $wtPage = (Invoke-WebRequest "https://download.racket-lang.org/releases/$wtVersion/" -UseBasicParsing).Content; $wtSum = [regex]::Match($wtPage, [regex]::Escape($wtFile) + '(?s:.*?)SHA256:(?:&nbsp;|\s|<[^>]+>)*([0-9a-f]{64})').Groups[1].Value; if (-not $wtSum) { throw "La página de Racket $wtVersion no publica el SHA-256 de $wtFile`: no se descarga." }; $wtSetup = Join-Path $env:TEMP ([guid]::NewGuid().ToString() + '-' + $wtFile); $wtDir = if ($env:WTERMINAL_PROGRAMS) { Join-Path $env:WTERMINAL_PROGRAMS 'Racket.Racket' } else { Join-Path $env:LOCALAPPDATA 'Programs\Racket' }; try { Invoke-WebRequest "https://download.racket-lang.org/releases/$wtVersion/installers/$wtFile" -OutFile $wtSetup -UseBasicParsing; if ((Get-FileHash -LiteralPath $wtSetup -Algorithm SHA256).Hash -ne $wtSum) { throw "El instalador de Racket no coincide con el SHA-256 publicado ($wtSum): no se ejecuta." }; $wtRun = Start-Process -FilePath $wtSetup -ArgumentList '/S', "/D=$wtDir" -Wait -PassThru; if ($wtRun.ExitCode -ne 0) { throw ('El instalador de Racket terminó con el código ' + $wtRun.ExitCode) } } finally { Remove-Item -LiteralPath $wtSetup -Force -ErrorAction SilentlyContinue }; if (-not (Test-Path (Join-Path $wtDir 'Racket.exe'))) { throw "Racket no quedó en $wtDir." }; $wtUserPath = [Environment]::GetEnvironmentVariable('Path', 'User'); if (-not (($wtUserPath -split ';') -contains $wtDir)) { [Environment]::SetEnvironmentVariable('Path', (($wtUserPath.TrimEnd(';') + ';' + $wtDir).Trim(';')), 'User') }; $env:Path = $wtDir + ';' + $env:Path; $global:LASTEXITCODE = 0; & (Join-Path $wtDir 'Racket.exe') --version }"#;

/// `ridk install` de RubyInstaller, también como acción propia para quien ya
/// tiene Ruby sin el DevKit. El PATH se relee del registro: justo después de
/// instalar Ruby, esta sesión aún no ve su `bin`.
const RUBY_DEVKIT_SETUP: &str = "$env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User') + ';' + $env:Path; $wtRidk = (Get-Command ridk.cmd -ErrorAction SilentlyContinue).Source; if (-not $wtRidk) { throw 'No se encontró ridk.cmd: el DevKit es de RubyInstaller, instala antes Ruby desde este panel.' }; & $wtRidk install 1 2 3; if ($LASTEXITCODE -ne 0) { throw ('ridk install terminó con el código ' + $LASTEXITCODE + ': las gemas con extensiones nativas no podrán compilarse.') }; Write-Host 'DevKit de Ruby listo: MSYS2 con make y la toolchain UCRT64.'";

/// Hay DevKit si alguna raíz de MSYS2 (las del catálogo o la `msys64` que
/// RubyInstaller deja junto a Ruby) tiene `make` y el gcc de UCRT64.
const RUBY_DEVKIT_DETECT: &str = concat!(
    "powershell:",
    msys2_roots!(),
    " $wtRuby = (Get-Command ruby.exe -ErrorAction SilentlyContinue).Source; if ($wtRuby) { $roots = @($roots) + (Join-Path (Split-Path (Split-Path $wtRuby -Parent) -Parent) 'msys64') }; if ($roots | Where-Object { (Test-Path (Join-Path $_ 'usr\\bin\\make.exe')) -and (Test-Path (Join-Path $_ 'ucrt64\\bin\\gcc.exe')) }) { exit 0 } else { exit 1 }"
);

/// Frameworks de Ruby que compilan extensiones nativas al instalarse
/// (websocket-driver, http_parser.rb, nio4r…): en Windows piden el DevKit.
const RUBY_NATIVE_GEMS: &[&str] = &[
    "framework-rails",
    "framework-jekyll",
    "framework-sidekiq",
    "framework-puma",
];

fn windows_ruby_devkit_actions() -> Vec<InstallAction> {
    vec![InstallAction::new(
        "windows-ruby-devkit",
        "Instalar el DevKit de Ruby (MSYS2 y toolchain)",
        RUBY_DEVKIT_SETUP,
    )
    .short("Instalar el DevKit (ridk install)")
    .powershell()
    .group(LANGUAGES_GROUP)
    .subgroup("Ruby · DevKit")
    .subgroup_description("make, gcc y MSYS2 para las gemas con extensiones nativas.")
    .check(Some(RUBY_DEVKIT_DETECT))
    .requires(Some("ruby"))
    .hint("Rails, Jekyll, Puma, Sidekiq y otras gemas compilan extensiones nativas con el make y el gcc de MSYS2. Usa el MSYS2 que ya haya (también el de este panel) o instala uno, y añade la toolchain UCRT64 con pacman."),
    // 15-12 (Romen: «pon y quita, no solo pon»).
    InstallAction::new(
        "windows-ruby-devkit-uninstall",
        "Desinstalar el DevKit de Ruby",
        RUBY_DEVKIT_UNINSTALL,
    )
    .short("Desinstalar el DevKit")
    .powershell()
    .group(LANGUAGES_GROUP)
    .subgroup("Ruby · DevKit")
    .verb("Desinstalar")
    .requires(Some(RUBY_DEVKIT_DETECT))
    .hint("Si el DevKit es el MSYS2 que RubyInstaller puso junto a Ruby (msys64), lo borra. Si usa un MSYS2 compartido (el de este panel u otro), no lo toca: quítalo desde su propio apartado, porque otras herramientas lo usan.")]
}

/// Quitar el DevKit: solo el `msys64` que `ridk install` dejó junto a Ruby.
/// Un MSYS2 compartido no se toca (lo usan también GCC, OCaml…).
const RUBY_DEVKIT_UNINSTALL: &str = r#"$wtRuby = (Get-Command ruby.exe -ErrorAction SilentlyContinue).Source; if (-not $wtRuby) { throw 'No se encontró Ruby.' }; $wtMsys = Join-Path (Split-Path (Split-Path $wtRuby -Parent) -Parent) 'msys64'; if (Test-Path -LiteralPath (Join-Path $wtMsys 'usr\bin\bash.exe')) { Get-Process | Where-Object { $_.Path -like "$wtMsys\*" } | Stop-Process -Force -ErrorAction SilentlyContinue; Remove-Item -LiteralPath $wtMsys -Recurse -Force; Write-Host "DevKit quitado: $wtMsys" -ForegroundColor Green } else { Write-Host 'Este Ruby usa un MSYS2 compartido como DevKit (no el suyo junto a Ruby): no se toca, porque lo usan también otras herramientas. Quítalo desde su propio apartado si ya no lo quieres.' -ForegroundColor Yellow }"#;

/// Composer no está en WinGet (solo un «Bot Framework Composer» que no tiene
/// nada que ver) y sin él fallaban los 14 frameworks de PHP del catálogo
/// («"composer" no se reconoce…», 29-11, VM nueva). Se instala como indica
/// getcomposer.org: su instalador, comprobado antes con la firma SHA-384 que
/// publican aparte, deja `composer.phar` en `<carpeta propia>\Composer` (o en
/// `%LOCALAPPDATA%\Programs\Composer`) con un `composer.bat` al lado. Esa
/// carpeta y la `vendor\bin` global (laravel, phpunit, phpstan…) van al PATH
/// del usuario.
///
/// En un bloque propio con `$ErrorActionPreference = 'Stop'`: el primer error
/// para la acción. Sin él, un fallo dentro del `try` (29-11: en Windows
/// PowerShell 5.1 `installer.sig` llega como bytes y `.Trim()` no existe) se
/// saltaba la comprobación y el instalador, y la acción seguía hasta un
/// `composer.bat` sin `composer.phar`. El bloque no deja `Stop` puesto en la
/// pestaña.
const COMPOSER_INSTALL: &str = r#"& { $ErrorActionPreference = 'Stop'; $wtPhp = (Get-Command php.exe -ErrorAction SilentlyContinue).Source; if (-not $wtPhp) { throw 'Composer necesita PHP: instálalo antes desde este panel.' }; $wtDir = if ($env:WTERMINAL_PROGRAMS) { Join-Path $env:WTERMINAL_PROGRAMS 'Composer' } else { Join-Path $env:LOCALAPPDATA 'Programs\Composer' }; New-Item -ItemType Directory -Force -Path $wtDir | Out-Null; [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor 3072; $wtSetup = Join-Path $env:TEMP ('composer-setup-' + [guid]::NewGuid().ToString() + '.php'); try { Invoke-WebRequest 'https://getcomposer.org/installer' -OutFile $wtSetup -UseBasicParsing; $wtSig = (Invoke-WebRequest 'https://composer.github.io/installer.sig' -UseBasicParsing).Content; if ($wtSig -is [byte[]]) { $wtSig = [Text.Encoding]::ASCII.GetString($wtSig) }; $wtSig = "$wtSig".Trim(); if ($wtSig -notmatch '^[0-9a-fA-F]{96}$') { throw 'No se pudo leer la firma publicada del instalador de Composer: no se ejecuta.' }; if ((Get-FileHash -LiteralPath $wtSetup -Algorithm SHA384).Hash -ne $wtSig) { throw 'El instalador de Composer no coincide con su firma publicada: no se ejecuta.' }; & $wtPhp $wtSetup --install-dir=$wtDir --filename=composer.phar; if ($LASTEXITCODE -ne 0) { throw ('El instalador de Composer terminó con el código ' + $LASTEXITCODE) } } finally { Remove-Item -LiteralPath $wtSetup -Force -ErrorAction SilentlyContinue }; if (-not (Test-Path (Join-Path $wtDir 'composer.phar'))) { throw "El instalador de Composer no dejó composer.phar en $wtDir." }; Set-Content -LiteralPath (Join-Path $wtDir 'composer.bat') -Value '@php "%~dp0composer.phar" %*' -Encoding Ascii; $wtHome = if ($env:COMPOSER_HOME) { $env:COMPOSER_HOME } else { Join-Path $env:APPDATA 'Composer' }; foreach ($wtBin in @($wtDir, (Join-Path $wtHome 'vendor\bin'))) { $wtUserPath = [Environment]::GetEnvironmentVariable('Path', 'User'); if (-not (($wtUserPath -split ';') -contains $wtBin)) { [Environment]::SetEnvironmentVariable('Path', (($wtUserPath.TrimEnd(';') + ';' + $wtBin).Trim(';')), 'User') }; if (-not (($env:Path -split ';') -contains $wtBin)) { $env:Path = $wtBin + ';' + $env:Path } }; & (Join-Path $wtDir 'composer.bat') --version }"#;

/// Quitar lo que dejó `COMPOSER_INSTALL`, y nada más.
const COMPOSER_UNINSTALL: &str = r#"$wtDirs = @(@($env:WTERMINAL_PROGRAMS | Where-Object { $_ } | ForEach-Object { Join-Path $_ 'Composer' }) + (Join-Path $env:LOCALAPPDATA 'Programs\Composer')) | Where-Object { Test-Path -LiteralPath (Join-Path $_ 'composer.phar') }; if (-not $wtDirs) { throw 'No hay un Composer instalado por WTerminal (en la carpeta propia o en %LOCALAPPDATA%\Programs\Composer): el que tienes vino por otra vía y no se toca.' }; foreach ($wtDir in $wtDirs) { Remove-Item -LiteralPath $wtDir -Recurse -Force; $wtUserPath = [Environment]::GetEnvironmentVariable('Path', 'User'); if ($wtUserPath) { [Environment]::SetEnvironmentVariable('Path', ((($wtUserPath -split ';') | Where-Object { $_ -and $_ -ne $wtDir }) -join ';'), 'User') }; $env:Path = (($env:Path -split ';') | Where-Object { $_ -ne $wtDir }) -join ';'; Write-Host "Composer quitado de $wtDir" -ForegroundColor Green }"#;

fn windows_php_composer_actions() -> Vec<InstallAction> {
    let subgroup = "PHP · Composer";
    vec![
        InstallAction::new("windows-composer", "Instalar Composer (PHP)", COMPOSER_INSTALL)
            .short("Instalar desde getcomposer.org")
            .powershell()
            .group(LANGUAGES_GROUP)
            .subgroup(subgroup)
            .subgroup_description("Gestor de dependencias de PHP; lo necesitan Laravel, Symfony, PHPUnit y el resto de frameworks de PHP.")
            .check(Some("composer"))
            .requires(Some("php"))
            .hint("Descarga el instalador oficial, comprueba su firma SHA-384 y deja composer en la carpeta propia (o en %LOCALAPPDATA%\\Programs\\Composer), en el PATH del usuario junto a la vendor\\bin global."),
        InstallAction::new("windows-composer-update", "Actualizar Composer (PHP)", "composer self-update")
            .short("Actualizar (composer self-update)")
            .powershell()
            .group(LANGUAGES_GROUP)
            .subgroup(subgroup)
            .verb("Actualizar")
            .requires(Some("composer")),
        // Lo que puso «Instalar»: su carpeta y su entrada del PATH. Los
        // paquetes globales (vendor\\bin) son tuyos y se quedan (15-12).
        InstallAction::new("windows-composer-uninstall", "Desinstalar Composer (PHP)", COMPOSER_UNINSTALL)
            .short("Desinstalar del sistema")
            .powershell()
            .group(LANGUAGES_GROUP)
            .subgroup(subgroup)
            .verb("Desinstalar")
            .requires(Some("composer"))
            .hint("Borra la carpeta de Composer que creó WTerminal y la quita del PATH. Los paquetes globales de Composer (laravel, phpunit…) y su caché se quedan."),
        InstallAction::new("windows-composer-version", "Ver versión de Composer (PHP)", "composer --version")
            .short("Ver versión instalada")
            .powershell()
            .group(LANGUAGES_GROUP)
            .subgroup(subgroup)
            .verb("Versión")
            .requires(Some("composer")),
    ]
}

/// `winget upgrade` solo reconoce instalaciones que puede asociar con su
/// catálogo. Una herramienta presente en PATH (Git instalado desde su web,
/// por ejemplo) puede no estar registrada y el comando respondería que no hay
/// ningún paquete coincidente. Se consulta primero sin mostrar esa salida:
/// si winget no la conoce, `install` hace la adopción/actualización; si ya está
/// al día, se informa sin convertir ese estado normal en un error.
fn winget_update_command(pkg: &str) -> String {
    let install = winget_install_command(pkg);
    let prepare = winget_prepare!();
    format!(
        "$wingetInstalled = winget list --id {pkg} {WINGET_QUERY_FLAGS} | Out-String; \
         if ($wingetInstalled -notmatch [regex]::Escape('{pkg}')) {{ {install} }} else {{ \
         $wingetUpdate = winget list --id {pkg} {WINGET_QUERY_FLAGS} --upgrade-available \
         --include-unknown | Out-String; if ($wingetUpdate -match [regex]::Escape('{pkg}')) {{ \
         $wtRows = @($wingetUpdate -split '\\r?\\n'); {prepare}$wtAt = @(); if ($wtPlace['{pkg}']) \
         {{ $wtAt = @('--location', $wtPlace['{pkg}']) }}; \
         winget upgrade --id {pkg} {WINGET_INSTALL_FLAGS} --include-unknown @wtAt }} else {{ \
         Write-Host '{pkg}: no hay actualizaciones disponibles.' }} }}"
    )
}

/// `--silent`: sin él, WinGet lanza el desinstalador que registró el programa
/// tal cual. Ni con él basta para un MSI que registró `MsiExec.exe /I{código}`
/// (MariaDB): WinGet abría ese asistente y se quedaba esperando a que alguien
/// pulsara «Next» (06-12, suite destructiva), y el de PostgreSQL (InstallBuilder)
/// se copiaba a sí mismo, WinGet daba ✔ al momento y su ventana se quedaba
/// esperando. Con lo que WinGet lista, se busca el programa en «Aplicaciones
/// instaladas» y se quita en silencio, elevado: con su `QuietUninstallString`
/// si la registró (R) y, si no, según su instalador: MSI `msiexec /x {código}
/// /qn`, Inno `/VERYSILENT`, InstallBuilder `--mode unattended`, NSIS `/S`
/// (QEMU). Se espera a que desaparezca de «Aplicaciones instaladas»: los que se
/// copian a sí mismos vuelven enseguida. Y después, como mucho 2 min, a que no
/// quede ningún ejecutable en su carpeta: el de PostgreSQL quita su entrada
/// antes de acabar de borrar, y la comprobación de justo después aún
/// encontraba `psql` (06-12, build 113). Si no se reconoce, con WinGet.
fn winget_uninstall_command(pkg: &str) -> String {
    let rules = quiet_uninstall_rules!();
    format!(
        r#"$wingetInstalled = winget list --id {pkg} {WINGET_QUERY_FLAGS} | Out-String;
         if ($wingetInstalled -match [regex]::Escape('{pkg}')) {{
         $isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator);
         $userInstalled = winget list --id {pkg} --scope user --accept-source-agreements --disable-interactivity | Out-String;
         if ($isAdmin -and $userInstalled -match [regex]::Escape('{pkg}')) {{
         $base = Join-Path $env:TEMP ('wsterm-winget-uninstall-' + [guid]::NewGuid().ToString());
         $script = $base + '.ps1'; $log = $base + '.log'; $result = $base + '.rc';
         $child = "& winget uninstall --id {pkg} -e --silent --accept-source-agreements --disable-interactivity *> '$log'; Set-Content -LiteralPath '$result' -Value `$LASTEXITCODE; exit `$LASTEXITCODE";
         Set-Content -LiteralPath $script -Value $child -Encoding UTF8;
         (New-Object -ComObject Shell.Application).ShellExecute('powershell.exe', ('-NoProfile -ExecutionPolicy Bypass -File "' + $script + '"'), '', 'open', 0);
         $until = (Get-Date).AddMinutes(10); while (!(Test-Path -LiteralPath $result) -and (Get-Date) -lt $until) {{ Start-Sleep -Milliseconds 250 }};
         if (Test-Path -LiteralPath $log) {{ Get-Content -LiteralPath $log }};
         if (Test-Path -LiteralPath $result) {{ $global:LASTEXITCODE = [int](Get-Content -LiteralPath $result | Select-Object -First 1) }} else {{ Write-Error 'La desinstalación de usuario no terminó dentro del tiempo esperado.'; $global:LASTEXITCODE = 1 }};
         Remove-Item -LiteralPath $script,$log,$result -Force -ErrorAction SilentlyContinue
         }} else {{
         $wtLine = ($wingetInstalled -split "`r?`n") | Where-Object {{ $_ -match [regex]::Escape('{pkg}') }} | Select-Object -First 1;
         $wtName = if ($wtLine) {{ ($wtLine.Substring(0, $wtLine.IndexOf('{pkg}'))).Trim().TrimEnd([char]0x2026).Trim() }} else {{ '' }};
         $wtEntry = $null; $wtQuiet = $null;
         if ($wtName.Length -ge 3) {{ $wtEntry = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*','HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*','HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*' -ErrorAction SilentlyContinue | Where-Object {{ "$($_.DisplayName)".StartsWith($wtName) -and ($_.UninstallString -or $_.QuietUninstallString) }} | Select-Object -First 1 }};
         if ($wtEntry) {{
         $wtU = "$($wtEntry.UninstallString)";
         {rules}
         }};
         if ($wtQuiet) {{
         Write-Host "$wtName se quita en silencio: $wtQuiet";
         $wtRun = Start-Process cmd.exe -ArgumentList '/d', '/s', '/c', ('"' + $wtQuiet + '"') -Verb RunAs -Wait -PassThru -WindowStyle Hidden;
         $wtKey = $wtEntry.PSPath; $wtUntil = (Get-Date).AddMinutes(10); $wtLoc = "$($wtEntry.InstallLocation)".Trim().Trim('"');
         while ((Test-Path -LiteralPath $wtKey) -and (Get-Date) -lt $wtUntil) {{ Start-Sleep -Seconds 2 }};
         if ($wtLoc -and (Test-Path -LiteralPath $wtLoc)) {{ $wtFilesUntil = (Get-Date).AddMinutes(2); while ((Get-ChildItem -LiteralPath $wtLoc -Recurse -Filter *.exe -ErrorAction SilentlyContinue | Select-Object -First 1) -and (Get-Date) -lt $wtFilesUntil) {{ Start-Sleep -Seconds 2 }} }};
         if (Test-Path -LiteralPath $wtKey) {{ Write-Host "$wtName sigue en Aplicaciones instaladas (código $($wtRun.ExitCode))."; $global:LASTEXITCODE = if ($wtRun.ExitCode) {{ $wtRun.ExitCode }} else {{ 1 }} }} else {{ $global:LASTEXITCODE = 0 }};
         if ($wtRun.ExitCode -eq 3010) {{ Write-Host 'Windows pide reiniciar para terminar de quitarlo.' }}
         }} else {{ winget uninstall --id {pkg} -e --silent --accept-source-agreements --disable-interactivity }}
         }}
         }} else {{ Write-Host '{pkg}: no está registrado en winget; no se ha desinstalado.' }}"#
    )
}

/// Las cuatro acciones de una herramienta de Windows: instalar (solo si
/// falta), y actualizar, desinstalar y ver versión (solo si ya está).
/// El paquete de WinGet trae solo elan: sin una versión elegida, `lean` termina
/// con «no default toolchain configured». La descarga empieza con el primer
/// `lean`. Sin la carpeta `toolchains` ya creada, elan repite un aviso por cada
/// lectura.
const LEAN_TOOLCHAIN_SETUP: &str = "if ($LASTEXITCODE -eq 0) { $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User') + ';' + $env:Path; $wtElan = if ($env:ELAN_HOME) { $env:ELAN_HOME } else { Join-Path $env:USERPROFILE '.elan' }; New-Item -ItemType Directory -Force (Join-Path $wtElan 'toolchains') | Out-Null; elan default stable; if ($LASTEXITCODE -eq 0) { lean --version } }";

/// Las versiones descargadas se quitan con elan antes que él: después no queda
/// quien las borre.
const LEAN_TOOLCHAINS_REMOVE: &str = "if (Get-Command elan -ErrorAction SilentlyContinue) { elan toolchain list | ForEach-Object { ($_ -split ' ')[0] } | Where-Object { $_ -match '^[\\w.-]+[/:]' } | ForEach-Object { elan toolchain uninstall $_ } }";

/// La toolchain de Swift 6.x carga `mimalloc-redirect.dll`, que no arranca en
/// un Windows 11 24H2 al día (ucrtbase 10.0.26100.8521): `swift` y su `clang`
/// salían con 0xC0000142 y 0xC0000409 (28-11, VM nueva). Con
/// `MIMALLOC_DISABLE_REDIRECT=1` funcionan; se fija para el usuario, si no la
/// tiene ya, y para esta sesión.
const SWIFT_MIMALLOC_SETUP: &str = "if ($LASTEXITCODE -eq 0) { if (-not [Environment]::GetEnvironmentVariable('MIMALLOC_DISABLE_REDIRECT', 'User')) { [Environment]::SetEnvironmentVariable('MIMALLOC_DISABLE_REDIRECT', '1', 'User'); Write-Host 'Swift: MIMALLOC_DISABLE_REDIRECT=1 en tus variables de usuario (su mimalloc-redirect no arranca en este Windows). Las pestañas y programas ya abiertos la ven al reiniciarlos.' }; $env:MIMALLOC_DISABLE_REDIRECT = '1' }";

fn windows_tool_actions(tool: &WindowsTool, t: &Translator) -> Vec<InstallAction> {
    let detect = if tool.no_detect || tool.cmd.is_empty() {
        Some(format!("winget:{}|__package__", tool.pkg))
    } else if tool.detect.is_none() {
        // WinGet registra correctamente muchas instalaciones por usuario,
        // aunque su ejecutable no haya quedado en el PATH heredado por la
        // aplicación (WindowsApps, enlaces de WinGet o aplicaciones que solo
        // exponen una GUI). La sonda interna conserva primero la comprobación
        // del ejecutable y usa `winget list` como respaldo.
        Some(format!("winget:{}|{}", tool.pkg, tool.cmd))
    } else {
        tool.detect
            .map(str::to_string)
            .or_else(|| Some(tool.cmd.to_string()))
    };
    // Nombres como "VLC (audio y vídeo)" llevan una coletilla descriptiva que
    // sí se traduce; el nombre propio de dentro, no.
    let label = tool_label(tool.label_key, tool.label, t);
    // `subgroup` agrupa en el panel las cuatro acciones de una misma
    // herramienta; `short_label` es cómo se lee dentro de ese subgrupo, donde
    // repetir el nombre en cada línea sobra.
    let subgroup = label.clone();
    let install_command = if tool.install_id == "winget-ruby" {
        ruby_install_command()
    } else if tool.install_id == "winget-gsudo" {
        format!("{}; {GSUDO_REPAIR}", winget_install_command(tool.pkg))
    } else if tool.install_id == "winget-php" {
        format!("{}; {PHP_INI_SETUP}", winget_install_command(tool.pkg))
    } else if tool.install_id == "winget-racket" {
        format!(
            "{}; if ($LASTEXITCODE -ne 0) {{ Write-Host 'WinGet no pudo instalar Racket; se usa el instalador oficial de download.racket-lang.org.'; {RACKET_OFFICIAL_INSTALL} }}",
            winget_install_command(tool.pkg)
        )
    } else if tool.install_id == "winget-swift" {
        format!(
            "{}; {SWIFT_MIMALLOC_SETUP}",
            winget_install_command(tool.pkg)
        )
    } else if tool.install_id == "winget-lean" {
        format!(
            "{}; {LEAN_TOOLCHAIN_SETUP}",
            winget_install_command(tool.pkg)
        )
    } else if let Some(choco_pkg) = tool.choco_fallback {
        let fallback = chocolatey_install_command(choco_pkg);
        // El mensaje nombra la herramienta (antes decía siempre PostgreSQL 18).
        let name = tool.label.replace('\'', "''");
        format!(
            "{}; if ($LASTEXITCODE -ne 0) {{ Write-Host 'WinGet no pudo instalar {name}; se prueba Chocolatey.'; {} }}",
            winget_install_command(tool.pkg), fallback
        )
    } else {
        winget_install_command(tool.pkg)
    };

    let mut actions = vec![
        InstallAction::new(
            tool.install_id,
            t.tp(
                "action.install",
                &[("tool", label.clone()), ("source", "winget".to_string())],
                "Instalar {tool} ({source})",
            ),
            install_command,
        )
        .short(t.tp(
            "action.installShort",
            &[("source", "winget".to_string())],
            "Instalar con {source}",
        ))
        .subgroup(&subgroup)
        .powershell()
        .group(tool.group)
        .check(detect.as_deref()),
        InstallAction::new(
            format!("{}-update", tool.install_id),
            t.tp(
                "action.update",
                &[("tool", label.clone())],
                "Actualizar {tool}",
            ),
            winget_update_command(tool.pkg),
        )
        .short(t.t("action.updateShort", "Actualizar a la última versión"))
        .subgroup(&subgroup)
        .powershell()
        .group(tool.group)
        .verb("Actualizar")
        .requires(detect.as_deref()),
        InstallAction::new(
            format!("{}-uninstall", tool.install_id),
            t.tp(
                "action.uninstall",
                &[("tool", label.clone())],
                "Desinstalar {tool}",
            ),
            if tool.install_id == "winget-lean" {
                format!(
                    "{LEAN_TOOLCHAINS_REMOVE}; {}",
                    winget_uninstall_command(tool.pkg)
                )
            } else {
                winget_uninstall_command(tool.pkg)
            },
        )
        .short(t.t("action.uninstallShort", "Desinstalar del sistema"))
        .subgroup(&subgroup)
        .powershell()
        .group(tool.group)
        .verb("Desinstalar")
        .requires(detect.as_deref())
        .hint(
            "Elimina la herramienta del sistema. El comando se escribe en la \
             terminal: revísalo antes de confirmarlo.",
        ),
    ];
    if let Some(hint) = tool.hint {
        actions[0] = actions[0].clone().hint(hint);
    }

    let verify = tool.verify.map(str::to_string).or_else(|| {
        tool.no_detect
            .then(|| format!("winget list --id {} {WINGET_QUERY_FLAGS}", tool.pkg))
    });
    if let Some(verify) = verify {
        let (label_key, label_fallback, short_key, short_fallback, verb) = if tool.no_detect {
            (
                "action.check",
                "Comprobar si {tool} está instalado",
                "action.checkShort",
                "Comprobar si está instalado",
                "Comprobar",
            )
        } else {
            (
                "action.version",
                "Ver versión de {tool}",
                "action.versionShort",
                "Ver versión instalada",
                "Versión",
            )
        };
        actions.push(
            InstallAction::new(
                format!("{}-version", tool.install_id),
                t.tp(label_key, &[("tool", label.clone())], label_fallback),
                verify,
            )
            .short(t.t(short_key, short_fallback))
            .subgroup(&subgroup)
            .powershell()
            .group(tool.group)
            .verb(verb)
            .requires(detect.as_deref()),
        );
    }
    actions
}

// ---- Herramientas de Linux y macOS ----

// La tabla de gestores, cómo se piden permisos y qué hacer en un sistema de
// solo lectura viven en `system_profile`: aquí solo se consultan.
use super::system_profile::{PkgCommands, ReadOnlySystem, BREW_COMMANDS};

fn linux_pkg_commands(pkg_manager: &str) -> Option<&'static PkgCommands> {
    super::system_profile::manager(pkg_manager).map(|manager| &manager.commands)
}

/// Herramienta con ciclo de vida completo sobre un gestor de paquetes.
/// `pkgs` da el nombre del paquete por gestor, con `default` como respaldo;
/// las de macOS usan una única entrada `default` porque brew es el único.
struct PkgTool {
    id: &'static str,
    label_key: Option<&'static str>,
    label: &'static str,
    cmd: &'static str,
    pkgs: &'static [(&'static str, &'static str)],
    /// Paquete alternativo del AUR para Arch cuando no existe equivalente en
    /// los repositorios oficiales. No es un respaldo silencioso de `pkgs`:
    /// requiere un ayudante AUR detectado explícitamente.
    aur_package: Option<&'static str>,
    verify: Option<&'static str>,
    group: &'static str,
    /// Medio sistema depende de él: su desinstalación no se automatiza.
    core: bool,
    hint: Option<&'static str>,
    /// Complemento de esa shell: dentro de WSL solo se ofrece en las distros
    /// que la tienen.
    requires_shell: Option<&'static str>,
}

const fn pkg(
    id: &'static str,
    label: &'static str,
    cmd: &'static str,
    pkgs: &'static [(&'static str, &'static str)],
    verify: Option<&'static str>,
    group: &'static str,
) -> PkgTool {
    PkgTool {
        id,
        label_key: None,
        label,
        cmd,
        pkgs,
        aur_package: None,
        verify,
        group,
        core: false,
        hint: None,
        requires_shell: None,
    }
}

impl PkgTool {
    /// El paquete para ESTE gestor, o el de respaldo. Una tabla sin `default`
    /// y sin entrada para el gestor no tiene paquete que instalar, y una
    /// entrada vacía (`("apt", "")`) dice que ese gestor no lo tiene aunque
    /// haya `default`: así no se ofrece un «Instalar» que siempre falla.
    fn package_for(&self, pkg_manager: &str) -> Option<&'static str> {
        // La columna del gestor, la de su familia (rpm-ostree lee la de dnf)
        // y `default`. La primera que exista manda, aunque esté vacía.
        super::system_profile::name_keys(pkg_manager)
            .into_iter()
            .find_map(|key| self.pkgs.iter().find(|(name, _)| *name == key))
            .map(|(_, package)| *package)
            .filter(|package| !package.is_empty())
    }
}

#[rustfmt::skip]
static LINUX_TOOLS: Lazy<Vec<PkgTool>> = Lazy::new(|| vec![
    // bash está siempre instalado, pero eso no quita que se quiera ver su
    // versión o actualizarlo: sin esta entrada el apartado Shells solo ofrecía
    // acciones de las shells que NO estaban.
    PkgTool { core: true, ..pkg("pkg-bash", "bash", "bash", &[("default", "bash")], Some("bash --version"), SHELLS_GROUP) },
    pkg("pkg-zsh",    "zsh",    "zsh",     &[("default", "zsh")],    Some("zsh --version"),    SHELLS_GROUP),
    pkg("pkg-fish",   "fish",   "fish",    &[("default", "fish")],   Some("fish --version"),   SHELLS_GROUP),
    PkgTool {
        requires_shell: Some("zsh"),
        hint: Some(ZSH_PLUGIN_HINT),
        ..pkg("pkg-zsh-autosuggestions", "zsh-autosuggestions · sugerencias del historial en zsh", crate::terminal::shell_assist::ZSH_AUTOSUGGESTIONS.marker, &[("default", "zsh-autosuggestions")], None, SHELLS_GROUP)
    },
    PkgTool {
        requires_shell: Some("zsh"),
        hint: Some(ZSH_PLUGIN_HINT),
        ..pkg("pkg-zsh-syntax-highlighting", "zsh-syntax-highlighting · colores en zsh", crate::terminal::shell_assist::ZSH_SYNTAX_HIGHLIGHTING.marker, &[("default", "zsh-syntax-highlighting")], None, SHELLS_GROUP)
    },
    pkg("pkg-nushell", "Nushell", "nu", &[("brew", "nushell"), ("pacman", "nushell")], Some("nu --version"), SHELLS_GROUP),
    pkg("pkg-xonsh", "Xonsh", "xonsh", &[("default", "xonsh")], Some("xonsh --version"), SHELLS_GROUP),
    pkg("pkg-elvish", "Elvish", "elvish", &[("default", "elvish")], Some("elvish --version"), SHELLS_GROUP),
    pkg("pkg-git",    "Git",    "git",     &[("default", "git")],    Some("git --version"),    TOOLS_GROUP),
    pkg("pkg-git-lfs", "Git LFS", "git-lfs", &[("default", "git-lfs")], Some("git lfs version"), TOOLS_GROUP),
    pkg("pkg-ollama", "Ollama · modelos de IA locales", "ollama", &[("brew", "ollama"), ("pacman", "ollama"), ("dnf", "ollama"), ("zypper", "ollama")], Some("ollama --version"), AI_GROUP),
    pkg("pkg-gh", "GitHub CLI", "gh", &[("brew", "gh"), ("apt", "gh"), ("dnf", "gh"), ("pacman", "github-cli"), ("zypper", "gh"), ("apk", "github-cli")], Some("gh --version"), TOOLS_GROUP),
    pkg("pkg-ripgrep", "ripgrep", "rg", &[("default", "ripgrep")], Some("rg --version"), TOOLS_GROUP),
    pkg("pkg-fzf", "fzf", "fzf", &[("default", "fzf")], Some("fzf --version"), TOOLS_GROUP),
    pkg("pkg-fd", "fd", "fd", &[("brew", "fd"), ("dnf", "fd-find"), ("pacman", "fd"), ("zypper", "fd"), ("apk", "fd")], Some("fd --version"), TOOLS_GROUP),
    pkg("pkg-bat", "bat", "bat", &[("brew", "bat"), ("dnf", "bat"), ("pacman", "bat"), ("zypper", "bat"), ("apk", "bat")], Some("bat --version"), TOOLS_GROUP),
    pkg("pkg-eza", "eza", "eza", &[("brew", "eza"), ("apt", "eza"), ("dnf", "eza"), ("pacman", "eza"), ("zypper", "eza"), ("apk", "eza")], Some("eza --version"), TOOLS_GROUP),
    pkg("pkg-just", "just", "just", &[("brew", "just"), ("apt", "just"), ("dnf", "just"), ("pacman", "just"), ("zypper", "just"), ("apk", "just")], Some("just --version"), TOOLS_GROUP),
    pkg("pkg-jq", "jq · JSON", "jq", &[("default", "jq")], Some("jq --version"), TOOLS_GROUP),
    pkg("pkg-yq", "yq · YAML", "yq", &[("default", "yq"), ("apt", "yq"), ("pacman", "yq")], Some("yq --version"), TOOLS_GROUP),
    pkg("pkg-gcc", "C/C++ · GCC y herramientas de compilación", "gcc", &[("brew", "gcc"), ("apt", "build-essential"), ("pacman", "base-devel"), ("dnf", "gcc gcc-c++ make"), ("zypper", "gcc gcc-c++ make"), ("apk", "build-base")], Some("gcc --version; g++ --version"), LANGUAGES_GROUP),
    pkg("pkg-clang", "C/C++ · Clang/LLVM", "clang", &[("brew", "llvm"), ("default", "clang"), ("pacman", "clang")], Some("clang --version; clang++ --version"), LANGUAGES_GROUP),
    pkg("pkg-cmake", "C/C++ · CMake", "cmake", &[("default", "cmake")], Some("cmake --version"), LANGUAGES_GROUP),
    pkg("pkg-nasm", "Ensamblador · NASM", "nasm", &[("default", "nasm")], Some("nasm -version"), LANGUAGES_GROUP),
    pkg("pkg-yasm", "Ensamblador · YASM", "yasm", &[("default", "yasm")], Some("yasm --version"), LANGUAGES_GROUP),
    pkg("pkg-binutils", "Ensamblador · GNU binutils", "as", &[("default", "binutils")], Some("as --version"), LANGUAGES_GROUP),
    pkg("pkg-gfortran", "Fortran · GNU", "gfortran", &[("default", "gfortran"), ("pacman", "gcc-fortran")], Some("gfortran --version"), LANGUAGES_GROUP),
    pkg("pkg-haxe", "Haxe", "haxe", &[("default", "haxe")], Some("haxe --version"), LANGUAGES_GROUP),
    // Instalación real en Ubuntu 26.04 (WSL, 02-12): `guile` es un paquete
    // virtual («You should explicitly select one to install») y apt falla;
    // guile-3.0 trae /usr/bin/guile. Deno, Bun, Dart, sbt, Bazel (solo el
    // bazel-bootstrap 4.2.3 de 2021), Julia, DuckDB y kubectl no están en los
    // repositorios de Ubuntu ni de Debian: con `("apt", "")` no se ofrecen allí.
    pkg("pkg-guile", "Scheme · Guile", "guile", &[("default", "guile"), ("apt", "guile-3.0")], Some("guile --version"), LANGUAGES_GROUP),
    pkg("pkg-sbcl", "Common Lisp · SBCL", "sbcl", &[("default", "sbcl")], Some("sbcl --version"), LANGUAGES_GROUP),
    pkg("pkg-tcl", "Tcl", "tclsh", &[("brew", "tcl-tk"), ("default", "tcl")], Some("tclsh <<< 'puts [info patchlevel]'"), LANGUAGES_GROUP),
    pkg("pkg-octave", "GNU Octave", "octave", &[("default", "octave")], Some("octave --version"), LANGUAGES_GROUP),
    pkg("pkg-maxima", "Maxima", "maxima", &[("default", "maxima")], Some("maxima --version"), LANGUAGES_GROUP),
    pkg("pkg-swipl", "Prolog · SWI", "swipl", &[("default", "swi-prolog")], Some("swipl --version"), LANGUAGES_GROUP),
    PkgTool { aur_package: Some("gforth"), ..pkg("pkg-gforth", "Forth · Gforth", "gforth", &[("brew", "gforth")], Some("gforth --version"), LANGUAGES_GROUP) },
    // .NET 10, la LTS vigente: el 8 dejó de tener soporte el 10-11-2026 y las
    // herramientas del catálogo ya solo se publican para net10.0.
    pkg("pkg-dotnet-sdk", "C#/F# · .NET SDK", "dotnet", &[("brew", "dotnet"), ("apt", "dotnet-sdk-10.0"), ("pacman", "dotnet-sdk"), ("dnf", "dotnet-sdk-10.0"), ("zypper", "dotnet-sdk-10.0")], Some("dotnet --info"), LANGUAGES_GROUP),
    PkgTool { label_key: Some("tool.nodeNpm"), ..pkg("pkg-node", "Node.js + npm", "node", &[("brew", "node"), ("default", "nodejs npm")], Some("node -v; npm -v"), LANGUAGES_GROUP) },
    pkg("pkg-typescript", "TypeScript + ts-node", "tsc", &[("brew", "typescript"), ("default", "node-typescript"), ("apt", "node-typescript"), ("dnf", "typescript"), ("pacman", "typescript"), ("zypper", "node-typescript"), ("apk", "typescript")], Some("tsc --version"), LANGUAGES_GROUP),
    pkg("pkg-deno", "Deno", "deno", &[("default", "deno"), ("apt", "")], Some("deno --version"), LANGUAGES_GROUP),
    pkg("pkg-bun", "Bun", "bun", &[("default", "bun"), ("apt", "")], Some("bun --version"), LANGUAGES_GROUP),
    pkg("pkg-kotlin", "Kotlin", "kotlinc", &[("default", "kotlin")], Some("kotlinc -version"), LANGUAGES_GROUP),
    // El paquete AUR `scala3` instala el launcher con ese mismo nombre en
    // Arch; no crea el alias histórico `/usr/bin/scala`. Usar el binario
    // real evita que el panel vuelva a ofrecer instalarlo después de una
    // instalación correcta.
    PkgTool { aur_package: Some("scala3"), ..pkg("pkg-scala", "Scala", "scala3", &[("brew", "")], Some("scala3 -version"), LANGUAGES_GROUP) },
    pkg("pkg-dart", "Dart", "dart", &[("brew", ""), ("default", "dart"), ("apt", "")], Some("dart --version"), LANGUAGES_GROUP),
    pkg("pkg-zig", "Zig", "zig", &[("default", "zig")], Some("zig version"), LANGUAGES_GROUP),
    pkg("pkg-nim", "Nim", "nim", &[("default", "nim")], Some("nim --version"), LANGUAGES_GROUP),
    pkg("pkg-crystal", "Crystal", "crystal", &[("default", "crystal")], Some("crystal --version"), LANGUAGES_GROUP),
    PkgTool { aur_package: Some("swift-bin"), ..pkg("pkg-swift", "Swift", "swift", &[("brew", "swift")], Some("swift --version"), LANGUAGES_GROUP) },
    pkg("pkg-maven", "Java · Maven", "mvn", &[("default", "maven")], Some("mvn --version"), LANGUAGES_GROUP),
    pkg("pkg-gradle", "JVM · Gradle", "gradle", &[("default", "gradle")], Some("gradle --version"), LANGUAGES_GROUP),
    pkg("pkg-ant", "Java · Ant", "ant", &[("default", "ant")], Some("ant -version"), LANGUAGES_GROUP),
    pkg("pkg-sbt", "Scala · sbt", "sbt", &[("default", "sbt"), ("apt", "")], Some("sbt --version"), LANGUAGES_GROUP),
    pkg("pkg-bazel", "C/C++ · Bazel", "bazel", &[("default", "bazel"), ("apt", "")], Some("bazel --version"), LANGUAGES_GROUP),
    pkg("pkg-ninja", "C/C++ · Ninja", "ninja", &[("brew", "ninja"), ("default", "ninja-build"), ("pacman", "ninja")], Some("ninja --version"), LANGUAGES_GROUP),
    pkg("pkg-meson", "C/C++ · Meson", "meson", &[("default", "meson")], Some("meson --version"), LANGUAGES_GROUP),
    pkg("pkg-clang-tidy", "C/C++ · clang-tidy", "clang-tidy", &[("brew", "llvm"), ("default", "clang-tools-extra"), ("apt", "clang-tidy"), ("pacman", "clang")], Some("clang-tidy --version"), LANGUAGES_GROUP),
    pkg("pkg-gdb", "C/C++ · GDB", "gdb", &[("default", "gdb")], Some("gdb --version"), LANGUAGES_GROUP),
    pkg("pkg-lldb", "C/C++ · LLDB", "lldb", &[("default", "lldb")], Some("lldb --version"), LANGUAGES_GROUP),
    pkg("pkg-valgrind", "C/C++ · Valgrind", "valgrind", &[("default", "valgrind")], Some("valgrind --version"), LANGUAGES_GROUP),
    pkg("pkg-python", "Python", "python3", &[("brew", "python"), ("default", "python3"), ("pacman", "python")], Some("python3 --version"), LANGUAGES_GROUP),
    pkg("pkg-ruby",   "Ruby",   "ruby",    &[("default", "ruby"), ("apt", "ruby-full")], Some("ruby -v"), LANGUAGES_GROUP),
    PkgTool {
        label_key: Some("tool.java"),
        hint: Some("El JDK incluye jshell, el REPL de Java que aparece en el selector de entorno."),
        ..pkg("pkg-java", "Java (JDK)", "javac",
            &[("brew", "openjdk"), ("default", "java-openjdk-devel"), ("apt", "default-jdk"), ("dnf", "java-latest-openjdk-devel"), ("pacman", "jdk-openjdk"), ("apk", "openjdk17-jdk")],
            Some("javac -version"), LANGUAGES_GROUP)
    },
    pkg("pkg-php",    "PHP",    "php",     &[("brew", "php"), ("default", "php-cli"), ("pacman", "php"), ("zypper", "php8")], Some("php -v"), LANGUAGES_GROUP),
    // Sin Composer no se instala ningún framework de PHP del catálogo (29-11).
    pkg("pkg-composer", "PHP · Composer", "composer", &[("default", "composer"), ("zypper", "php-composer2")], Some("composer --version"), LANGUAGES_GROUP),
    pkg("pkg-go",     "Go",     "go",      &[("brew", "go"), ("default", "golang"), ("pacman", "go"), ("zypper", "go")], Some("go version"), LANGUAGES_GROUP),
    pkg("pkg-rust",   "Rust",   "rustc",   &[("brew", "rust"), ("default", "rust cargo"), ("apt", "rustc cargo"), ("pacman", "rust")], Some("rustc --version; cargo --version"), LANGUAGES_GROUP),
    pkg("pkg-perl",   "Perl",   "perl",    &[("default", "perl")],   Some("perl -v"),          LANGUAGES_GROUP),
    pkg("pkg-lua",    "Lua",    "lua",     &[("default", "lua"), ("apt", "lua5.4"), ("zypper", "lua54")], Some("lua -v"), LANGUAGES_GROUP),
    pkg("pkg-julia",  "Julia",  "julia",   &[("default", "julia"), ("apt", "")], Some("julia --version"), LANGUAGES_GROUP),
    pkg("pkg-r",      "R",      "R",       &[("brew", "r"), ("default", "r-base"), ("pacman", "r"), ("dnf", "R")], Some("R --version"), LANGUAGES_GROUP),
    pkg("pkg-erlang", "Erlang", "erl",     &[("default", "erlang")], Some("erl -noshell -eval 'halt().'"), LANGUAGES_GROUP),
    pkg("pkg-elixir", "Elixir", "iex",     &[("default", "elixir")], Some("elixir --version"), LANGUAGES_GROUP),
    pkg("pkg-ocaml",  "OCaml",  "ocaml",   &[("default", "ocaml")], Some("ocaml -version"), LANGUAGES_GROUP),
    pkg("pkg-racket", "Racket", "racket",  &[("brew", "minimal-racket"), ("default", "racket")], Some("racket --version"), LANGUAGES_GROUP),
    // El paquete `clojure` de Debian y Ubuntu trae `clojure`, no `clj` (que es
    // de las herramientas oficiales, como el de Arch): con `clj`, en Ubuntu se
    // instalaba bien y seguía saliendo «Instalar» (03-12). Su lanzador tampoco
    // entiende `-Sdescribe`, de ahí la segunda forma de ver la versión.
    pkg("pkg-clojure","Clojure","clojure", &[("default", "clojure")], Some("clojure -Sdescribe 2>/dev/null || clojure -e '(println (clojure-version))'"), LANGUAGES_GROUP),
    pkg("pkg-haskell","Haskell · GHCi", "ghci", &[("default", "ghc")], Some("ghc --version"), LANGUAGES_GROUP),
    pkg("pkg-sqlite", "SQLite", "sqlite3", &[("brew", "sqlite"), ("default", "sqlite3")], Some("sqlite3 --version"), LANGUAGES_GROUP),
    PkgTool { hint: Some(MYSQL_MARIADB_HINT), ..pkg("pkg-mariadb", "MariaDB + InnoDB", "mariadb", &[("brew", "mariadb"), ("apt", "mariadb-client"), ("dnf", "mariadb"), ("pacman", "mariadb"), ("zypper", "mariadb"), ("apk", "mariadb")], Some("mariadb --version"), LANGUAGES_GROUP) },
    PkgTool { hint: Some(MYSQL_MARIADB_HINT), ..pkg("pkg-mysql", "MySQL + InnoDB", "mysql", &[("brew", "mysql"), ("apt", "default-mysql-client"), ("dnf", "mysql"), ("pacman", "mariadb"), ("zypper", "mysql-client"), ("apk", "mysql-client")], Some("mysql --version"), LANGUAGES_GROUP) },
    pkg("pkg-postgresql", "PostgreSQL + psql", "psql", &[("brew", "postgresql"), ("default", "postgresql"), ("apt", "postgresql-client"), ("dnf", "postgresql"), ("pacman", "postgresql"), ("zypper", "postgresql"), ("apk", "postgresql-client")], Some("psql --version"), LANGUAGES_GROUP),
    pkg("pkg-duckdb", "DuckDB", "duckdb", &[("default", "duckdb"), ("apt", "")], Some("duckdb --version"), LANGUAGES_GROUP),
    PkgTool { aur_package: Some("mongosh-bin"), ..pkg("pkg-mongosh", "MongoDB · mongosh", "mongosh", &[("brew", "mongosh")], Some("mongosh --version"), LANGUAGES_GROUP) },
    pkg("pkg-redis-cli", "Redis · redis-cli", "redis-cli", &[("default", "redis"), ("pacman", "valkey")], Some("redis-cli --version"), LANGUAGES_GROUP),
    pkg("pkg-openvpn", "OpenVPN", "openvpn", &[("default", "openvpn")], Some("openvpn --version"), SSH_GROUP),
    pkg("pkg-wireguard", "WireGuard", "wg", &[("default", "wireguard-tools")], Some("wg --version"), SSH_GROUP),
    pkg("pkg-kubectl", "Kubernetes · kubectl", "kubectl", &[("brew", "kubernetes-cli"), ("pacman", "kubectl"), ("dnf", "kubernetes-client"), ("zypper", "kubectl"), ("apk", "kubectl")], Some("kubectl version --client"), DOCKER_GROUP),
    pkg("pkg-helm", "Kubernetes · Helm", "helm", &[("brew", "helm"), ("pacman", "helm"), ("dnf", "helm"), ("zypper", "helm"), ("apk", "helm")], Some("helm version --short"), DOCKER_GROUP),
    pkg("pkg-k9s", "Kubernetes · k9s (interactivo)", "k9s", &[("brew", "k9s"), ("pacman", "k9s")], Some("k9s version --short"), DOCKER_GROUP),
    pkg("pkg-podman", "Podman", "podman", &[("default", "podman")], Some("podman --version"), DOCKER_GROUP),
    pkg("pkg-tailscale", "Tailscale", "tailscale", &[("brew", "tailscale"), ("pacman", "tailscale"), ("apk", "tailscale")], Some("tailscale version"), SSH_GROUP),
]);

/// Ejecutables que una distro WSL debe sondear para poder reutilizar este
/// catálogo. WSL no debe tener una lista paralela de lenguajes y herramientas:
/// cuando Linux incorpora una entrada, Windows la ve automáticamente dentro
/// de la distro Linux. `paru` y `yay` no son herramientas del catálogo de
/// usuario; se incluyen aparte porque habilitan los paquetes AUR.
pub fn linux_tool_executables() -> Vec<String> {
    let mut executables: Vec<String> = LINUX_TOOLS
        .iter()
        .map(|tool| tool.cmd.to_string())
        .chain(
            ["paru", "yay", "npm", "cargo", "g++", "clang++"]
                .into_iter()
                .map(str::to_string),
        )
        .filter(|executable| !executable.is_empty())
        .collect();
    executables.sort_unstable();
    executables.dedup();
    executables
}

#[rustfmt::skip]
static LINUX_VIEWERS: Lazy<Vec<PkgTool>> = Lazy::new(|| vec![
    PkgTool { label_key: Some("tool.viewerImageLinux"), ..pkg("viewer-image",    "Eye of GNOME (imágenes)", "eog",   &[("brew", ""), ("default", "eog")],    None,                  VIEWER_GROUP) },
    PkgTool { label_key: Some("tool.viewerMedia"),      ..pkg("viewer-media",    "VLC (audio y vídeo)",     "vlc",   &[("brew", ""), ("default", "vlc")],    Some("vlc --version"), VIEWER_GROUP) },
    PkgTool { label_key: Some("tool.viewerDocument"),   ..pkg("viewer-document", "Evince (PDF)",            "evince",&[("brew", ""), ("default", "evince")], None,                  VIEWER_GROUP) },
    PkgTool { label_key: Some("tool.viewerArchive"),    ..pkg("viewer-archive",  "p7zip (comprimidos)",     "7z",    &[("default", "p7zip"), ("apt", "p7zip-full"), ("pacman", "7zip")], Some("7z i"), VIEWER_GROUP) },
]);

/// Gestores de archivos gráficos. Solo hacen falta en Linux: Windows y macOS
/// traen el suyo y nunca se puede quedar el sistema sin ninguno. Se ofrecen
/// para abrir una carpeta basta con tener uno y no conviene convertir una
/// elección simple en una lista de instaladores. Los
/// ids coinciden con los de `FILE_MANAGERS` en `file_viewers`.
#[rustfmt::skip]
static FILE_MANAGER_TOOLS: Lazy<Vec<PkgTool>> = Lazy::new(|| vec![
    pkg("viewer-files-dolphin", "Dolphin (KDE)",          "dolphin", &[("brew", ""), ("default", "dolphin")], Some("dolphin --version"), VIEWER_GROUP),
]);

/// macOS: mismo ciclo de vida sobre Homebrew. Los identificadores de instalar
/// se conservan porque `command_not_found` los referencia.
#[rustfmt::skip]
static MAC_TOOLS: Lazy<Vec<PkgTool>> = Lazy::new(|| vec![
    // macOS trae bash 3.2 de 2007 por licencia; brew instala uno actual.
    PkgTool { core: true, ..pkg("brew-bash", "bash", "bash", &[("default", "bash")], Some("bash --version"), SHELLS_GROUP) },
    pkg("brew-zsh",    "zsh",           "zsh",     &[("default", "zsh")],    Some("zsh --version"),    SHELLS_GROUP),
    pkg("brew-fish",   "fish",          "fish",    &[("default", "fish")],   Some("fish --version"),   SHELLS_GROUP),
    pkg("brew-git",    "Git",           "git",     &[("default", "git")],    Some("git --version"),    TOOLS_GROUP),
    pkg("brew-node",   "Node.js",       "node",    &[("default", "node")],   Some("node -v; npm -v"),  LANGUAGES_GROUP),
    pkg("brew-python", "Python",        "python3", &[("default", "python")], Some("python3 --version"), LANGUAGES_GROUP),
    pkg("brew-ruby",   "Ruby",          "ruby",    &[("default", "ruby")],   Some("ruby -v"),          LANGUAGES_GROUP),
    PkgTool { label_key: Some("tool.java"), ..pkg("brew-java", "Java (JDK)", "javac", &[("default", "openjdk")], Some("javac -version"), LANGUAGES_GROUP) },
    pkg("brew-maven", "Java · Maven", "mvn", &[("default", "maven")], Some("mvn --version"), LANGUAGES_GROUP),
    pkg("brew-gradle", "JVM · Gradle", "gradle", &[("default", "gradle")], Some("gradle --version"), LANGUAGES_GROUP),
    pkg("brew-ant", "Java · Ant", "ant", &[("default", "ant")], Some("ant -version"), LANGUAGES_GROUP),
    pkg("brew-bazel", "C/C++ · Bazel", "bazel", &[("default", "bazel")], Some("bazel --version"), LANGUAGES_GROUP),
    pkg("brew-ninja", "C/C++ · Ninja", "ninja", &[("default", "ninja")], Some("ninja --version"), LANGUAGES_GROUP),
    pkg("brew-meson", "C/C++ · Meson", "meson", &[("default", "meson")], Some("meson --version"), LANGUAGES_GROUP),
    pkg("brew-php",    "PHP",           "php",     &[("default", "php")],    Some("php -v"),           LANGUAGES_GROUP),
    pkg("brew-composer", "PHP · Composer", "composer", &[("default", "composer")], Some("composer --version"), LANGUAGES_GROUP),
    pkg("brew-go",     "Go",            "go",      &[("default", "go")],     Some("go version"),       LANGUAGES_GROUP),
    pkg("brew-rust",   "Rust",          "rustc",   &[("default", "rust")],   Some("rustc --version; cargo --version"), LANGUAGES_GROUP),
    pkg("brew-perl",   "Perl",          "perl",    &[("default", "perl")],   Some("perl -v"),          LANGUAGES_GROUP),
    pkg("brew-lua",    "Lua",           "lua",     &[("default", "lua")],    Some("lua -v"),           LANGUAGES_GROUP),
    pkg("brew-deno",   "Deno",          "deno",    &[("default", "deno")],   Some("deno --version"),   LANGUAGES_GROUP),
]);

#[rustfmt::skip]
static MAC_VIEWERS: Lazy<Vec<PkgTool>> = Lazy::new(|| vec![
    PkgTool { label_key: Some("tool.viewerMedia"),   ..pkg("viewer-media",   "VLC (audio y vídeo)",                 "vlc",  &[("default", "--cask vlc")], None,                   VIEWER_GROUP) },
    PkgTool { label_key: Some("tool.viewerArchive"), ..pkg("viewer-archive", "p7zip (comprimidos)",                 "7z",   &[("default", "p7zip")],      Some("7z i"),           VIEWER_GROUP) },
    PkgTool { label_key: Some("tool.viewerCode"),    ..pkg("viewer-code",    "Visual Studio Code (código y texto)", "code", &[("default", "--cask visual-studio-code")], Some("code --version"), VIEWER_GROUP) },
]);

/// Instalar, actualizar, desinstalar y ver versión a partir de una entrada de
/// las tablas anteriores. Compartido por Linux y macOS.
fn tool_lifecycle_actions(
    tool: &PkgTool,
    package: &str,
    commands: &PkgCommands,
    source: &str,
    t: &Translator,
) -> Vec<InstallAction> {
    let label = tool_label(tool.label_key, tool.label, t);
    let subgroup = label.clone();

    let mut install = InstallAction::new(
        tool.id,
        t.tp(
            "action.install",
            &[("tool", label.clone()), ("source", source.to_string())],
            "Instalar {tool} ({source})",
        ),
        format!("{} {package}", commands.install),
    )
    .short(t.tp(
        "action.installShort",
        &[("source", source.to_string())],
        "Instalar con {source}",
    ))
    .subgroup(&subgroup)
    .group(tool.group)
    .check(Some(tool.cmd));
    if let Some(hint) = tool.hint {
        install = install.hint(hint);
    }

    let remove = match (tool.core, commands.remove_core) {
        (true, Some(remove_core)) => remove_core,
        _ => commands.remove,
    };
    let uninstall_hint = if tool.core {
        format!(
            "Muchísimos paquetes y scripts del sistema dependen de {label}: el gestor va a pedir \
             confirmación y a listar todo lo que se llevaría por delante. Léelo antes de aceptar."
        )
    } else {
        "Elimina el paquete del sistema. El comando se escribe en la terminal: revísalo antes de \
         confirmarlo."
            .to_string()
    };

    let mut actions = vec![
        install,
        InstallAction::new(
            format!("{}-update", tool.id),
            t.tp(
                "action.update",
                &[("tool", label.clone())],
                "Actualizar {tool}",
            ),
            format!("{} {package}", commands.update_one),
        )
        .short(t.t("action.updateShort", "Actualizar a la última versión"))
        .subgroup(&subgroup)
        .group(tool.group)
        .verb("Actualizar")
        .requires(Some(tool.cmd)),
        InstallAction::new(
            format!("{}-uninstall", tool.id),
            t.tp(
                "action.uninstall",
                &[("tool", label.clone())],
                "Desinstalar {tool}",
            ),
            format!("{remove} {package}"),
        )
        .short(t.t("action.uninstallShort", "Desinstalar del sistema"))
        .subgroup(&subgroup)
        .group(tool.group)
        .verb("Desinstalar")
        .requires(Some(tool.cmd))
        .hint(uninstall_hint),
    ];
    if let Some(verify) = tool.verify {
        actions.push(
            InstallAction::new(
                format!("{}-version", tool.id),
                t.tp(
                    "action.version",
                    &[("tool", label.clone())],
                    "Ver versión de {tool}",
                ),
                verify,
            )
            .short(t.t("action.versionShort", "Ver versión instalada"))
            .subgroup(&subgroup)
            .group(tool.group)
            .verb("Versión")
            .requires(Some(tool.cmd)),
        );
    }
    actions
}

/// Ciclo de vida de un paquete que vive en el AUR. No se mezcla con
/// `PkgCommands`: pacman no puede instalarlo y `paru`/`yay` no deben invocarse
/// con `sudo`, porque ellos mismos elevan solo las operaciones que lo
/// necesitan y `makepkg` rechaza ejecutarse como root.
fn aur_tool_lifecycle_actions(
    tool: &PkgTool,
    package: &str,
    aur_helper: &str,
    t: &Translator,
) -> Vec<InstallAction> {
    let label = tool_label(tool.label_key, tool.label, t);
    let subgroup = label.clone();
    let source = format!("AUR · {aur_helper}");
    // `--noconfirm` no evita que paru abra el editor/revisión del PKGBUILD ni
    // que busque proveedores alternativos. Así la acción individual apunta al
    // paquete solicitado y no se queda detrás de `less` o de una respuesta
    // invisible en una revisión interactiva.
    let review_flags = if aur_helper == "paru" {
        "--skipreview --noprovides"
    } else {
        // yay no tiene --skipreview: estas respuestas desactivan la revisión
        // y edición interactivas del PKGBUILD y el menú de proveedores.
        "--answerdiff=None --answeredit=None --noprovides"
    };
    let aur_install = format!("{aur_helper} -S {review_flags} --needed --noconfirm {package}");

    let mut install = InstallAction::new(
        tool.id,
        t.tp(
            "action.install",
            &[("tool", label.clone()), ("source", source.clone())],
            "Instalar {tool} ({source})",
        ),
        aur_install.clone(),
    )
    .short(t.tp(
        "action.installShort",
        &[("source", source.clone())],
        "Instalar con {source}",
    ))
    .subgroup(&subgroup)
    .group(tool.group)
    .check(Some(tool.cmd));
    if let Some(hint) = tool.hint {
        install = install.hint(hint);
    }
    install = install.hint(format!(
        "Este componente no está en los repositorios oficiales de Arch. Se instalará desde el AUR mediante {aur_helper} sin abrir el editor ni el paginador; se usará el paquete solicitado."
    ));

    let mut actions = vec![
        install,
        InstallAction::new(
            format!("{}-update", tool.id),
            t.tp(
                "action.update",
                &[("tool", label.clone())],
                "Actualizar {tool}",
            ),
            aur_install,
        )
        .short(t.t("action.updateShort", "Actualizar a la última versión"))
        .subgroup(&subgroup)
        .group(tool.group)
        .verb("Actualizar")
        .requires(Some(tool.cmd)),
        InstallAction::new(
            format!("{}-uninstall", tool.id),
            t.tp(
                "action.uninstall",
                &[("tool", label.clone())],
                "Desinstalar {tool}",
            ),
            format!("{aur_helper} -Rns --noconfirm {package}"),
        )
        .short(t.t("action.uninstallShort", "Desinstalar del sistema"))
        .subgroup(&subgroup)
        .group(tool.group)
        .verb("Desinstalar")
        .requires(Some(tool.cmd))
        .hint("Elimina el paquete AUR y sus dependencias huérfanas; revisa la lista antes de confirmar."),
    ];
    if let Some(verify) = tool.verify {
        actions.push(
            InstallAction::new(
                format!("{}-version", tool.id),
                t.tp(
                    "action.version",
                    &[("tool", label)],
                    "Ver versión de {tool}",
                ),
                verify,
            )
            .short(t.t("action.versionShort", "Ver versión instalada"))
            .subgroup(&subgroup)
            .group(tool.group)
            .verb("Versión")
            .requires(Some(tool.cmd)),
        );
    }
    actions
}

fn aur_helper_install_action(id: &str, group: &str) -> InstallAction {
    InstallAction::new(
        id,
        "Instalar paru, asistente del AUR",
        "sudo pacman -S --needed --noconfirm base-devel git \
         && git clone https://aur.archlinux.org/paru-bin.git /tmp/paru-bin \
         && cd /tmp/paru-bin && makepkg -si",
    )
    .short("Instalar el asistente del AUR")
    .group(group)
    .subgroup("AUR · paru")
    .check(Some("paru"))
    .hint(
        "Varios componentes no existen en los repositorios oficiales de Arch y se publican en el AUR. Instala paru una vez, refresca el panel y aparecerán sus acciones reales de instalación, actualización y desinstalación.",
    )
}

/// Editores de código como menú único. Son alternativas excluyentes de la
/// misma función, no ocho visores distintos: el usuario puede desplegar el
/// apartado y elegir el editor que prefiera sin que VS Code aparezca como
/// instalación predeterminada.
fn linux_code_editor_actions(
    pm: &str,
    commands: &PkgCommands,
    t: &Translator,
) -> Vec<InstallAction> {
    let editors = [
        ("viewer-code-oss", "Code - OSS", "code", "code-oss"),
        (
            "viewer-code",
            "Visual Studio Code",
            "code",
            "visual-studio-code-bin",
        ),
        ("editor-vscodium", "VSCodium", "codium", "vscodium"),
        ("editor-zed", "Zed", "zed", "zed"),
        ("editor-kate", "Kate", "kate", "kate"),
        ("editor-neovim", "Neovim", "nvim", "neovim"),
        ("editor-geany", "Geany", "geany", "geany"),
        ("editor-emacs", "Emacs", "emacs", "emacs"),
        ("editor-helix", "Helix", "hx", "helix"),
        ("editor-micro", "micro", "micro", "micro"),
    ];
    editors
        .into_iter()
        .flat_map(|(id, label, command, package)| {
            // En Arch, `code` es el paquete comunitario de Code - OSS. En
            // las demás familias conservamos el nombre habitual `code-oss`.
            // VS Code sigue siendo una alternativa separada y, en Arch,
            // utiliza el paquete binario de AUR que ya ofrecía el catálogo.
            let package = match (id, pm) {
                ("viewer-code-oss", "pacman") => "code",
                ("viewer-code", "pacman") => "visual-studio-code-bin",
                _ => package,
            };
            // Arch cambia los ejecutables de estos dos paquetes: Zed instala
            // `zeditor` y Helix instala `helix`. Usar el nombre genérico aquí
            // hacía que una instalación correcta volviera a aparecer como
            // faltante tras actualizar la detección.
            let check = match (id, pm) {
                ("editor-zed", "pacman") => "zeditor",
                ("editor-helix", "pacman") => "helix",
                _ => command,
            };
            // 15-12 (Romen: «pon y quita, no solo pon»): un editor instalado
            // desde aquí se puede actualizar y desinstalar desde aquí.
            vec![
                InstallAction::new(
                    id,
                    format!("{label} (código y texto)"),
                    format!("{} {package}", commands.install),
                )
                // Dentro del submenú no sirve repetir «Instalar con pacman»: el
                // usuario necesita distinguir qué editor va a instalar. El
                // gestor queda visible en el comando y en la ayuda de abajo.
                .short(format!("{label} (código y texto)"))
                .check(Some(check))
                .hint("Alternativa de editor; la disponibilidad del paquete depende de la distribución y sus repositorios." ),
                InstallAction::new(
                    format!("{id}-update"),
                    t.tp("action.update", &[("tool", label.to_string())], "Actualizar {tool}"),
                    format!("{} {package}", commands.update_one),
                )
                .short(t.tp("action.update", &[("tool", label.to_string())], "Actualizar {tool}"))
                .verb("Actualizar")
                .requires(Some(check)),
                InstallAction::new(
                    format!("{id}-uninstall"),
                    t.tp("action.uninstall", &[("tool", label.to_string())], "Desinstalar {tool}"),
                    format!("{} {package}", commands.remove),
                )
                .short(t.tp("action.uninstall", &[("tool", label.to_string())], "Desinstalar {tool}"))
                .verb("Desinstalar")
                .requires(Some(check))
                .hint("Quita el paquete del editor; tu configuración en la carpeta personal se queda."),
            ]
            .into_iter()
            .map(|action| {
                action
                    .group(VIEWER_GROUP)
                    .subgroup(CODE_EDITORS_SUBGROUP)
                    .subgroup_description(CODE_EDITORS_ABOUT)
                    .subgroup_item(label)
            })
            .collect::<Vec<_>>()
        })
        .collect()
}

fn windows_code_editor_actions(t: &Translator) -> Vec<InstallAction> {
    let editors = [
        (
            "viewer-code",
            "Visual Studio Code",
            "Microsoft.VisualStudioCode",
            "code",
            Some("code"),
        ),
        (
            "editor-vscodium-win",
            "VSCodium",
            "VSCodium.VSCodium",
            "codium",
            Some("codium"),
        ),
        (
            "editor-zed-win",
            "Zed",
            "ZedIndustries.Zed",
            "zed",
            Some("zed"),
        ),
        (
            "editor-notepadpp-win",
            "Notepad++",
            "Notepad++.Notepad++",
            "notepad++",
            Some("notepad++"),
        ),
        (
            "editor-sublime-win",
            "Sublime Text",
            "SublimeHQ.SublimeText.4",
            "subl",
            Some("subl"),
        ),
        (
            "editor-cursor-win",
            "Cursor",
            "Anysphere.Cursor",
            "cursor",
            Some("cursor"),
        ),
        (
            "editor-antigravity-win",
            "Google Antigravity",
            "",
            "antigravity",
            None,
        ),
        (
            "editor-visualstudio-win",
            "Visual Studio Community",
            "Microsoft.VisualStudio.2022.Community",
            "devenv",
            Some("devenv"),
        ),
        (
            "editor-jetbrains-toolbox-win",
            "JetBrains Toolbox",
            "JetBrains.Toolbox",
            "jetbrains-toolbox",
            Some("jetbrains-toolbox"),
        ),
    ];
    editors
        .into_iter()
        .flat_map(|(id, label, package, _command, check)| {
            let is_official_download = package.is_empty();
            // Los editores de escritorio suelen no registrar su ejecutable en
            // PATH. Consultar solo `code`, `subl` o `devenv` los deja como no
            // instalados aunque WinGet sí los tenga instalados. La capacidad
            // usa el inventario de WinGet como fuente principal y conserva el
            // comando como respaldo cuando el editor sí lo publica.
            let check_spec = if is_official_download {
                None
            } else {
                Some(format!("winget:{package}|{}", check.unwrap_or("__package__")))
            };
            let mut actions = vec![InstallAction::new(
                id,
                if is_official_download {
                    "Google Antigravity (descarga oficial)".to_string()
                } else {
                    format!("{label} (código y texto)")
                },
                if is_official_download {
                    "Start-Process 'https://antigravity.google/download?app=antigravity'".to_string()
                } else {
                    winget_install_command(package)
                },
            )
            .short(if is_official_download {
                "Abrir descarga oficial".to_string()
            } else {
                format!("{label} (código y texto)")
            })
            .check(check_spec.as_deref())
            .verb(if is_official_download { "Abrir" } else { "Instalar" })
            .hint(if is_official_download {
                "Abre la página oficial para elegir el instalador de Windows. No se descarga ni instala nada en segundo plano."
            } else {
                "Editor opcional; se instala desde el catálogo de winget. Una vez instalado, aquí mismo se actualiza o se desinstala."
            })];
            // 15-12 (Romen: «pon y quita, no solo pon»): lo que se instala
            // desde aquí se actualiza y se desinstala desde aquí.
            if !is_official_download {
                actions.push(
                    InstallAction::new(
                        format!("{id}-update"),
                        t.tp("action.update", &[("tool", label.to_string())], "Actualizar {tool}"),
                        winget_update_command(package),
                    )
                    .short(t.tp("action.update", &[("tool", label.to_string())], "Actualizar {tool}"))
                    .verb("Actualizar")
                    .requires(check_spec.as_deref()),
                );
                actions.push(
                    InstallAction::new(
                        format!("{id}-uninstall"),
                        t.tp("action.uninstall", &[("tool", label.to_string())], "Desinstalar {tool}"),
                        winget_uninstall_command(package),
                    )
                    .short(t.tp("action.uninstall", &[("tool", label.to_string())], "Desinstalar {tool}"))
                    .verb("Desinstalar")
                    .requires(check_spec.as_deref())
                    .hint("Quita el editor con WinGet; tu configuración y extensiones en la carpeta de usuario se quedan."),
                );
            }
            actions
                .into_iter()
                .map(|action| {
                    action
                        .group(VIEWER_GROUP)
                        .subgroup(CODE_EDITORS_SUBGROUP)
                        .subgroup_description(CODE_EDITORS_ABOUT)
                        .subgroup_item(label)
                        .powershell()
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// `sh` no es un paquete: es un enlace al intérprete POSIX que haya elegido la
/// distribución (bash en Arch y macOS, dash en Debian/Ubuntu). Por eso aquí no
/// hay instalar/actualizar/desinstalar que ofrecer sin mentir — se actualiza y
/// se quita con el paquete que lo proporciona — y lo útil es justo poder ver
/// cuál es ese paquete. El comando lo resuelve en el momento.
fn posix_sh_action() -> InstallAction {
    InstallAction::new(
        "sh-version",
        "Ver qué shell proporciona sh",
        "command -v sh; readlink -f \"$(command -v sh)\"; sh --version 2>/dev/null || echo \"(sh POSIX, sin --version)\"",
    )
    .short("Ver versión y de dónde sale")
    .subgroup("sh")
    .group(SHELLS_GROUP)
    .verb("Versión")
    .requires(Some("sh"))
    .hint(
        "sh es un enlace al intérprete POSIX del sistema (bash o dash según la distribución). Se \
         actualiza y se desinstala junto al paquete que lo proporciona, no por separado.",
    )
}

// ---- Actualización de los repositorios clonados ----

const GIT_PULL_HINT: &str = "Recorre la carpeta de proyectos y hace pull --ff-only en cada \
                             repositorio Git. Los que tengan cambios locales o divergentes se \
                             saltan con su aviso.";

/// Actualización con git de los repositorios que la app ha clonado en la
/// carpeta de proyectos (`<carpeta>/<propietario>/<repositorio>`). Solo hace
/// `pull --ff-only`: nunca reescribe historia ni descarta cambios locales, y un
/// repositorio con trabajo sin guardar simplemente informa y se salta.
fn git_pull_projects_action(projects_folder: &str) -> InstallAction {
    let folder = ps_single(projects_folder);
    InstallAction::new(
        "git-pull-projects",
        "Actualizar repositorios clonados (git pull)",
        format!(
            "if (Test-Path {folder}) {{ \
             Get-ChildItem -Path {folder} -Directory -Recurse -Depth 2 \
             | Where-Object {{ Test-Path (Join-Path $_.FullName '.git') }} \
             | ForEach-Object {{ Write-Host ('== ' + $_.FullName) -ForegroundColor Cyan; git -C $_.FullName pull --ff-only }} \
             }} else {{ Write-Host 'Todavia no hay repositorios clonados en la carpeta de proyectos.' -ForegroundColor Yellow }}"
        ),
    )
    .powershell()
    .group(UPDATES_GROUP)
    .verb("Actualizar")
    .requires(Some("git"))
    .hint(GIT_PULL_HINT)
}

/// Equivalente POSIX del anterior, para macOS y Linux. Igual que el resto de
/// acciones de esas plataformas, asume una shell tipo bash/zsh/sh.
fn git_pull_projects_posix_action(projects_folder: &str) -> InstallAction {
    let folder = sh_single(projects_folder);
    InstallAction::new(
        "git-pull-projects",
        "Actualizar repositorios clonados (git pull)",
        format!(
            "for repo in {folder}/*/*/.git; do [ -d \"$repo\" ] || continue; \
             dir=\"${{repo%/.git}}\"; echo \"== $dir\"; git -C \"$dir\" pull --ff-only; done"
        ),
    )
    .group(UPDATES_GROUP)
    .verb("Actualizar")
    .requires(Some("git"))
    .hint(GIT_PULL_HINT)
}

/// Mete un bloque de acciones sueltas en el mismo apartado y plegable. Una
/// acción que ya trae apartado o plegable propio conserva el suyo.
fn in_subgroup(group: &str, subgroup: &str, actions: Vec<InstallAction>) -> Vec<InstallAction> {
    actions
        .into_iter()
        .map(|mut action| {
            if action.group.is_empty() {
                action.group = group.to_string();
            }
            if action.subgroup.is_none() {
                action.subgroup = Some(subgroup.to_string());
            }
            action
        })
        .collect()
}

/// Ecosistemas que se instalan encima de un intérprete. No son shells ni
/// lenguajes nuevos: se muestran en su propio apartado para que, por ejemplo,
/// Pyramid no quede mezclado con Python ni TypeScript se confunda con Node.
/// Las acciones declaran el runtime correspondiente y siguen escribiendo el
/// comando visible en la pestaña activa, igual que el resto del catálogo. La
/// acción de instalación se mantiene visible aunque ese runtime falte, para
/// que el usuario pueda ver qué debe preparar y ejecutarlo cuando corresponda.
fn ecosystem_action(
    id: &str,
    label: &str,
    command: String,
    subgroup: &str,
    hint: &str,
) -> InstallAction {
    // El primer ejecutable es el runtime real del ecosistema (`python3`,
    // `npm`, `composer`, `luarocks`, etc.). Declararlo aquí permite confirmar
    // la dependencia y ocultar actualizar/desinstalar hasta que exista, sin
    // perder la instalación base del framework.
    let runtime = command.split_whitespace().next().map(str::to_string);
    let requires = if command
        .split_whitespace()
        .collect::<Vec<_>>()
        .windows(2)
        .any(|words| words == ["-m", "pip"])
    {
        runtime
            .as_deref()
            .map(|python| format!("module:{python}:pip"))
    } else {
        runtime
    };
    let probe = ecosystem_probe(&command);
    let item = label
        .split_once(" (")
        .map(|(name, _)| name)
        .unwrap_or(label);
    let mut action = InstallAction::new(id.to_string(), label.to_string(), command)
        .short(format!("Instalar {label}"))
        .group(FRAMEWORKS_GROUP)
        .subgroup(subgroup)
        .subgroup_item(item)
        .hint(hint);
    if let Some(description) = action_description(id) {
        action = action.description(description);
    }
    action.requires_cmd = requires;
    action.check_cmd = probe;
    action
}

/// Plugins de Composer que trae un paquete del catálogo y que hay que permitir
/// (`allow-plugins`) antes de instalarlo, para que Composer no pregunte.
fn composer_allowed_plugins(package: &str) -> &'static [&'static str] {
    match package {
        "pestphp/pest" => &["pestphp/pest-plugin"],
        _ => &[],
    }
}

/// Paquetes que se piden junto a `package`, sin versión, para que Composer
/// pueda mover también la restricción que ya tienen en el proyecto global.
fn composer_companions(package: &str) -> &'static [&'static str] {
    match package {
        "pestphp/pest" => &["phpunit/phpunit"],
        _ => &[],
    }
}

/// Devuelve una sonda estable para el paquete que instala una acción de
/// ecosistema. No se comprueba el ejecutable final porque muchos frameworks
/// (Django, React, SQLAlchemy...) no dejan uno en PATH.
fn ecosystem_probe(command: &str) -> Option<String> {
    let tokens: Vec<&str> = command.split_whitespace().collect();
    let package_after = |flag: &str| {
        let index = tokens.iter().position(|token| *token == flag)?;
        let packages = tokens.get(index + 1..)?.join(" ");
        (!packages.is_empty()).then_some(packages)
    };
    let package = |flag: &str| {
        package_after(flag).map(|value| {
            value
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .to_string()
        })
    };

    if tokens.get(1..4) == Some(["-m", "pip", "install"].as_slice()) {
        return package_after("--user")
            .or_else(|| tokens.get(4..).map(|items| items.join(" ")))
            .map(|packages| format!("ecosystem:pip|{}|{packages}", tokens[0]));
    }
    if tokens.first() == Some(&"npm")
        && tokens.get(1..3) == Some(["install", "--global"].as_slice())
    {
        return tokens
            .get(3..)
            .map(|items| format!("ecosystem:npm|npm|{}", items.join(" ")));
    }
    if tokens.first() == Some(&"cargo") && tokens.get(1) == Some(&"install") {
        return package("--verbose")
            .or_else(|| package("install"))
            .map(|package| format!("ecosystem:cargo|cargo|{package}"));
    }
    if tokens.first() == Some(&"go") && tokens.get(1) == Some(&"install") {
        return tokens
            .last()
            .and_then(|token| token.split('@').next())
            .and_then(go_binary_name)
            .map(|binary| format!("ecosystem:path|go|{binary}"));
    }
    // Puede ir detrás de un `composer global config ... &&` (Pest).
    if let Some(index) = tokens
        .windows(3)
        .position(|window| window == ["composer", "global", "require"])
    {
        return tokens
            .get(index + 3)
            .map(|package| format!("ecosystem:composer|composer|{package}"));
    }
    // Detrás puede ir la orden que pone su carpeta en el PATH (`&& …`).
    if tokens.first() == Some(&"gem") && tokens.get(1) == Some(&"install") {
        return tokens
            .iter()
            .take_while(|token| **token != "&&")
            .last()
            .map(|package| format!("ecosystem:gem|gem|{package}"));
    }
    if tokens.get(0..4) == Some(["dotnet", "tool", "install", "--global"].as_slice()) {
        return tokens
            .get(4)
            .map(|package| format!("ecosystem:dotnet|dotnet|{package}"));
    }
    if tokens.first() == Some(&"mix") {
        // El paquete es el último token que no es una opción (`--force`).
        return tokens
            .iter()
            .rev()
            .find(|token| !token.starts_with('-'))
            .map(|package| format!("ecosystem:mix|mix|{package}"));
    }
    if tokens.get(0..4) == Some(["dart", "pub", "global", "activate"].as_slice()) {
        return tokens
            .get(4)
            .map(|package| format!("ecosystem:dart|dart|{package}"));
    }
    // En Windows va detrás del arreglo del intérprete (`… && luarocks install X`).
    if let Some(index) = tokens
        .windows(2)
        .position(|window| window == ["luarocks", "install"])
    {
        return tokens
            .get(index + 2)
            .map(|package| format!("ecosystem:luarocks|luarocks|{package}"));
    }
    // `cabal update && cabal install [--opciones] X [&& …]`: el paquete es la
    // primera palabra tras `cabal install` que no es una opción (detrás puede
    // ir la orden que pone su carpeta en el PATH).
    if tokens.first() == Some(&"cabal") {
        if let Some(index) = tokens
            .windows(2)
            .position(|words| words == ["cabal", "install"])
        {
            return tokens[index + 2..]
                .iter()
                .find(|token| !token.starts_with('-'))
                .map(|package| format!("ecosystem:cabal|cabal|{package}"));
        }
    }
    None
}

fn ecosystem_update_command(command: &str) -> Option<String> {
    if command.contains(" -m pip install ") {
        return Some(command.replacen(" -m pip install ", " -m pip install --upgrade ", 1));
    }
    if command.starts_with("dotnet tool install --global ") {
        return Some(command.replacen("dotnet tool install", "dotnet tool update", 1));
    }
    if command.contains("composer global require ") {
        return Some(command.replacen("composer global require", "composer global update", 1));
    }
    // npm, Cargo, Go, RubyGems, Mix, Dart y LuaRocks actualizan al repetir su
    // operación de instalación; conservar el comando evita inventar flags que
    // cambian entre versiones de cada gestor.
    Some(command.to_string())
}

/// Quitar lo que pone un framework. `windows` decide la shell de las órdenes
/// que borran un ejecutable a mano (Go, Cabal): PowerShell allí, `sh -c` en
/// Linux y macOS (la pestaña puede ser fish). Devuelve si es PowerShell.
fn ecosystem_uninstall_command(probe: &str, windows: bool) -> Option<(String, bool)> {
    // HLS de GHCup (Windows): se quita con GHCup, versión a versión.
    if probe == GHCUP_HLS_DETECT {
        return Some((GHCUP_HLS_REMOVE.to_string(), true));
    }
    let mut fields = probe.strip_prefix("ecosystem:")?.splitn(3, '|');
    let manager = fields.next()?;
    let program = fields.next()?;
    let packages = fields.next()?;
    match manager {
        "pip" => Some(format!(
            "{program} -m pip uninstall -y {}",
            packages
                .split_whitespace()
                .map(|package| package.split('[').next().unwrap_or(package))
                .collect::<Vec<_>>()
                .join(" ")
        )),
        "npm" => Some(format!("{program} uninstall --global {packages}")),
        "cargo" => Some(format!("cargo uninstall {packages}")),
        "composer" => Some(format!("composer global remove {packages}")),
        "gem" => Some(format!("gem uninstall -aIx {packages}")),
        "dotnet" => Some(format!("dotnet tool uninstall --global {packages}")),
        "dart" => Some(format!("dart pub global deactivate {packages}")),
        "luarocks" => Some(format!("luarocks remove {packages}")),
        // 15-12 (Romen: «pon y quita, no solo pon»). Mix tiene su orden:
        // archivos (generadores como phx_new) y escripts (credo, ex_doc).
        "mix" => Some(if MIX_ARCHIVES.contains(&packages) {
            format!("mix archive.uninstall {packages} --force")
        } else {
            format!("mix escript.uninstall {packages} --force")
        }),
        // Go y Cabal no tienen desinstalador: se borra SOLO el ejecutable con
        // ese nombre de la carpeta donde instalan (GOBIN o GOPATH\bin; la de
        // `cabal path --installdir`). Lo que no esté ahí no se toca.
        "path" if program == "go" => Some(binary_remove(GO_BIN_DIR, packages, windows)),
        "cabal" => Some(binary_remove(
            CABAL_BIN_DIR,
            if packages == "haskell-language-server" {
                "haskell-language-server*"
            } else {
                packages
            },
            windows,
        )),
        _ => None,
    }
    .map(|command| {
        let powershell = windows && matches!(manager, "path" | "cabal");
        (command, powershell)
    })
}

/// Archivos de Mix (`mix archive.install`); el resto del catálogo de Elixir
/// son escripts.
const MIX_ARCHIVES: &[&str] = &["phx_new", "nerves_bootstrap"];

/// Dónde deja Go y dónde deja Cabal sus ejecutables: (PowerShell, sh).
const GO_BIN_DIR: (&str, &str) = (
    "$wtDir = go env GOBIN; if (-not $wtDir) { $wtDir = Join-Path ((go env GOPATH) -split ';')[0] 'bin' }",
    "dir=$(go env GOBIN); [ -n \"$dir\" ] || dir=$(go env GOPATH | cut -d: -f1)/bin",
);
const CABAL_BIN_DIR: (&str, &str) = (
    "$wtDir = cabal path --installdir 2>$null; if (-not $wtDir) { $wtDir = Join-Path $env:APPDATA 'cabal\\bin' }",
    "dir=$(cabal path --installdir 2>/dev/null); [ -n \"$dir\" ] || dir=$HOME/.cabal/bin",
);

/// Borra el ejecutable `name` (admite `*` al final) de la carpeta que deja
/// `dir`. Si no está ahí, lo dice y no toca nada.
fn binary_remove(dir: (&str, &str), name: &str, windows: bool) -> String {
    if windows {
        format!(
            "{}; $wtFiles = @(Get-ChildItem -LiteralPath $wtDir -File -ErrorAction SilentlyContinue | Where-Object {{ $_.BaseName -like '{name}' -and $_.Extension -in @('.exe', '') }}); if ($wtFiles.Count -eq 0) {{ throw \"{name} no está en $wtDir: se instaló por otra vía y no se toca.\" }}; $wtFiles | ForEach-Object {{ Remove-Item -LiteralPath $_.FullName -Force; Write-Host ('Eliminado ' + $_.FullName) }}",
            dir.0
        )
    } else {
        format!(
            "sh -c '{}; found=; for f in \"$dir\"/{name}; do [ -f \"$f\" ] || continue; rm -f \"$f\" && echo \"Eliminado $f\"; found=1; done; [ -n \"$found\" ] || {{ echo \"{name} no está en $dir: se instaló por otra vía y no se toca.\" >&2; exit 1; }}'",
            dir.1
        )
    }
}

/// Convierte cada instalación de framework en un pequeño ciclo de vida. La
/// acción de instalación desaparece cuando la sonda confirma el paquete y las
/// acciones de actualizar/desinstalar pasan a ser visibles mediante
/// `requires_cmd`. Así el contador de faltantes deja de contar frameworks ya
/// instalados sin perder sus operaciones posteriores.
fn ecosystem_lifecycle_actions(actions: Vec<InstallAction>, windows: bool) -> Vec<InstallAction> {
    let mut lifecycle = Vec::with_capacity(actions.len() * 3);
    for install in actions {
        let Some(probe) = install.check_cmd.clone() else {
            lifecycle.push(install);
            continue;
        };
        let label = install.label.clone();
        let subgroup = install.subgroup.clone();
        let subgroup_item = install.subgroup_item.clone();
        let group = install.group.clone();
        let hint = install.hint.clone();
        let description = install.description.clone();
        let command = install.command.clone();
        lifecycle.push(install);

        let mut update = InstallAction::new(
            format!("{}-update", lifecycle.last().expect("acción").id),
            format!("Actualizar {label}"),
            ecosystem_update_command(&command).unwrap_or(command.clone()),
        )
        .short("Actualizar a la última versión")
        .group(group.clone())
        .verb("Actualizar")
        .requires(Some(&probe));
        update.subgroup = subgroup.clone();
        update.subgroup_item = subgroup_item.clone();
        update.hint = hint.clone();
        update.description = description.clone();
        lifecycle.push(update);

        if let Some((remove_command, powershell)) = ecosystem_uninstall_command(&probe, windows) {
            let mut remove = InstallAction::new(
                format!(
                    "{}-uninstall",
                    lifecycle[lifecycle.len() - 2]
                        .id
                        .trim_end_matches("-update")
                ),
                format!("Desinstalar {label}"),
                remove_command,
            )
            .short("Desinstalar del sistema")
            .group(group)
            .verb("Desinstalar")
            .requires(Some(&probe));
            remove.subgroup = subgroup;
            remove.subgroup_item = subgroup_item;
            remove.description = description;
            remove.hint = Some("Elimina este framework del gestor correspondiente; revisa el comando antes de confirmarlo.".to_string());
            if powershell {
                remove = remove.powershell();
            }
            lifecycle.push(remove);
        }
    }
    lifecycle
}

/// Pip es una capacidad del intérprete, no una herramienta que se pueda
/// detectar solo con `command -v`. Se ofrece como paso explícito para que el
/// panel no mande al usuario a instalar frameworks condenados a fallar.
fn python_pip_action(platform: &str, pkg_manager: Option<&str>, python_cmd: &str) -> InstallAction {
    let command = match platform {
        "windows" => format!("{python_cmd} -m ensurepip --upgrade"),
        "macos" => format!(
            "{python_cmd} -m ensurepip --upgrade || {python_cmd} -m pip install --user --upgrade pip"
        ),
        _ => match pkg_manager.unwrap_or("apt") {
            "dnf" => "sudo dnf install -y python3-pip".to_string(),
            "pacman" => "sudo pacman -S --needed --noconfirm python-pip".to_string(),
            "zypper" => "sudo zypper install -y python3-pip".to_string(),
            "apk" => "sudo apk add py3-pip".to_string(),
            _ => "sudo apt update && sudo apt install -y python3-pip".to_string(),
        },
    };
    let capability = format!("module:{python_cmd}:pip");
    InstallAction::new("pkg-python-pip", "Preparar pip para Python", command)
        .short("Instalar la herramienta de paquetes de Python")
        .group(LANGUAGES_GROUP)
        .subgroup("Python")
        .check(Some(&capability))
        .requires(Some(python_cmd))
        .hint(
            "Python está instalado, pero pip no responde. Después de ejecutarlo, refresca Entorno y dependencias para habilitar los frameworks de Python.",
        )
}

/// La orden que instala pyreadline3. Lleva un marcador de entorno de pip: en
/// Python 3.13 o posterior pip avisa de que no aplica y no instala nada (esas
/// versiones ya traen su propio REPL con Tab e historial). Con `--user` va a la
/// carpeta de paquetes de esa versión de Python, así que las demás ni lo ven.
const PYREADLINE3_INSTALL: &str =
    "python -m pip install --user \"pyreadline3; python_version < '3.13'\"";

const PYREADLINE3_HINT: &str = "Completar con Tab, buscar en el historial (Ctrl+R) y editar la línea en el REPL de Python de Windows. Recomendado solo para Python 3.12 o anterior: el 3.13 y posteriores ya lo traen de serie y pip no lo instala en ellos (la orden lo indica). Se instala en el Python que abre `python`, solo para tu usuario, y no toca otras versiones. Coste en WTerminal: el REPL repinta la línea a cada tecla, así que escribir puede ir más lento, y mucho más si apagas «Python con el ancho visible».";

/// pyreadline3 para el REPL de Python de Windows (Romen, 12-11: «ponlo en
/// Entorno y dependencias, especifica su coste y recomiéndalo solo para
/// versiones anteriores a la 3.13»). El coste está medido en documentacion/uso/
/// problemas-conocidos/el-repl-de-python-con-pyreadline3-en-windows.md: cada tecla llega en decenas de
/// trozos. La sonda, actualizar y desinstalar salen de la orden simple
/// (`ecosystem_lifecycle_actions`); la que se ejecuta lleva el marcador.
fn pyreadline3_actions() -> Vec<InstallAction> {
    let mut install = ecosystem_action(
        "tool-pyreadline3",
        "pyreadline3 (Python 3.12 o anterior)",
        "python -m pip install --user pyreadline3".to_string(),
        "Python",
        PYREADLINE3_HINT,
    );
    install.group = LANGUAGES_GROUP.to_string();
    install.command = PYREADLINE3_INSTALL.to_string();
    ecosystem_lifecycle_actions(vec![install], true)
}

/// `mix` puede existir aunque a Erlang le falte la aplicación OTP
/// `public_key`. Hex la necesita para descargar y verificar paquetes TLS;
/// detectar solo `mix` dejaba Credo/ExDoc fallando después de empezar.
fn elixir_otp_action(platform: &str, pkg_manager: Option<&str>) -> InstallAction {
    let command = match platform {
        "windows" => winget_install_command(ERLANG_WINGET_ID),
        "macos" => "brew install erlang".to_string(),
        _ => match pkg_manager.unwrap_or("apt") {
            "dnf" => "sudo dnf install -y erlang erlang-devel".to_string(),
            "pacman" => "sudo pacman -S --needed --noconfirm erlang".to_string(),
            "zypper" => "sudo zypper install -y erlang erlang-devel".to_string(),
            "apk" => "sudo apk add erlang erlang-dev".to_string(),
            _ => "sudo apt update && sudo apt install -y erlang-dev erlang-public-key".to_string(),
        },
    };
    let action = InstallAction::new(
        "pkg-elixir-otp",
        "Preparar OTP para Mix (public_key)",
        command,
    );
    // En Windows es la orden de WinGet del catálogo, escrita en PowerShell.
    let action = if platform == "windows" {
        action.powershell()
    } else {
        action
    };
    action
        .short("Instalar la dependencia TLS de Erlang")
        .group(LANGUAGES_GROUP)
        .subgroup("Elixir")
        .check(Some("elixir:public_key"))
        .requires(Some("elixir"))
        .hint(
            "Mix necesita la aplicación OTP public_key para descargar paquetes Hex. Si ya está instalada, refresca el panel para que aparezcan Credo, ExDoc y el resto.",
        )
}

/// Apartado «Inteligencia artificial»: las CLIs de asistentes, que se instalan
/// con npm o pip y se abren como pestañas (`environments::ai`), y una
/// selección de modelos locales de Ollama con sus requisitos de memoria
/// comparados con los de este equipo. Claude Code usa su instalador nativo de
/// WinGet en Windows (`winget-claude-code`) y npm en el resto.
fn ai_actions(
    platform: &str,
    python_cmd: &'static str,
    npm_cmd: &'static str,
    t: &Translator,
) -> Vec<InstallAction> {
    let mut npm_tools: Vec<(&str, &str, &str, &str)> = vec![
        ("ai-gemini-cli", "Gemini CLI", "@google/gemini-cli", "CLI oficial de Google. Iniciando sesión con una cuenta de Google tiene un nivel gratuito con límites; también admite una clave de API."),
        ("ai-codex-cli", "Codex CLI", "@openai/codex", "CLI oficial de OpenAI. Inicia sesión con tu cuenta de ChatGPT o usa una clave de API de OpenAI."),
        ("ai-copilot-cli", "GitHub Copilot CLI", "@github/copilot", "CLI de GitHub Copilot. Inicia sesión con una cuenta de GitHub que tenga Copilot (incluido el plan gratuito, con límites)."),
        ("ai-qwen-code", "Qwen Code", "@qwen-code/qwen-code", "CLI de Qwen (Alibaba). Inicia sesión con Qwen para usar su acceso gratuito con límites, o configura una clave de API compatible con OpenAI."),
        ("ai-opencode", "opencode", "opencode-ai", "Agente de programación de código abierto que funciona con muchos proveedores, incluidos los modelos locales de Ollama."),
        ("ai-amp", "Amp", "@sourcegraph/amp", "Agente de programación de Sourcegraph. Inicia sesión con una cuenta de Amp; tiene un modo gratuito con anuncios y límites."),
        ("ai-continue-cli", "Continue CLI", "@continuedev/cli", "Agente de Continue (orden `cn`). Funciona con muchos proveedores y con modelos locales de Ollama o LM Studio."),
        ("ai-grok-cli", "Grok CLI", "@vibe-kit/grok-cli", "CLI de la comunidad para los modelos Grok de xAI. Necesita una clave de API de xAI."),
    ];
    // En Windows, Crush llega por WinGet (abajo, con el resto de binarios).
    if platform != "windows" {
        npm_tools.push((
            "ai-crush",
            "Crush",
            "@charmland/crush",
            "Agente de programación de Charm para la terminal. Funciona con muchos proveedores y con modelos locales (Ollama, LM Studio).",
        ));
    }
    if platform != "windows" {
        npm_tools.insert(
            0,
            (
                "ai-claude-code",
                "Claude Code",
                "@anthropic-ai/claude-code",
                CLAUDE_CODE_HINT,
            ),
        );
    }
    let mut clis = Vec::new();
    for (id, label, package, hint) in npm_tools {
        let mut action = ecosystem_action(
            id,
            label,
            format!("{npm_cmd} install --global {package}"),
            AI_CLI_SUBGROUP,
            &format!("{hint} Necesita Node.js y npm (Lenguajes)."),
        );
        action.group = AI_GROUP.to_string();
        clis.push(action);
    }
    let mut aider = ecosystem_action(
        "ai-aider",
        "aider",
        format!("{python_cmd} -m pip install --user aider-chat"),
        AI_CLI_SUBGROUP,
        "Asistente de programación que edita tu repositorio desde la terminal. Funciona con APIs de pago o con modelos locales de Ollama (por ejemplo `aider --model ollama_chat/qwen3.8:27b`). Necesita Python con pip.",
    );
    aider.group = AI_GROUP.to_string();
    clis.push(aider);
    for (id, label, packages, hint) in [
        ("ai-llm", "llm (con Ollama)", "llm llm-ollama", "Herramienta de Simon Willison para chatear y lanzar prompts desde la terminal (`llm chat -m qwen3:8b`). Se instala con su complemento de Ollama para usar los modelos locales; también admite APIs con clave."),
        ("ai-shell-gpt", "ShellGPT", "shell-gpt", "Pregunta, genera órdenes de shell (`sgpt --shell`) y chatea (`sgpt --repl temp`). Usa una clave de OpenAI o un servidor compatible, como Ollama."),
    ] {
        let mut action = ecosystem_action(
            id,
            label,
            format!("{python_cmd} -m pip install --user {packages}"),
            AI_CLI_SUBGROUP,
            &format!("{hint} Necesita Python con pip."),
        );
        action.group = AI_GROUP.to_string();
        clis.push(action);
    }
    let mut actions = ecosystem_lifecycle_actions(clis, platform == "windows");
    actions.extend(ollama_tool_actions(platform));

    let total_memory = crate::environments::ai::total_memory_gb();
    for model in crate::environments::ai::OLLAMA_MODELS {
        let slug = model.tag.replace([':', '.', '/'], "-");
        let probe = format!("ollama-model:{}", model.tag);
        let item = format!("{} · {}", model.vendor, model.label);
        actions.push(
            InstallAction::new(
                format!("ai-model-{slug}"),
                format!("Descargar {}", model.label),
                format!("ollama pull {}", model.tag),
            )
            .short(format!("Descargar {} con Ollama", model.label))
            .group(AI_GROUP)
            .subgroup(AI_MODELS_SUBGROUP)
            .subgroup_item(item.clone())
            .verb("Instalar")
            .description(crate::environments::ai::model_description(model))
            .hint(crate::environments::ai::requirements_hint(
                model,
                total_memory,
                t,
            ))
            .requires(Some("ollama"))
            .check(Some(&probe)),
        );
        actions.push(
            InstallAction::new(
                format!("ai-model-{slug}-uninstall"),
                format!("Borrar {}", model.label),
                format!("ollama rm {}", model.tag),
            )
            .short("Borrar el modelo descargado y liberar su espacio")
            .group(AI_GROUP)
            .subgroup(AI_MODELS_SUBGROUP)
            .subgroup_item(item)
            .verb("Desinstalar")
            .description(crate::environments::ai::model_description(model))
            .requires(Some(&probe)),
        );
    }
    // Cada subgrupo reúne muchas herramientas: su cabecera describe la
    // lista, no hereda la descripción de la primera (Gemini o Qwen 3.8).
    for action in &mut actions {
        action.subgroup_description = match action.subgroup.as_deref() {
            Some(AI_CLI_SUBGROUP) => Some(
                "Asistentes que se abren como pestañas y trabajan con tu propia sesión o tus tokens."
                    .to_string(),
            ),
            Some(AI_MODELS_SUBGROUP) => Some(
                "Modelos que se ejecutan en tu equipo con Ollama; cada uno indica la memoria que necesita."
                    .to_string(),
            ),
            _ => action.subgroup_description.take(),
        };
    }
    actions
}

/// Órdenes de Ollama que no son un modelo concreto: descargar o abrir
/// cualquiera por su nombre (también las variantes de la comunidad y las de
/// Hugging Face), ver lo descargado y lo cargado, arrancar el servidor y
/// actualizar todos. Las que preguntan un nombre lo hacen en la propia pestaña.
fn ollama_tool_actions(platform: &str) -> Vec<InstallAction> {
    let windows = platform == "windows";
    let ask = |verb: &str| {
        if windows {
            format!("$wtModel = Read-Host 'Modelo (por ejemplo qwen3:8b, huihui_ai/qwen3-abliterated:8b o hf.co/usuario/repo)'; if ($wtModel) {{ ollama {verb} $wtModel }}")
        } else {
            format!("printf 'Modelo (por ejemplo qwen3:8b o hf.co/usuario/repo): '; read -r wt_model; [ -n \"$wt_model\" ] && ollama {verb} \"$wt_model\"")
        }
    };
    let update_all = if windows {
        "ollama list | Select-Object -Skip 1 | ForEach-Object { $wtName = ($_ -split '\\s+')[0]; if ($wtName) { ollama pull $wtName } }".to_string()
    } else {
        "ollama list | tail -n +2 | awk '{print $1}' | while read -r wt_model; do ollama pull \"$wt_model\"; done".to_string()
    };
    let item = "Ollama · gestión de modelos";
    let action = |id: &str, label: &str, command: String, verb: &str, hint: &str, script: bool| {
        let action = InstallAction::new(id, label, command)
            .group(AI_GROUP)
            .subgroup(AI_MODELS_SUBGROUP)
            .subgroup_item(item)
            .verb(verb)
            .description(hint)
            .requires(Some("ollama"));
        if script && windows {
            action.powershell()
        } else {
            action
        }
    };
    vec![
        action("ai-ollama-pull-any", "Descargar un modelo por su nombre", ask("pull"), "Instalar", "Pregunta el nombre en la terminal y lo descarga: cualquier modelo de ollama.com, de la comunidad o de Hugging Face (hf.co/…).", true),
        action("ai-ollama-run-any", "Chatear con un modelo por su nombre", ask("run"), "Abrir", "Pregunta el nombre y abre el chat; si no está descargado, Ollama lo descarga primero.", true),
        action("ai-ollama-list", "Ver los modelos descargados", "ollama list".to_string(), "Ver", "Nombre, tamaño y fecha de cada modelo descargado.", false),
        action("ai-ollama-ps", "Ver los modelos cargados en memoria", "ollama ps".to_string(), "Ver", "Qué modelos ocupan ahora RAM o VRAM y cuánto.", false),
        action("ai-ollama-update-all", "Actualizar todos los modelos descargados", update_all, "Actualizar", "Vuelve a descargar cada modelo para traer su última versión; solo baja lo que cambió.", true),
        action("ai-ollama-serve", "Arrancar el servidor de Ollama", "ollama serve".to_string(), "Abrir", "Solo hace falta si Ollama no se está ejecutando ya (la aplicación de escritorio lo arranca sola). Ciérralo con Ctrl+C.", false),
    ]
}

/// El ejecutable que deja `go install <ruta>`: el último elemento de la ruta,
/// salvo que sea el sufijo de versión mayor (`/v2`, `/v3`…), que Go no usa
/// como nombre. `github.com/goreleaser/goreleaser/v2` deja `goreleaser`; la
/// sonda buscaba un programa llamado `v2` y goreleaser nunca se veía
/// instalado (29-11, VM nueva).
fn go_binary_name(path: &str) -> Option<&str> {
    let mut parts = path.rsplit('/');
    let last = parts.next().filter(|part| !part.is_empty())?;
    let major = last.len() > 1
        && last.starts_with('v')
        && last[1..]
            .chars()
            .all(|character| character.is_ascii_digit());
    if major {
        parts.next().filter(|part| !part.is_empty()).or(Some(last))
    } else {
        Some(last)
    }
}

/// Diesel compila de serie PostgreSQL, MySQL y SQLite y necesita sus
/// bibliotecas cliente, que Windows no trae: fallaba con «Did not find a
/// compatible version of libmysqlclient» (28-11, VM nueva). En Windows va con
/// SQLite dentro; las variantes `*-bundled` de PostgreSQL y MySQL arrastran
/// OpenSSL y fallarían igual.
fn diesel_cli_install(windows: bool) -> &'static str {
    if windows {
        "cargo install diesel_cli --no-default-features --features sqlite-bundled"
    } else {
        "cargo install diesel_cli"
    }
}

fn ecosystem_actions(
    python_cmd: &'static str,
    npm_cmd: &'static str,
    windows: bool,
) -> Vec<InstallAction> {
    let mut actions = Vec::new();
    for (id, label, package) in [
        ("framework-pyramid", "Pyramid", "pyramid"),
        ("framework-django", "Django", "django"),
        ("framework-flask", "Flask", "flask"),
        ("framework-fastapi", "FastAPI", "fastapi"),
        ("framework-sqlalchemy", "SQLAlchemy", "sqlalchemy"),
        ("framework-tornado", "Tornado", "tornado"),
        ("framework-sanic", "Sanic", "sanic"),
        ("framework-pydantic", "Pydantic", "pydantic"),
        ("framework-celery", "Celery", "celery"),
        ("framework-scrapy", "Scrapy", "scrapy"),
        ("framework-pytest", "pytest", "pytest"),
        ("framework-jupyter", "Jupyter", "jupyter"),
        ("framework-bottle", "Bottle", "bottle"),
        ("framework-falcon", "Falcon", "falcon"),
        ("framework-litestar", "Litestar", "litestar"),
        ("framework-wagtail", "Wagtail", "wagtail"),
        ("framework-streamlit", "Streamlit", "streamlit"),
        ("framework-mkdocs", "MkDocs", "mkdocs"),
        ("framework-poetry", "Poetry", "poetry"),
        ("framework-pipenv", "Pipenv", "pipenv"),
        ("framework-starlette", "Starlette", "starlette"),
        ("framework-aiohttp", "aiohttp", "aiohttp"),
        ("framework-httpx", "HTTPX", "httpx"),
        ("framework-uvicorn", "Uvicorn", "uvicorn"),
        ("framework-gunicorn", "Gunicorn", "gunicorn"),
        ("framework-jinja", "Jinja", "jinja2"),
        ("framework-alembic", "Alembic", "alembic"),
        ("framework-marshmallow", "Marshmallow", "marshmallow"),
        ("framework-hypothesis", "Hypothesis", "hypothesis"),
        (
            "framework-pytest-asyncio",
            "pytest-asyncio",
            "pytest-asyncio",
        ),
        ("framework-numpy", "NumPy", "numpy"),
        ("framework-pandas", "pandas", "pandas"),
        ("framework-scipy", "SciPy", "scipy"),
        ("framework-matplotlib", "Matplotlib", "matplotlib"),
        ("framework-gradio", "Gradio", "gradio"),
        ("framework-locust", "Locust", "locust"),
        ("framework-sphinx", "Sphinx", "sphinx"),
        ("framework-pre-commit", "pre-commit", "pre-commit"),
        ("framework-mypy", "Mypy", "mypy"),
        ("framework-ruff", "Ruff", "ruff"),
        ("framework-black", "Black", "black"),
        ("framework-isort", "isort", "isort"),
        ("framework-tox", "tox", "tox"),
        ("framework-nox", "Nox", "nox"),
        ("framework-invoke", "Invoke", "invoke"),
        ("framework-click", "Click", "click"),
        ("framework-typer", "Typer", "typer"),
        (
            "framework-django-rest",
            "Django REST Framework",
            "djangorestframework",
        ),
        ("framework-django-ninja", "Django Ninja", "django-ninja"),
        ("framework-robot", "Robot Framework", "robotframework"),
        ("framework-coverage", "Coverage.py", "coverage"),
        ("framework-seaborn", "Seaborn", "seaborn"),
        ("framework-polars", "Polars", "polars"),
        ("framework-torch", "PyTorch", "torch"),
        ("framework-tensorflow", "TensorFlow", "tensorflow"),
        ("framework-opencv", "OpenCV", "opencv-python"),
        ("framework-pillow", "Pillow", "pillow"),
        ("framework-pyspark", "PySpark", "pyspark"),
        ("framework-sqlmodel", "SQLModel", "sqlmodel"),
        ("framework-tortoise", "Tortoise ORM", "tortoise-orm"),
        ("framework-psycopg", "Psycopg", "psycopg[binary]"),
        ("framework-asyncpg", "asyncpg", "asyncpg"),
        ("framework-redis-py", "redis-py", "redis"),
        ("framework-boto3", "Boto3", "boto3"),
        ("framework-ansible", "Ansible", "ansible"),
        ("framework-prefect", "Prefect", "prefect"),
        ("framework-mlflow", "MLflow", "mlflow"),
    ] {
        actions.push(ecosystem_action(
            id,
            &format!("{label} (Python)"),
            format!("{python_cmd} -m pip install --user {package}"),
            "Python · frameworks y librerías",
            "Necesita Python y pip. Si no están instalados, instálalos primero desde Lenguajes; después, vuelve a abrir Entorno y dependencias.",
        ));
    }
    for (id, label, packages) in [
        (
            "tool-typescript",
            "TypeScript + ts-node",
            // ts-node 10.x no es compatible con TypeScript 7 todavía. Fijar
            // el compilador estable evita que una actualización global rompa
            // el REPL con `ts.sys.fileExists` indefinido.
            "typescript@5.9.3 ts-node@10.9.2",
        ),
        ("framework-vite", "Vite", "vite"),
        ("framework-nest", "NestJS CLI", "@nestjs/cli"),
        ("framework-angular", "Angular CLI", "@angular/cli"),
        ("framework-next", "Next.js", "create-next-app"),
        ("framework-nuxt", "Nuxt", "nuxi"),
        ("framework-astro", "Astro", "create-astro"),
        ("framework-svelte", "Svelte", "svelte"),
        ("framework-electron", "Electron", "electron"),
        ("framework-express", "Express", "express-generator"),
        ("framework-remix", "Remix", "create-remix"),
        ("framework-redwood", "RedwoodJS", "redwoodjs"),
        ("framework-playwright", "Playwright", "playwright"),
        ("framework-jest", "Jest", "jest"),
        ("framework-eslint", "ESLint", "eslint"),
        ("framework-prettier", "Prettier", "prettier"),
        (
            "framework-react",
            "React · create-react-app",
            "create-react-app",
        ),
        ("framework-vue", "Vue CLI", "@vue/cli"),
        ("framework-solid", "SolidStart", "create-solid"),
        ("framework-qwik", "Qwik", "create-qwik"),
        ("framework-preact", "Preact", "preact-cli"),
        ("framework-webpack", "Webpack", "webpack webpack-cli"),
        ("framework-rollup", "Rollup", "rollup"),
        ("framework-parcel", "Parcel", "parcel"),
        ("framework-esbuild", "esbuild", "esbuild"),
        ("framework-swc", "SWC", "@swc/cli @swc/core"),
        ("framework-babel", "Babel", "@babel/cli @babel/core"),
        ("framework-tsx", "tsx", "tsx"),
        ("framework-pnpm", "pnpm", "pnpm"),
        ("framework-yarn", "Yarn", "yarn"),
        ("framework-turbo", "Turborepo", "turbo"),
        ("framework-nx", "Nx", "nx"),
        ("framework-storybook", "Storybook", "storybook"),
        ("framework-vitest", "Vitest", "vitest"),
        ("framework-cypress", "Cypress", "cypress"),
        ("framework-mocha", "Mocha", "mocha"),
        ("framework-ava", "AVA", "ava"),
        ("framework-prisma", "Prisma", "prisma"),
        ("framework-drizzle", "Drizzle Kit", "drizzle-kit"),
        ("framework-typeorm", "TypeORM CLI", "typeorm"),
        ("framework-sequelize", "Sequelize CLI", "sequelize-cli"),
        ("framework-lerna", "Lerna", "lerna"),
        ("framework-changesets", "Changesets", "@changesets/cli"),
        ("framework-hono", "Hono", "hono"),
        ("framework-fastify", "Fastify", "fastify"),
        ("framework-koa", "Koa", "koa-generator"),
        ("framework-sails", "Sails.js", "sails"),
        ("framework-trpc", "tRPC", "@trpc/server @trpc/client"),
        ("framework-serverless", "Serverless Framework", "serverless"),
        ("framework-vercel", "Vercel CLI", "vercel"),
        ("framework-netlify", "Netlify CLI", "netlify-cli"),
        ("framework-firebase", "Firebase CLI", "firebase-tools"),
        ("framework-aws-cdk", "AWS CDK", "aws-cdk"),
        ("framework-tsup", "tsup", "tsup"),
        ("framework-unbuild", "unbuild", "unbuild"),
        ("framework-gulp", "Gulp", "gulp-cli"),
        ("framework-grunt", "Grunt", "grunt-cli"),
        ("framework-husky", "Husky", "husky"),
        ("framework-lint-staged", "lint-staged", "lint-staged"),
        (
            "framework-commitlint",
            "Commitlint",
            "@commitlint/cli @commitlint/config-conventional",
        ),
        (
            "framework-semantic-release",
            "semantic-release",
            "semantic-release",
        ),
        ("framework-release-it", "release-it", "release-it"),
        ("framework-msw", "Mock Service Worker", "msw"),
        ("framework-supertest", "Supertest", "supertest"),
        ("framework-c8", "c8", "c8"),
        ("framework-typedoc", "TypeDoc", "typedoc"),
        ("framework-ts-jest", "ts-jest", "ts-jest"),
        ("framework-zod", "Zod", "zod"),
    ] {
        actions.push(ecosystem_action(
            id,
            &format!("{label} (JavaScript / TypeScript)"),
            format!("{npm_cmd} install --global {packages}"),
            "JavaScript / TypeScript · herramientas y frameworks",
            "Necesita Node.js y npm. Si no están instalados, instálalos primero desde Lenguajes; después, vuelve a abrir Entorno y dependencias.",
        ));
    }

    for (id, label, packages) in [
        ("framework-purescript", "PureScript", "purescript"),
        ("framework-spago", "Spago", "spago"),
        ("framework-pulp", "Pulp", "pulp"),
        ("framework-elm", "Elm", "elm"),
        ("framework-elm-test", "Elm Test", "elm-test"),
        ("framework-elm-format", "Elm Format", "elm-format"),
    ] {
        actions.push(ecosystem_action(
            id,
            &format!("{label} (PureScript / Elm)"),
            format!("{npm_cmd} install --global {packages}"),
            "PureScript / Elm · ecosistema funcional",
            "Necesita Node.js y npm. Instala las herramientas del ecosistema para poder abrir sus REPL o crear proyectos.",
        ));
    }

    for (id, label, command) in [
        (
            "framework-cargo-leptos",
            "Leptos",
            "cargo install cargo-leptos",
        ),
        (
            "framework-wasm-pack",
            "wasm-pack",
            "cargo install wasm-pack",
        ),
        (
            "framework-trunk",
            "Trunk · WebAssembly",
            "cargo install trunk",
        ),
        (
            "framework-cargo-watch",
            "cargo-watch",
            "cargo install cargo-watch",
        ),
        (
            "framework-cargo-nextest",
            "cargo-nextest",
            "cargo install cargo-nextest",
        ),
        ("framework-sqlx-cli", "SQLx CLI", "cargo install sqlx-cli"),
        (
            "framework-diesel-cli",
            "Diesel CLI",
            diesel_cli_install(windows),
        ),
        ("framework-mdbook", "mdBook", "cargo install mdbook"),
        (
            "framework-cargo-generate",
            "cargo-generate",
            "cargo install cargo-generate",
        ),
        (
            "framework-cargo-audit",
            "cargo-audit",
            "cargo install cargo-audit",
        ),
        (
            "framework-cargo-deny",
            "cargo-deny",
            "cargo install cargo-deny",
        ),
        (
            "framework-cargo-edit",
            "cargo-edit",
            "cargo install cargo-edit",
        ),
        (
            "framework-cargo-expand",
            "cargo-expand",
            "cargo install cargo-expand",
        ),
        (
            "framework-cargo-make",
            "cargo-make",
            "cargo install cargo-make",
        ),
        (
            "framework-cargo-release",
            "cargo-release",
            "cargo install cargo-release",
        ),
        (
            "framework-cargo-tarpaulin",
            "cargo-tarpaulin",
            "cargo install cargo-tarpaulin",
        ),
        (
            "framework-cargo-fuzz",
            "cargo-fuzz",
            "cargo install cargo-fuzz",
        ),
        (
            "framework-cargo-binstall",
            "cargo-binstall",
            "cargo install cargo-binstall",
        ),
        (
            "framework-cargo-udeps",
            "cargo-udeps",
            "cargo install cargo-udeps",
        ),
    ] {
        actions.push(ecosystem_action(
            id,
            &format!("{label} (Rust)"),
            // Cargo puede tardar varios minutos compilando y, sin modo
            // detallado, parece congelado. Mostrar cada crate hace visible
            // que la acción sigue trabajando.
            command.replace("cargo install ", "cargo install --verbose "),
            "Rust · frameworks y herramientas",
            if windows && id == "framework-diesel-cli" {
                "Necesita Rust y Cargo. En Windows se instala con SQLite dentro: para PostgreSQL o MySQL hacen falta sus bibliotecas cliente (PQ_LIB_DIR, MYSQLCLIENT_LIB_DIR) y reinstalarlo con esas características."
            } else {
                "Necesita Rust y Cargo. Se instala como herramienta global del usuario."
            },
        ));
    }

    for (id, label, command) in [
        (
            "framework-air",
            "Air · recarga Go",
            "go install github.com/air-verse/air@latest",
        ),
        (
            "framework-golangci-lint",
            "golangci-lint",
            "go install github.com/golangci/golangci-lint/cmd/golangci-lint@latest",
        ),
        (
            "framework-goreleaser",
            "GoReleaser",
            "go install github.com/goreleaser/goreleaser/v2@latest",
        ),
        (
            "framework-gopls",
            "gopls",
            "go install golang.org/x/tools/gopls@latest",
        ),
        (
            "framework-goose",
            "Goose · migraciones",
            "go install github.com/pressly/goose/v3/cmd/goose@latest",
        ),
        (
            "framework-sqlc",
            "sqlc",
            "go install github.com/sqlc-dev/sqlc/cmd/sqlc@latest",
        ),
        (
            "framework-swag",
            "Swag · OpenAPI para Go",
            "go install github.com/swaggo/swag/cmd/swag@latest",
        ),
        ("framework-gofumpt", "gofumpt", "go install mvdan.cc/gofumpt@latest"),
        ("framework-goimports", "goimports", "go install golang.org/x/tools/cmd/goimports@latest"),
        ("framework-staticcheck", "staticcheck", "go install honnef.co/go/tools/cmd/staticcheck@latest"),
        ("framework-delve", "Delve", "go install github.com/go-delve/delve/cmd/dlv@latest"),
        ("framework-mockgen", "GoMock · mockgen", "go install go.uber.org/mock/mockgen@latest"),
        ("framework-oapi-codegen", "oapi-codegen", "go install github.com/oapi-codegen/oapi-codegen/v2/cmd/oapi-codegen@latest"),
        ("framework-templ", "templ", "go install github.com/a-h/templ/cmd/templ@latest"),
        ("framework-ginkgo", "Ginkgo", "go install github.com/onsi/ginkgo/v2/ginkgo@latest"),
        // Etiquetas con comas y sin comillas: cmd no entiende las simples y
        // Go recibía `'postgres` («unterminated ' string», 28-11, VM nueva).
        ("framework-golang-migrate", "golang-migrate", "go install -tags postgres,mysql,sqlite3 github.com/golang-migrate/migrate/v4/cmd/migrate@latest"),
    ] {
        actions.push(ecosystem_action(
            id,
            &format!("{label} (Go)"),
            command.to_string(),
            "Go · frameworks y herramientas",
            "Necesita Go. Se instala con go install en el entorno del usuario.",
        ));
    }

    for (id, label, package) in [
        (
            "framework-laravel",
            "Laravel Installer",
            "laravel/installer",
        ),
        ("framework-symfony", "Symfony Components", "symfony/console"),
        ("framework-cakephp", "CakePHP", "cakephp/cakephp"),
        (
            "framework-codeigniter",
            "CodeIgniter",
            "codeigniter4/framework",
        ),
        ("framework-phpunit", "PHPUnit", "phpunit/phpunit"),
        ("framework-phpstan", "PHPStan", "phpstan/phpstan"),
        (
            "framework-php-cs-fixer",
            "PHP CS Fixer",
            "friendsofphp/php-cs-fixer",
        ),
        ("framework-drush", "Drush · Drupal", "drush/drush"),
        (
            "framework-php-codesniffer",
            "PHP_CodeSniffer",
            "squizlabs/php_codesniffer",
        ),
        ("framework-psalm", "Psalm", "vimeo/psalm"),
        ("framework-pest", "Pest", "pestphp/pest"),
        ("framework-livewire", "Livewire", "livewire/livewire"),
        ("framework-doctrine", "Doctrine ORM", "doctrine/orm"),
        ("framework-guzzle", "Guzzle", "guzzlehttp/guzzle"),
    ] {
        actions.push(ecosystem_action(
            id,
            &format!("{label} (PHP)"),
            // Todas comparten el proyecto global de Composer: Pest 4 pide
            // PHPUnit 12.5 y, con PHPUnit 13 ya instalado, Composer se negaba
            // («conflicts with phpunit/phpunit», 29-11). `-W` le deja ajustar
            // lo ya instalado. Va detrás del paquete: la sonda lo lee en su sitio.
            // Pest trae un plugin de Composer: sin permiso previo, Composer
            // pregunta «Do you trust…» y la instalación se queda esperando
            // (29-11); sin terminal interactiva, falla. Se le da permiso antes.
            // 20-12: con PHPUnit ya en el proyecto global, su restricción
            // (`^13.5`) impedía bajar a la versión que pide Pest 5 y `-W` no
            // basta. Pedir los dos a la vez deja a Composer elegir un PHPUnit
            // que valga para ambos (13.4 con Pest 5.4) y reescribir esa línea.
            format!(
                "{}composer global require {package}{} --with-all-dependencies",
                composer_allowed_plugins(package)
                    .iter()
                    .map(|plugin| format!(
                        "composer global config --no-plugins allow-plugins.{plugin} true && "
                    ))
                    .collect::<String>(),
                composer_companions(package)
                    .iter()
                    .map(|companion| format!(" {companion}"))
                    .collect::<String>()
            ),
            "PHP · frameworks y herramientas",
            "Necesita PHP y Composer. Los paquetes se instalan en el perfil global de Composer.",
        ));
    }

    for (id, label, package) in [
        ("framework-rails", "Ruby on Rails", "rails"),
        ("framework-sinatra", "Sinatra", "sinatra"),
        ("framework-hanami", "Hanami", "hanami"),
        ("framework-rspec", "RSpec", "rspec"),
        ("framework-rubocop", "RuboCop", "rubocop"),
        ("framework-jekyll", "Jekyll", "jekyll"),
        ("framework-bundler", "Bundler", "bundler"),
        ("framework-minitest", "Minitest", "minitest"),
        ("framework-sidekiq", "Sidekiq", "sidekiq"),
        ("framework-puma", "Puma", "puma"),
        ("framework-rake", "Rake", "rake"),
    ] {
        actions.push(ecosystem_action(
            id,
            &format!("{label} (Ruby)"),
            // Sin documentación: generar el RDoc de Rails falla en RubyInstaller
            // 3.3 (`rdoc/markup/inline_parser`) aunque las gemas ya estén
            // instaladas, y tarda más que la instalación. El paquete sigue
            // siendo la última palabra: la sonda lo lee de ahí.
            // `--user-install` deja los ejecutables en `Gem.user_dir\bin`, que
            // RubyInstaller no pone en el PATH: «You don't have …/bin in your
            // PATH» y `rails` no se reconocía (20-12, instalación real).
            format!(
                "gem install --user-install --no-document {package}{}",
                if windows {
                    user_path_append("ruby -e 'print Gem.user_dir'", "bin", "Carpeta de programas de las gemas")
                } else {
                    String::new()
                }
            ),
            "Ruby · frameworks y herramientas",
            "Necesita Ruby y RubyGems; en Windows, las gemas con extensiones nativas (Rails, Jekyll, Puma, Sidekiq) también el DevKit de Ruby. Se instala en el perfil de gemas del usuario.",
        ));
        // En Windows, las que compilan extensiones nativas necesitan el DevKit:
        // es su requisito, y si falta se instala antes (`install_run`, 29-11).
        if windows && RUBY_NATIVE_GEMS.contains(&id) {
            if let Some(action) = actions.last_mut() {
                action.requires_cmd = Some(RUBY_DEVKIT_DETECT.to_string());
            }
        }
    }

    // Sin pines de versión: con el SDK 10 del catálogo (`DOTNET_SDK_DETECT`
    // exige el 10 o posterior) las últimas de todas se instalan y arrancan
    // (dotnet-ef 11, CSharpier 1.4, ASP.NET Code Generator 10, Paket 12,
    // NSwag 14; comprobado en la VM el 29-11). Con el SDK 8 había que fijar
    // ramas viejas una a una, y cada versión nueva rompía otra.
    for (id, label, package) in [
        ("framework-dotnet-ef", "Entity Framework CLI", "dotnet-ef"),
        (
            "framework-aspnet-codegenerator",
            "ASP.NET Code Generator",
            "dotnet-aspnet-codegenerator",
        ),
        ("framework-csharpier", "CSharpier", "csharpier"),
        ("framework-nswag", "NSwag", "NSwag.ConsoleCore"),
        ("framework-paket", "Paket", "paket"),
    ] {
        actions.push(ecosystem_action(
            id,
            &format!("{label} (.NET)"),
            format!("dotnet tool install --global {package}"),
            ".NET · herramientas y frameworks",
            "Necesita el SDK 10 de .NET (o posterior). Se instala como herramienta global de dotnet.",
        ));
    }

    // `--force`: sin él, Mix pregunta «Do you trust and want to install…?
    // [Yn]» en la pestaña y la acción se quedaba esperando (28-11, VM nueva).
    // Quien pulsa «Instalar» ya ha aceptado.
    for (id, label, command) in [
        (
            "framework-phoenix",
            "Phoenix",
            "mix archive.install hex phx_new --force",
        ),
        (
            "framework-credo",
            "Credo",
            "mix escript.install hex credo --force",
        ),
        (
            "framework-ex-doc",
            "ExDoc",
            "mix escript.install hex ex_doc --force",
        ),
        (
            "framework-nerves",
            "Nerves",
            "mix archive.install hex nerves_bootstrap --force",
        ),
    ] {
        let mut action = ecosystem_action(
            id,
            &format!("{label} (Elixir)"),
            command.to_string(),
            "Elixir · frameworks y herramientas",
            "Necesita Elixir, Erlang y Mix. El comando instala la herramienta en el perfil de Mix.",
        );
        action.requires_cmd = Some("elixir:public_key".to_string());
        actions.push(action);
    }

    for (id, label, command) in [
        (
            "framework-dart-melos",
            "Melos",
            "dart pub global activate melos",
        ),
        (
            "framework-dart-mason",
            "Mason CLI",
            "dart pub global activate mason_cli",
        ),
        (
            "framework-dart-very-good",
            "Very Good CLI",
            "dart pub global activate very_good_cli",
        ),
        (
            "framework-dart-pana",
            "Pana",
            "dart pub global activate pana",
        ),
    ] {
        actions.push(ecosystem_action(
            id,
            &format!("{label} (Dart / Flutter)"),
            command.to_string(),
            "Dart / Flutter · herramientas y ecosistema",
            "Necesita Dart. Flutter puede instalarse aparte desde el gestor de dependencias del sistema.",
        ));
    }

    for (id, label, package) in [
        ("framework-luarocks-busted", "Busted", "busted"),
        ("framework-luarocks-luacheck", "Luacheck", "luacheck"),
        ("framework-luarocks-penlight", "Penlight", "penlight"),
        ("framework-luarocks-lpeg", "LPeg", "lpeg"),
    ] {
        actions.push(ecosystem_action(
            id,
            &format!("{label} (Lua)"),
            // En Windows, el intérprete bien puesto y `deploy_bin_dir` (los
            // `.bat` de busted o luacheck) en el PATH del usuario.
            if windows {
                format!(
                    "{LUAROCKS_INTERPRETER_FIX}luarocks install {package}{}",
                    user_path_append(
                        "luarocks config deploy_bin_dir",
                        "",
                        "Carpeta de programas de LuaRocks"
                    )
                )
            } else {
                format!("luarocks install {package}")
            },
            "Lua · frameworks y herramientas",
            "Necesita Lua y LuaRocks.",
        ));
        // El requisito sale de la primera palabra, que en Windows es el
        // `powershell` del arreglo: el de verdad es LuaRocks.
        if let Some(action) = actions.last_mut() {
            action.requires_cmd = Some("luarocks".to_string());
        }
    }

    for (id, label, packages) in [
        ("framework-conan", "Conan", "conan"),
        ("framework-meson", "Meson", "meson"),
        ("framework-platformio", "PlatformIO", "platformio"),
        ("framework-cppcheck", "Cppcheck", "cppcheck"),
        ("framework-clang-format", "clang-format", "clang-format"),
    ] {
        actions.push(ecosystem_action(
            id,
            &format!("{label} (C / C++)"),
            format!("{python_cmd} -m pip install --user {packages}"),
            "C / C++ · build y herramientas",
            "Necesita Python y pip; algunas herramientas también necesitan un compilador C/C++.",
        ));
    }

    for (id, label, package) in [
        ("framework-cabal-hlint", "HLint", "hlint"),
        ("framework-cabal-ormolu", "Ormolu", "ormolu"),
        ("framework-cabal-fourmolu", "Fourmolu", "fourmolu"),
        (
            "framework-cabal-hls",
            "Haskell Language Server",
            "haskell-language-server",
        ),
    ] {
        // En Windows el catálogo instala Haskell con GHCup, que trae HLS ya
        // compilado para cada GHC. Compilarlo con Cabal tarda más de una hora
        // y falla al desempaquetar: sus datos de prueba pasan de 260
        // caracteres de ruta (Cabal-7125, VM nueva, 29-11-2026).
        if windows && id == "framework-cabal-hls" {
            let mut hls = ecosystem_action(
                id,
                &format!("{label} (Haskell)"),
                "ghcup install hls".to_string(),
                "Haskell · herramientas y ecosistema",
                "Necesita GHCup. Instala la versión recomendada de HLS, ya compilada para tus versiones de GHC.",
            );
            hls.check_cmd = Some(GHCUP_HLS_DETECT.to_string());
            actions.push(hls);
            continue;
        }
        actions.push(ecosystem_action(
            id,
            &format!("{label} (Haskell)"),
            // Un Cabal recién instalado no tiene el índice de Hackage:
            // «The package list for 'hackage.haskell.org' does not exist» y
            // «Unknown package» (28-11, VM nueva). `cabal update` lo trae.
            // `--overwrite-policy=always`: «Actualizar» repite la orden y,
            // con el ejecutable ya instalado, cabal se negaba a pisarlo.
            format!(
                "cabal update && cabal install --overwrite-policy=always {package}{}",
                if windows { CABAL_INSTALLDIR_ON_PATH } else { "" }
            ),
            "Haskell · herramientas y ecosistema",
            "Necesita GHC y Cabal. En Windows, su carpeta de programas (cabal path --installdir) se añade al PATH del usuario.",
        ));
    }

    ecosystem_lifecycle_actions(actions, windows)
}

// ---- WSL ----

/// Una orden del gestor DENTRO de una distro, desde PowerShell y como root
/// (`-u root`): no depende de que la distro tenga sudo ni pide contraseña, y
/// vale para cualquier gestor de la tabla de `system_profile`. Va por
/// `sh -c` porque PowerShell se quedaría con el `&&`; las órdenes del gestor
/// no llevan comillas.
fn wsl_root(distro: &str, command: &str) -> String {
    format!(
        "wsl.exe -d {} -u root --exec sh -c {}",
        ps_single(distro),
        ps_single(command)
    )
}

/// Los gestores de imagen (rpm-ostree…) no existen dentro de WSL.
fn wsl_manager(pkg_manager: &str) -> Option<&'static super::system_profile::LinuxManager> {
    super::system_profile::manager(pkg_manager).filter(|manager| !manager.image_based)
}

fn as_root(command: &str) -> String {
    super::system_profile::apply_privilege(command, super::system_profile::Privilege::Root)
        .unwrap_or_else(|| command.to_string())
}

/// Una distro recién instalada no tiene índices: `apt` y `apk` refrescan
/// antes, y solo siguen si el refresco fue bien.
fn with_refresh(manager: &super::system_profile::LinuxManager, command: String) -> String {
    match manager.refresh {
        Some(refresh) => format!("{} && {command}", as_root(refresh)),
        None => command,
    }
}

/// Lo que baja paquetes: si falla y la distro no resuelve direcciones, lo dice.
/// El error del gestor («Unable to locate package») culpa al paquete.
fn wsl_root_online(distro: &str, command: &str) -> String {
    wsl_root(
        distro,
        &format!(
            "{command} || {{ code=$?; if command -v getent >/dev/null && ! getent hosts github.com >/dev/null; then echo; echo 'Esta distribución no tiene Internet: no resuelve direcciones. Cierra WSL con: wsl --shutdown, y vuelve a intentarlo.'; fi; exit $code; }}"
        ),
    )
}

fn wsl_package_install(distro: &str, pkg_manager: &str, packages: &str) -> Option<String> {
    let manager = wsl_manager(pkg_manager)?;
    let install = format!("{} {packages}", as_root(manager.commands.install));
    Some(wsl_root_online(distro, &with_refresh(manager, install)))
}

fn wsl_package_update(distro: &str, pkg_manager: &str) -> Option<String> {
    let manager = wsl_manager(pkg_manager)?;
    Some(wsl_root_online(distro, &as_root(manager.commands.update)))
}

/// Actualiza un paquete concreto dentro de la distro. Se mantiene separado
/// de la actualización global para que el submenú de cada herramienta tenga
/// un ciclo de vida real y no actualice todo el sistema por accidente.
fn wsl_package_update_one(distro: &str, pkg_manager: &str, package: &str) -> Option<String> {
    let manager = wsl_manager(pkg_manager)?;
    let update = format!("{} {package}", as_root(manager.commands.update_one));
    Some(wsl_root_online(distro, &with_refresh(manager, update)))
}

fn wsl_package_remove(distro: &str, pkg_manager: &str, package: &str) -> Option<String> {
    let manager = wsl_manager(pkg_manager)?;
    Some(wsl_root(
        distro,
        &format!("{} {package}", as_root(manager.commands.remove)),
    ))
}

fn wsl_aur_install(distro: &str, helper: &str, package: &str) -> String {
    format!(
        "wsl.exe -d {} -- {} -S --skipreview --noprovides --needed --noconfirm {}",
        ps_single(distro),
        helper,
        package
    )
}

fn wsl_aur_update(distro: &str, helper: &str, package: &str) -> String {
    format!(
        "wsl.exe -d {} -- {} -Syu --skipreview --noprovides --needed --noconfirm {}",
        ps_single(distro),
        helper,
        package
    )
}

fn wsl_aur_remove(distro: &str, helper: &str, package: &str) -> String {
    format!(
        "wsl.exe -d {} -- {} -Rns --noconfirm {}",
        ps_single(distro),
        helper,
        package
    )
}

/// Ejecuta un script dentro de WSL usando bash como intérprete único. Esto
/// evita que `;`, redirecciones o expresiones de REPL se interpreten en
/// PowerShell antes de llegar a la distro.
///
/// Con `--exec`: con `--`, WSL entrega la orden a la login shell de la
/// distro como una cadena y esa shell expande `$tmp`, `$(…)`… antes que
/// bash (`x=5; echo [$x]` imprimía `[]`). Windows PowerShell 5.1, además,
/// no sabe pasar comillas dobles a un programa: un script que las lleve viaja
/// en base64 y bash lo lee de una sustitución de proceso, de modo que la
/// entrada estándar sigue siendo la terminal (por si pide la contraseña).
fn wsl_script(distro: &str, script: &str) -> String {
    let script = if script.contains('"') {
        use base64::Engine;
        format!(
            "bash <(echo {} | base64 -d)",
            base64::engine::general_purpose::STANDARD.encode(script)
        )
    } else {
        script.to_string()
    };
    format!(
        "wsl.exe -d {} --exec bash -lc {}",
        ps_single(distro),
        ps_single(&script)
    )
}

fn wsl_tool_present(distro: &crate::wsl_env::InstalledDistro, tool: &PkgTool) -> bool {
    let has = |command: &str| {
        distro.shells.iter().any(|shell| shell == command)
            || distro.tools.iter().any(|tool| tool == command)
    };
    match tool.id {
        // Estos paquetes son deliberadamente compuestos: no se deben marcar
        // como instalados si falta el ejecutable que completa el toolchain.
        "pkg-node" => return has("node") && has("npm"),
        "pkg-rust" => return has("rustc") && has("cargo"),
        "pkg-gcc" => return has("gcc") && has("g++"),
        "pkg-clang" => return has("clang") && has("clang++"),
        _ => {}
    }
    if tool.cmd == "bash" || tool.cmd == "zsh" || tool.cmd == "fish" || tool.cmd == "sh" {
        distro.shells.iter().any(|shell| shell == tool.cmd)
    } else {
        distro.tools.iter().any(|command| command == tool.cmd)
    }
}

/// Crea el ciclo de vida de una entrada del catálogo Linux dentro de WSL. El
/// mismo objeto describe la herramienta en Linux y aquí: nombre de paquete,
/// ejecutable, verificación, grupo y si es segura de desinstalar.
fn wsl_tool_actions(
    distro: &crate::wsl_env::InstalledDistro,
    tool: &PkgTool,
    subgroup: &str,
    item: &str,
    aur_helper: Option<&str>,
    t: &Translator,
) -> Vec<InstallAction> {
    let package = tool.package_for(distro.package_manager.as_deref().unwrap_or_default());
    let aur_package = if distro.package_manager.as_deref() == Some("pacman") {
        tool.aur_package.zip(aur_helper)
    } else {
        None
    };
    let Some((package, source)) = package
        .map(|package| (package, "gestor de paquetes"))
        .or_else(|| aur_package.map(|(package, _)| (package, "AUR")))
    else {
        // Un paquete AUR sin paru/yay no debe generar una acción que parezca
        // instalable. El bloque de la distro ofrece el bootstrap del ayudante
        // cuando procede.
        return Vec::new();
    };
    let label = tool_label(tool.label_key, tool.label, t);
    let present = wsl_tool_present(distro, tool);
    let package_manager = distro.package_manager.as_deref().unwrap_or_default();
    let is_aur = source == "AUR";
    let install_command = if is_aur {
        wsl_aur_install(distro.name.as_str(), aur_helper.unwrap_or("paru"), package)
    } else {
        wsl_package_install(distro.name.as_str(), package_manager, package)
            .expect("package_for solo devuelve gestores soportados")
    };
    let update_command = if is_aur {
        Some(wsl_aur_update(
            distro.name.as_str(),
            aur_helper.unwrap_or("paru"),
            package,
        ))
    } else {
        wsl_package_update_one(distro.name.as_str(), package_manager, package)
    };
    let remove_command = if tool.core {
        None
    } else if is_aur {
        Some(wsl_aur_remove(
            distro.name.as_str(),
            aur_helper.unwrap_or("paru"),
            package,
        ))
    } else {
        wsl_package_remove(distro.name.as_str(), package_manager, package)
    };
    let base_id = tool.id.strip_prefix("pkg-").unwrap_or(tool.id);
    let hint = if matches!(tool.cmd, "bash" | "zsh" | "fish" | "sh") {
        t.tp(
            "action.wslInsideInstall.shellHint",
            &[
                ("distro", distro.name.clone()),
                ("command", tool.cmd.to_string()),
            ],
            "Se instala solo dentro de {distro}. Para convertirlo en shell predeterminada usa chsh -s $(command -v {command}).",
        )
    } else {
        t.tp(
            "action.wslInsideInstall.hint",
            &[("distro", distro.name.clone())],
            "Se instala solo dentro de {distro}.",
        )
    };
    let mut actions = Vec::new();
    if !present {
        actions.push(
            InstallAction::new(
                format!("wsl-{}-{base_id}", safe_id(&distro.name)),
                t.tp(
                    "action.wslInsideInstall",
                    &[("tool", label.clone()), ("distro", distro.name.clone())],
                    "Instalar {tool} en {distro}",
                ),
                install_command,
            )
            .short(t.tp(
                "action.wslInsideInstallShort",
                &[("tool", label.clone())],
                "Instalar {tool}",
            ))
            .powershell()
            .group(WSL_GROUP)
            .subgroup(subgroup)
            .subgroup_item(item)
            .installed(false)
            .hint(hint),
        );
    } else {
        if let Some(command) = update_command {
            actions.push(
                InstallAction::new(
                    format!("wsl-{}-{base_id}-update", safe_id(&distro.name)),
                    format!("Actualizar {label} ({})", distro.name),
                    command,
                )
                .short(format!("Actualizar {label}"))
                .powershell()
                .group(WSL_GROUP)
                .subgroup(subgroup)
                .subgroup_item(item)
                .verb("Actualizar")
                .installed(true),
            );
        }
        if let Some(command) = remove_command {
            actions.push(
                InstallAction::new(
                    format!("wsl-{}-{base_id}-uninstall", safe_id(&distro.name)),
                    format!("Desinstalar {label} ({})", distro.name),
                    command,
                )
                .short(format!("Desinstalar {label}"))
                .powershell()
                .group(WSL_GROUP)
                .subgroup(subgroup)
                .subgroup_item(item)
                .verb("Desinstalar")
                .installed(true),
            );
        }
        if let Some(verify) = tool.verify {
            actions.push(
                InstallAction::new(
                    format!("wsl-{}-{base_id}-version", safe_id(&distro.name)),
                    format!("Ver versión de {label}"),
                    wsl_script(distro.name.as_str(), verify),
                )
                .short(format!("Ver versión de {label}"))
                .powershell()
                .group(WSL_GROUP)
                .subgroup(subgroup)
                .subgroup_item(item)
                .verb("Versión")
                .installed(true),
            );
        }
    }
    if let Some(description) = action_description(tool.id) {
        for action in &mut actions {
            action.description = Some(description.to_string());
        }
    }
    actions
}

/// Cómo se instala no viene a cuento al desinstalar.
fn blesh_hint(action: InstallAction) -> InstallAction {
    if action.id.ends_with("-uninstall") {
        action
    } else {
        action.hint(BLESH_HINT)
    }
}

/// ble.sh dentro de una distro: instalar si la sonda no encontró su marcador;
/// si lo encontró, actualizar y desinstalar.
fn wsl_blesh_actions(distro: &crate::wsl_env::InstalledDistro) -> Vec<InstallAction> {
    let blesh = crate::terminal::shell_assist::BLESH;
    let present = distro.tools.iter().any(|tool| tool == blesh.marker);
    let id = format!("wsl-{}-blesh", safe_id(&distro.name));
    // Bajo su distro, como el resto de herramientas de WSL. El título corto
    // sigue llevando la distro: así se distingue en una búsqueda de «ble.sh».
    let subgroup = format!("{} · {}", distro.name, distro.shell);
    let install_script = format!(
        "{}{}",
        blesh_prerequisites(distro.package_manager.as_deref()),
        blesh_install_script()
    );
    let mut actions = Vec::new();
    if present {
        let update = format!("Actualizar ble.sh ({})", distro.name);
        actions.push(
            InstallAction::new(
                format!("{id}-update"),
                &update,
                wsl_script(distro.name.as_str(), &install_script),
            )
            .short(update)
            .verb("Actualizar")
            .installed(true),
        );
        let uninstall = format!("Desinstalar ble.sh ({})", distro.name);
        actions.push(
            InstallAction::new(
                format!("{id}-uninstall"),
                &uninstall,
                wsl_script(distro.name.as_str(), BLESH_UNINSTALL_SCRIPT),
            )
            .short(uninstall)
            .verb("Desinstalar")
            .installed(true),
        );
    } else {
        let install = format!("Instalar ble.sh ({})", distro.name);
        actions.push(
            InstallAction::new(
                id,
                &install,
                wsl_script(distro.name.as_str(), &install_script),
            )
            .short(install)
            .installed(false),
        );
    }
    actions
        .into_iter()
        .map(|action| {
            blesh_hint(action)
                .powershell()
                .group(WSL_GROUP)
                .subgroup(subgroup.clone())
                .subgroup_item(BLESH_SUBGROUP)
                .description(action_description("blesh").unwrap_or_default())
        })
        .collect()
}

/// ble.sh en Linux: el mismo script, dentro de `bash -c` para que funcione
/// aunque la pestaña sea zsh o fish.
fn linux_blesh_actions() -> Vec<InstallAction> {
    let marker = crate::terminal::shell_assist::BLESH.marker;
    vec![
        InstallAction::new(
            "blesh",
            "Instalar ble.sh (sugerencias y colores en bash)",
            format!("bash -c '{}'", blesh_install_script()),
        )
        .short("Instalar en tu usuario")
        .check(Some(marker)),
        InstallAction::new(
            "blesh-update",
            "Actualizar ble.sh",
            format!("bash -c '{}'", blesh_install_script()),
        )
        .short("Reinstalar la versión verificada")
        .verb("Actualizar")
        .requires(Some(marker)),
        InstallAction::new(
            "blesh-uninstall",
            "Desinstalar ble.sh",
            BLESH_UNINSTALL_SCRIPT,
        )
        .short("Desinstalar de tu usuario")
        .verb("Desinstalar")
        .requires(Some(marker)),
    ]
    .into_iter()
    .map(|action| {
        blesh_hint(action)
            .group(SHELL_ADDONS_GROUP)
            .subgroup(BLESH_SUBGROUP)
    })
    .collect()
}

fn wsl_aur_bootstrap_action(
    distro: &crate::wsl_env::InstalledDistro,
    subgroup: &str,
) -> InstallAction {
    let script = "sudo pacman -S --needed --noconfirm base-devel git && tmp=$(mktemp -d) && git clone https://aur.archlinux.org/paru-bin.git $tmp/paru-bin && cd $tmp/paru-bin && makepkg -si --noconfirm; status=$?; rm -rf $tmp; exit $status";
    InstallAction::new(
        format!("wsl-{}-aur-helper", safe_id(&distro.name)),
        format!("Instalar ayudante AUR (paru) en {}", distro.name),
        wsl_script(distro.name.as_str(), script),
    )
    .short("Instalar paru")
    .powershell()
    .group(WSL_GROUP)
    .subgroup(subgroup)
    .installed(false)
    .hint("Necesario para instalar paquetes que solo están en AUR dentro de esta distro.")
}

/// Instalar una distribución de las que ofrece Microsoft.
fn wsl_distro_action(name: &str, friendly: &str, t: &Translator) -> InstallAction {
    let shown = if friendly.is_empty() { name } else { friendly };
    let install_label = t.tp(
        "action.wslDistroInstall",
        &[("distro", shown.to_string())],
        "Instalar {distro}",
    );
    InstallAction::new(
        format!("{WSL_DISTRO}{}", safe_id(name)),
        &install_label,
        wsl_distro_install_command(name),
    )
    .short(install_label)
    .powershell()
    .group(WSL_GROUP)
    .subgroup("Distribuciones disponibles")
    .installed(false)
    .hint(t.tp(
        "action.wslDistroInstall.hint",
        &[("name", name.to_string())],
        "Nombre WSL: {name}. Windows puede pedir reinicio o la creación del usuario Linux.",
    ))
    .description(super::descriptions::distro_description(name))
}

/// La distribución `slug` sin abrirla al acabar: abrirla pregunta el usuario y
/// la contraseña de Linux, y en la cola nadie contesta. Los pide la primera
/// pestaña que se abra en ella.
pub(crate) fn wsl_distro_unattended(
    slug: &str,
    online: &[crate::wsl_env::OnlineDistro],
    t: &Translator,
) -> Option<InstallAction> {
    let mut action = online
        .iter()
        .map(|distro| (distro.name.as_str(), distro.friendly_name.as_str()))
        .chain(crate::wsl_env::FALLBACK_ONLINE.iter().copied())
        .find(|(name, _)| safe_id(name) == slug)
        .map(|(name, friendly)| wsl_distro_action(name, friendly, t))?;
    action.command = action
        .command
        .replace("wsl.exe --install -d ", "wsl.exe --install --no-launch -d ");
    Some(action)
}

/// Lo de WSL que ofrece el instalador, que no puede preguntar a WSL: las
/// distribuciones y los programas de Linux, que van en las elegidas. ble.sh no
/// está: es del usuario de la distribución, que aún no existe.
pub fn wsl_installer_actions(t: &Translator) -> Vec<InstallAction> {
    let distros = crate::wsl_env::FALLBACK_ONLINE.iter().map(|(name, friendly)| {
        wsl_distro_action(name, friendly, t)
            .subgroup_item(*friendly)
            .subgroup_description("Cada una es un Linux completo dentro de Windows. Si WSL no está activado, se activa antes: Windows pide reiniciar y la instalación sigue al volver a abrir WTerminal.")
    });
    let tools = LINUX_TOOLS.iter().filter(|tool| tool.id != "pkg-bash").map(|tool| {
        let label = tool_label(tool.label_key, tool.label, t);
        let base = tool.id.strip_prefix("pkg-").unwrap_or(tool.id);
        InstallAction::new(format!("{WSL_TOOL}{base}"), &label, "")
            .group(WSL_GROUP)
            .subgroup("Programas para las distribuciones elegidas")
            .subgroup_description("Se instalan en cada distribución que marques arriba o, si no marcas ninguna, en la que ya tengas.")
            .description(action_description(tool.id).unwrap_or_default())
            .subgroup_item(label)
            .installed(false)
    });
    distros.chain(tools).collect()
}

/// Todo WSL vive bajo un único apartado; dentro, cada bloque (la plataforma, el
/// catálogo de distribuciones y cada distro instalada) es un subgrupo
/// plegable. Antes cada bloque era un apartado de primer nivel y en un Windows
/// con dos o tres distros el panel se convertía en una lista interminable de
/// cabeceras "WSL · ...".
pub(crate) fn wsl_actions(wsl: Option<&WslContext>, t: &Translator) -> Vec<InstallAction> {
    let Some(wsl) = wsl.filter(|context| context.available) else {
        return vec![InstallAction::new(
            WSL_BASE_ID,
            "Activar WSL",
            wsl_platform_install_command(),
        )
        .short("Activar la plataforma WSL")
        .powershell()
        .group(WSL_GROUP)
        .subgroup("WSL (plataforma)")
        .hint(
            "Instala únicamente la plataforma WSL. Después podrás elegir la distribución desde \
             este panel; puede pedir reinicio.",
        )];
    };

    let mut actions = vec![
        // wsl.exe escribe en UTF-16LE por defecto y la consola lo interpreta
        // con su página de códigos: el listado llegaba vacío o ilegible.
        // WSL_UTF8=1 (WSL 0.64+) hace que emita UTF-8 normal.
        InstallAction::new(
            "wsl-list",
            "Ver distribuciones instaladas",
            "$env:WSL_UTF8=1; wsl.exe --list --verbose",
        )
        .short("Ver distribuciones instaladas")
        .powershell()
        .group(WSL_GROUP)
        .subgroup("WSL (plataforma)")
        .verb("Ver")
        .installed(true),
        InstallAction::new(
            "wsl-update",
            "Actualizar el núcleo de WSL",
            "wsl.exe --update",
        )
        .short("Actualizar el núcleo de WSL")
        .powershell()
        .group(WSL_GROUP)
        .subgroup("WSL (plataforma)")
        .verb("Actualizar")
        .installed(true),
        // 15-12 (Romen: «pon y quita, no solo pon»): lo que «Activar WSL»
        // pone, esto lo quita. Las distribuciones se quitan antes, cada una
        // desde su apartado, porque desactivar WSL no borra sus discos.
        InstallAction::new(
            "wsl-disable",
            "Desactivar WSL",
            WSL_PLATFORM_DISABLE,
        )
        .short("Desactivar la plataforma WSL")
        .powershell()
        .needs_admin()
        .group(WSL_GROUP)
        .subgroup("WSL (plataforma)")
        .verb("Desactivar")
        .installed(true)
        .hint(
            "Quita WSL de Windows (el paquete de WSL y el Subsistema de Windows para Linux); no \
             toca la plataforma de máquina virtual, que usan también Docker y otras. Las \
             distribuciones que queden no se borran: desinstálalas antes desde su apartado si \
             quieres recuperar el espacio. Pide reiniciar Windows.",
        ),
    ];

    let installed_names: Vec<String> = wsl
        .installed
        .iter()
        .map(|distro| distro.name.to_lowercase())
        .collect();
    for distro in &wsl.online {
        if installed_names.contains(&distro.name.to_lowercase()) {
            continue;
        }
        actions.push(wsl_distro_action(&distro.name, &distro.friendly_name, t));
    }

    for distro in &wsl.installed {
        // Si la distro no respondió no se inventan instalaciones pendientes:
        // podrían estar ya presentes. El selector la conserva y el usuario
        // puede refrescar cuando WSL vuelva a estar disponible. Con una
        // detección buena anterior se usa ese inventario: un fallo pasajero
        // no borra todas sus acciones (79 en Alpine en la auditoría).
        if (distro.probe_error || distro.listing_error) && !distro.previous_inventory {
            continue;
        }
        let subgroup = format!("{} · {}", distro.name, distro.shell);
        let pkg_manager = distro.package_manager.as_deref().unwrap_or_default();

        // El inventario y el catálogo son compartidos con Linux; así WSL no
        // se queda atrás cuando se añade un nuevo lenguaje o herramienta.
        let aur_helper = ["paru", "yay"]
            .iter()
            .find(|helper| distro.tools.iter().any(|tool| tool == **helper))
            .copied();
        if pkg_manager == "pacman"
            && aur_helper.is_none()
            && LINUX_TOOLS
                .iter()
                .any(|tool| tool.aur_package.is_some() && tool.package_for(pkg_manager).is_none())
        {
            actions.push(wsl_aur_bootstrap_action(distro, &subgroup));
        }
        for tool in LINUX_TOOLS.iter() {
            if tool
                .requires_shell
                .is_some_and(|shell| !distro.shells.iter().any(|present| present == shell))
            {
                continue;
            }
            // La distro es el subgrupo y la herramienta su hijo: antes cada
            // herramienta era el subgrupo y repetía siete tarjetas, una por
            // distro («Instalar Dart… dentro de Ubuntu», «… de Fedora»…).
            let tool_item = tool_label(tool.label_key, tool.label, t);
            actions.extend(wsl_tool_actions(
                distro, tool, &subgroup, &tool_item, aur_helper, t,
            ));
        }
        if distro.shells.iter().any(|shell| shell == "bash") {
            actions.extend(wsl_blesh_actions(distro));
        }
        /* Legacy implementation replaced by the shared catalog above.
            // clave,    etiqueta,        paquete,       ya presente,                                   es una shell
            ("bash",   "bash",           "bash",        distro.shells.iter().any(|s| s == "bash"),      true),
            ("zsh",    "zsh",            "zsh",         distro.shells.iter().any(|s| s == "zsh"),       true),
            ("fish",   "fish",           "fish",        distro.shells.iter().any(|s| s == "fish"),      true),
            ("node",   "Node.js + npm",  "nodejs npm",  distro.tools.iter().any(|s| s == "node"),       false),
            ("git",    "Git",            "git",         distro.tools.iter().any(|s| s == "git"),        false),
            ("python", "Python",         python_pkg,    distro.tools.iter().any(|s| s == "python3"),    false),
        ];

        for (key, label, package, present, shell_hint) in candidates {
            if present {
                continue;
            }
            let Some(command) = wsl_package_install(&distro.name, pkg_manager, package) else {
                continue;
            };
            let tool = if label == "Node.js + npm" {
                t.t("tool.nodeNpm", label)
            } else {
                label.to_string()
            };
            let hint = if shell_hint {
                t.tp(
                    "action.wslInsideInstall.shellHint",
                    &[
                        ("distro", distro.name.clone()),
                        ("command", key.to_string()),
                    ],
                    "Se instala solo dentro de {distro}. Para convertirlo en shell predeterminada usa chsh -s $(command -v {command}).",
                )
            } else {
                t.tp(
                    "action.wslInsideInstall.hint",
                    &[("distro", distro.name.clone())],
                    "Se instala solo dentro de {distro}.",
                )
            };
            actions.push(
                InstallAction::new(
                    format!("wsl-{}-{key}", safe_id(&distro.name)),
                    t.tp(
                        "action.wslInsideInstall",
                        &[("tool", tool.clone()), ("distro", distro.name.clone())],
                        "Instalar {tool} en {distro}",
                    ),
                    command,
                )
                .short(t.tp(
                    "action.wslInsideInstallShort",
                    &[("tool", tool)],
                    "Instalar {tool}",
                ))
                .powershell()
                .group(WSL_GROUP)
                .subgroup(&subgroup)
                .installed(false)
                .hint(hint),
            );
        }
        */

        // Lo que «Instalar <distro>» pone: `wsl --unregister` borra la
        // distro con todo su disco (no hay papelera), por eso lo dice.
        actions.push(
            InstallAction::new(
                format!("wsl-{}-unregister", safe_id(&distro.name)),
                t.tp(
                    "action.wslDistroUnregister",
                    &[("distro", distro.name.clone())],
                    "Desinstalar {distro}",
                ),
                format!("wsl.exe --unregister {}", ps_single(&distro.name)),
            )
            .short(t.tp(
                "action.wslDistroUnregisterShort",
                &[("distro", distro.name.clone())],
                "Desinstalar {distro} y borrar su disco",
            ))
            .powershell()
            .group(WSL_GROUP)
            .subgroup(&subgroup)
            .verb("Desinstalar")
            .installed(true)
            .hint(t.t(
                "action.wslDistroUnregister.hint",
                "Borra la distribución y TODO lo que hay dentro (archivos, paquetes, usuario). No se puede deshacer: copia antes lo que quieras conservar (por ejemplo con «wsl --export»).",
            )),
        );

        if let Some(command) = wsl_package_update(&distro.name, pkg_manager) {
            actions.push(
                InstallAction::new(
                    format!("wsl-{}-update", safe_id(&distro.name)),
                    t.tp(
                        "action.wslDistroUpdate",
                        &[("distro", distro.name.clone())],
                        "Actualizar paquetes de {distro}",
                    ),
                    command,
                )
                .short(t.t(
                    "action.wslDistroUpdateShort",
                    "Actualizar paquetes de la distro",
                ))
                .powershell()
                .group(WSL_GROUP)
                .subgroup(&subgroup)
                .verb("Actualizar")
                .installed(true),
            );
        }
    }

    actions
}

// ---- Catálogos por plataforma ----

fn windows_actions(
    wsl: Option<&WslContext>,
    projects_folder: &str,
    t: &Translator,
) -> Vec<InstallAction> {
    let mut actions: Vec<InstallAction> = WINDOWS_TOOLS
        .iter()
        .chain(WINDOWS_VIEWERS.iter())
        .flat_map(|tool| windows_tool_actions(tool, t))
        .collect();
    actions.extend(windows_msys2_toolchain_actions());
    actions.extend(windows_msys2_ocaml_actions());
    actions.extend(windows_haskell_actions());
    actions.extend(windows_php_composer_actions());
    actions.extend(windows_ruby_devkit_actions());
    actions.extend(
        WINDOWS_CHOCOLATEY_TOOLS
            .iter()
            .flat_map(|tool| chocolatey_tool_actions(tool, t)),
    );
    actions.extend(windows_ahk2exe_actions());
    actions.extend(windows_kotlin_actions());
    actions.extend(windows_code_editor_actions(t));
    actions.extend(windows_virtualization_actions());

    // Mismo subgrupo que la herramienta 'docker' de WINDOWS_TOOLS: así
    // instalar, actualizar, verificar y arrancar Docker caen todas bajo un
    // único plegable en vez de repartirse por el panel.
    actions.extend(in_subgroup(
        DOCKER_GROUP,
        "Docker Desktop",
        vec![
            InstallAction {
                command: "docker --version; if ($LASTEXITCODE -eq 0) { docker info }".to_string(),
                ..docker_check_action()
            }
            .powershell(),
            InstallAction {
                command: "docker image ls; if ($LASTEXITCODE -eq 0) { docker ps -a }".to_string(),
                ..docker_list_action()
            }
            .powershell(),
            InstallAction::new(
                "docker-start-win",
                "Iniciar Docker Desktop",
                "Start-Process (Join-Path $env:ProgramFiles 'Docker\\Docker\\Docker Desktop.exe')",
            )
            .short("Iniciar Docker Desktop")
            .powershell()
            .hint("La app ya intenta arrancarlo sola al abrirse; esto es por si quieres forzarlo.")
            .verb("Iniciar")
            .requires(Some("docker")),
        ],
    ));

    actions.extend(in_subgroup(
        ADB_GROUP,
        ADB_SUBGROUP,
        vec![
            InstallAction::new(
                "adb-install",
                "Instalar ADB / Android Platform Tools",
                ADB_INSTALL_PS.clone(),
            )
            .short("Instalar (descarga oficial de Google)")
            .powershell()
            .hint(
                "Descarga oficial de Google (no usa winget: su paquete de platform-tools suele \
                 fallar por hash desactualizado). Instala en %LOCALAPPDATA%\\Android y lo añade al \
                 PATH del usuario: abre una pestaña nueva para usar \"adb\" desde cualquier ruta.",
            )
            .check(Some("adb")),
            InstallAction::new(
                "adb-update",
                "Actualizar ADB a la última versión",
                ADB_INSTALL_PS.clone(),
            )
            .short("Actualizar a la última versión")
            .powershell()
            .hint("Vuelve a descargar la última versión oficial y sobrescribe la actual.")
            .verb("Actualizar")
            .requires(Some("adb")),
            InstallAction::new("adb-check", "Ver dispositivos ADB conectados", "adb devices")
                .short("Ver dispositivos conectados")
                .verb("Ver")
                .requires(Some("adb")),
            InstallAction::new("adb-version", "Ver versión de ADB", "adb version")
                .short("Ver versión instalada")
                .verb("Versión")
                .requires(Some("adb")),
            InstallAction::new(
                "adb-uninstall",
                "Desinstalar ADB / Android Platform Tools",
                ADB_UNINSTALL_PS.clone(),
            )
            .short("Desinstalar del sistema")
            .powershell()
            .verb("Desinstalar")
            .requires(Some("adb"))
            .hint(
                "Borra la carpeta que instaló esta app y limpia su entrada del PATH de usuario. Si \
                 instalaste ADB con Android Studio, elimínalo desde su gestor de SDK.",
            ),
            InstallAction::new(
                "adb-authorize",
                "Reiniciar ADB y volver a pedir autorización",
                "adb kill-server; if ($LASTEXITCODE -eq 0) { adb devices }",
            )
            .short("Reiniciar y volver a pedir autorización")
            .powershell()
            .verb("Reiniciar")
            .hint(
                "Para un dispositivo que aparece como \"unauthorized\": desbloquea la pantalla del \
                 móvil y acepta el diálogo de depuración USB que saldrá al reiniciar el servidor.",
            )
            .requires(Some("adb")),
        ],
    ));

    actions.extend(in_subgroup(
        SSH_GROUP,
        SSH_SUBGROUP,
        vec![
            InstallAction::new(
                "winget-ssh",
                "Instalar cliente SSH (OpenSSH)",
                "Add-WindowsCapability -Online -Name OpenSSH.Client~~~~0.0.1.0",
            )
            .short("Instalar como capacidad de Windows")
            .powershell()
            .hint("En Windows 10 (1809+)/11 casi siempre ya viene instalado.")
            .check(Some(OPENSSH_CLIENT_CAPABILITY)),
            InstallAction::new("ssh-check", "Ver versión de SSH instalada", "ssh -V")
                .short("Ver versión instalada")
                .verb("Versión")
                .requires(Some(OPENSSH_CLIENT_CAPABILITY)),
            InstallAction::new(
                "winget-ssh-uninstall",
                "Desinstalar cliente SSH (OpenSSH)",
                "Remove-WindowsCapability -Online -Name OpenSSH.Client~~~~0.0.1.0",
            )
            .short("Desinstalar del sistema")
            .powershell()
            .verb("Desinstalar")
            .requires(Some(OPENSSH_CLIENT_CAPABILITY_ONLY))
            .hint(
                "OpenSSH es una capacidad opcional de Windows; quitarla requiere permisos de \
                 administrador. Solo se ofrece si esa capacidad está instalada: un OpenSSH \
                 instalado de otra forma (WinGet, Git) no se quita desde aquí.",
            ),
        ],
    ));

    actions.push(python_pip_action("windows", None, "python"));
    actions.extend(pyreadline3_actions());
    actions.push(elixir_otp_action("windows", None));
    actions.extend(ecosystem_actions("python", "npm", true));
    actions.extend(ai_actions("windows", "python", "npm", t));
    actions.push(
        InstallAction::new(
            "psreadline-predictions",
            "PSReadLine con predicciones (Windows PowerShell)",
            format!(
                "if ($PSVersionTable.PSEdition -eq 'Core') {{ & (Join-Path $env:SystemRoot 'System32\\WindowsPowerShell\\v1.0\\powershell.exe') -NoProfile -ExecutionPolicy Bypass -Command {{ {PSREADLINE_INSTALL_BLOCK} }} }} else {{ {PSREADLINE_INSTALL_BLOCK} }}"
            ),
        )
        .short("Actualizar PSReadLine de Windows PowerShell")
        .group(SHELL_ADDONS_GROUP)
        .subgroup("PSReadLine · sugerencias y colores")
        .verb("Instalar")
        .hint("Windows PowerShell 5.1 trae PSReadLine 2.0, sin sugerencias del historial. La versión actual las muestra en gris mientras escribes (→ para aceptarlas). PowerShell 7 ya la incluye. Se instala solo para tu usuario.")
        .powershell()
        .check(Some(PSREADLINE_DETECT)),
    );
    // Lo que puso la anterior, solo eso: la PSReadLine de tu usuario. La que
    // trae Windows (2.0) se queda (15-12: «pon y quita, no solo pon»).
    actions.push(
        InstallAction::new(
            "psreadline-predictions-uninstall",
            "Quitar PSReadLine con predicciones (Windows PowerShell)",
            format!(
                "& (Join-Path $env:SystemRoot 'System32\\WindowsPowerShell\\v1.0\\powershell.exe') -NoProfile -ExecutionPolicy Bypass -Command {{ {PSREADLINE_UNINSTALL_BLOCK} }}"
            ),
        )
        .short("Volver a la PSReadLine de Windows")
        .group(SHELL_ADDONS_GROUP)
        .subgroup("PSReadLine · sugerencias y colores")
        .verb("Desinstalar")
        .hint("Quita la PSReadLine instalada para tu usuario; Windows PowerShell vuelve a la 2.0 que trae Windows, sin predicciones. Si hay pestañas de Windows PowerShell abiertas, ciérralas antes: la tienen cargada.")
        .powershell()
        .requires(Some(PSREADLINE_DETECT)),
    );

    actions.push(
        // --include-unknown alcanza también a los programas cuya versión
        // instalada winget no puede leer, que si no quedaban fuera.
        InstallAction::new(
            "winget-upgrade",
            "Actualizar todo con winget",
            updates::winget_upgrade_all(crate::preferences::current().update_reinstall),
        )
        .powershell()
        .verb("Actualizar"),
    );
    // 15-12: un «Actualizar» por origen y uno con todos (`updates`).
    actions.extend(updates::windows_update_actions(
        &updates::skipped_sources(),
        crate::preferences::current().update_reinstall,
    ));
    actions.push(git_pull_projects_action(projects_folder));
    actions.extend(wsl_actions(wsl, t));
    actions
}

/// GCC, GFortran y GDB no son instaladores WinGet independientes fiables en
/// Windows. MSYS2 sí publica un entorno UCRT64 mantenido y su propio `pacman`;
/// se instala la base con WinGet, se añaden los tres paquetes y se incorpora
/// la carpeta `ucrt64\\bin` al PATH del usuario. Así el selector de REPL y
/// las acciones posteriores ven los ejecutables reales, no una instalación
/// ficticia de la base de MSYS2.
/// Actualizar la toolchain UCRT64 de MSYS2; también lo usa «Actualizar las
/// herramientas de los lenguajes» (`updates`).
fn msys2_toolchain_update_command() -> String {
    format!(
        "{MSYS2_ROOTS} $root = $roots | Where-Object {{ Test-Path (Join-Path $_ 'usr\\bin\\bash.exe') }} | Select-Object -First 1; if (-not $root) {{ throw 'MSYS2 no está instalado.' }}; $bash = Join-Path $root 'usr\\bin\\bash.exe'; {MSYS2_CORE_UPDATE}& $bash -lc 'pacman -Syu --noconfirm; pacman -S --needed --noconfirm {MSYS2_PACKAGES}'; if ($LASTEXITCODE -ne 0) {{ throw 'MSYS2 no pudo actualizar la toolchain UCRT64.' }}"
    )
}

fn windows_msys2_toolchain_actions() -> Vec<InstallAction> {
    let install = format!(
        "{MSYS2_ROOTS} $root = $roots | Where-Object {{ Test-Path (Join-Path $_ 'usr\\bin\\bash.exe') }} | Select-Object -First 1; if (-not $root) {{ {}; $global:wtUninstallEntries = $null; {MSYS2_ROOTS} $root = $roots | Where-Object {{ Test-Path (Join-Path $_ 'usr\\bin\\bash.exe') }} | Select-Object -First 1 }}; if (-not $root) {{ throw 'MSYS2 se instaló, pero no se encontró su raíz.' }}; $bash = Join-Path $root 'usr\\bin\\bash.exe'; {MSYS2_CORE_UPDATE}& $bash -lc 'pacman -Syu --noconfirm; pacman -S --needed --noconfirm {MSYS2_PACKAGES}'; if ($LASTEXITCODE -ne 0) {{ throw 'MSYS2 no pudo instalar la toolchain UCRT64.' }}; $bin = Join-Path $root 'ucrt64\\bin'; $userPath = [Environment]::GetEnvironmentVariable('Path', 'User'); if (-not (($userPath -split ';') -contains $bin)) {{ [Environment]::SetEnvironmentVariable('Path', (($userPath.TrimEnd(';') + ';' + $bin).Trim(';')), 'User') }}; $env:Path = $bin + ';' + $env:Path",
        winget_install_command("MSYS2.MSYS2")
    );
    let update = msys2_toolchain_update_command();
    let uninstall = format!(
        "{MSYS2_ROOTS} $root = $roots | Where-Object {{ Test-Path (Join-Path $_ 'usr\\bin\\bash.exe') }} | Select-Object -First 1; if (-not $root) {{ throw 'MSYS2 no está instalado.' }}; $bash = Join-Path $root 'usr\\bin\\bash.exe'; & $bash -lc 'pacman -Rns --noconfirm {MSYS2_PACKAGES}'; if ($LASTEXITCODE -ne 0) {{ throw 'MSYS2 no pudo desinstalar la toolchain UCRT64.' }}"
    );
    vec![
        InstallAction::new(
            "windows-msys2-toolchain",
            "Instalar GCC, Fortran y GDB (MSYS2 UCRT64)",
            install,
        )
        .short("Instalar con MSYS2 y pacman")
        .powershell()
        .group(LANGUAGES_GROUP)
        .subgroup("MSYS2 UCRT64")
        .subgroup_item("GCC · Fortran · GDB (MSYS2)")
        .check(Some(MSYS2_DETECT))
        .hint(
            "Instala MSYS2 desde WinGet y después GCC, GFortran y GDB desde el repositorio UCRT64. Si la primera actualización cambia el núcleo de MSYS2, la acción la repite sola.",
        ),
        InstallAction::new(
            "windows-msys2-toolchain-update",
            "Actualizar GCC, Fortran y GDB (MSYS2 UCRT64)",
            update,
        )
        .short("Actualizar con pacman")
        .powershell()
        .group(LANGUAGES_GROUP)
        .subgroup("MSYS2 UCRT64")
        .subgroup_item("GCC · Fortran · GDB (MSYS2)")
        .verb("Actualizar")
        .requires(Some(MSYS2_DETECT)),
        InstallAction::new(
            "windows-msys2-toolchain-uninstall",
            "Desinstalar GCC, Fortran y GDB (MSYS2 UCRT64)",
            uninstall,
        )
        .short("Desinstalar paquetes de MSYS2")
        .powershell()
        .group(LANGUAGES_GROUP)
        .subgroup("MSYS2 UCRT64")
        .subgroup_item("GCC · Fortran · GDB (MSYS2)")
        .verb("Desinstalar")
        .requires(Some(MSYS2_DETECT)),
        InstallAction::new(
            "windows-msys2-toolchain-version",
            "Ver versión de GCC (MSYS2 UCRT64)",
            concat!(msys2_roots!(), " $gcc = $roots | ForEach-Object { Join-Path $_ 'ucrt64\\bin\\gcc.exe' } | Where-Object { Test-Path $_ } | Select-Object -First 1; if ($gcc) { & $gcc --version } else { throw 'GCC de MSYS2 no está instalado.' }"),
        )
        .short("Ver versión instalada")
        .powershell()
        .group(LANGUAGES_GROUP)
        .subgroup("MSYS2 UCRT64")
        .subgroup_item("GCC · Fortran · GDB (MSYS2)")
        .verb("Versión")
        .requires(Some(MSYS2_DETECT)),
    ]
}

/// OCaml sí tiene un paquete UCRT64 independiente en MSYS2. Se mantiene como
/// acción separada para no obligar a quien solo quiere OCaml a instalar GCC,
/// GFortran y GDB.
fn windows_msys2_ocaml_actions() -> Vec<InstallAction> {
    let install = format!(
        "{MSYS2_ROOTS} $root = $roots | Where-Object {{ Test-Path (Join-Path $_ 'usr\\bin\\bash.exe') }} | Select-Object -First 1; if (-not $root) {{ {}; $global:wtUninstallEntries = $null; {MSYS2_ROOTS} $root = $roots | Where-Object {{ Test-Path (Join-Path $_ 'usr\\bin\\bash.exe') }} | Select-Object -First 1 }}; if (-not $root) {{ throw 'MSYS2 se instaló, pero no se encontró su raíz.' }}; $bash = Join-Path $root 'usr\\bin\\bash.exe'; {MSYS2_CORE_UPDATE}& $bash -lc 'pacman -Syu --noconfirm; pacman -S --needed --noconfirm {MSYS2_OCAML_PACKAGE}'; if ($LASTEXITCODE -ne 0) {{ throw 'MSYS2 no pudo instalar OCaml.' }}; $bin = Join-Path $root 'ucrt64\\bin'; $lib = Join-Path $root 'ucrt64\\lib\\ocaml'; $userPath = [Environment]::GetEnvironmentVariable('Path', 'User'); if (-not (($userPath -split ';') -contains $bin)) {{ [Environment]::SetEnvironmentVariable('Path', (($userPath.TrimEnd(';') + ';' + $bin).Trim(';')), 'User') }}; [Environment]::SetEnvironmentVariable('OCAMLLIB', $lib, 'User'); $env:Path = $bin + ';' + $env:Path; $env:OCAMLLIB = $lib",
        winget_install_command("MSYS2.MSYS2")
    );
    let update = format!(
        "{MSYS2_ROOTS} $root = $roots | Where-Object {{ Test-Path (Join-Path $_ 'usr\\bin\\bash.exe') }} | Select-Object -First 1; if (-not $root) {{ throw 'MSYS2 no está instalado.' }}; $bash = Join-Path $root 'usr\\bin\\bash.exe'; {MSYS2_CORE_UPDATE}& $bash -lc 'pacman -Syu --noconfirm; pacman -S --needed --noconfirm {MSYS2_OCAML_PACKAGE}'; if ($LASTEXITCODE -ne 0) {{ throw 'MSYS2 no pudo actualizar OCaml.' }}; $lib = Join-Path $root 'ucrt64\\lib\\ocaml'; [Environment]::SetEnvironmentVariable('OCAMLLIB', $lib, 'User')"
    );
    let uninstall = format!(
        "{MSYS2_ROOTS} $root = $roots | Where-Object {{ Test-Path (Join-Path $_ 'usr\\bin\\bash.exe') }} | Select-Object -First 1; if (-not $root) {{ throw 'MSYS2 no está instalado.' }}; $bash = Join-Path $root 'usr\\bin\\bash.exe'; & $bash -lc 'pacman -Rns --noconfirm {MSYS2_OCAML_PACKAGE}'; if ($LASTEXITCODE -ne 0) {{ throw 'MSYS2 no pudo desinstalar OCaml.' }}; $lib = Join-Path $root 'ucrt64\\lib\\ocaml'; if ([Environment]::GetEnvironmentVariable('OCAMLLIB', 'User') -eq $lib) {{ [Environment]::SetEnvironmentVariable('OCAMLLIB', $null, 'User') }}"
    );
    let version = concat!(msys2_roots!(), " $ocaml = $roots | ForEach-Object { Join-Path $_ 'ucrt64\\bin\\ocaml.exe' } | Where-Object { Test-Path $_ } | Select-Object -First 1; if ($ocaml) { & $ocaml -version } else { throw 'OCaml de MSYS2 no está instalado.' }");
    vec![
        InstallAction::new(
            "windows-msys2-ocaml",
            "OCaml (MSYS2 UCRT64)",
            install,
        )
        .short("Instalar con MSYS2 y pacman")
        .powershell()
        .group(LANGUAGES_GROUP)
        .subgroup("OCaml · MSYS2")
        .check(Some(MSYS2_OCAML_DETECT))
        .hint(
            "Instala la compilación UCRT64 de OCaml desde MSYS2 y añade su carpeta binaria al PATH del usuario. MSYS2 se instala automáticamente si aún no existe.",
        ),
        InstallAction::new("windows-msys2-ocaml-update", "Actualizar OCaml (MSYS2)", update)
            .short("Actualizar con pacman")
            .powershell()
            .group(LANGUAGES_GROUP)
            .subgroup("OCaml · MSYS2")
            .verb("Actualizar")
            .requires(Some(MSYS2_OCAML_DETECT)),
        InstallAction::new(
            "windows-msys2-ocaml-uninstall",
            "Desinstalar OCaml (MSYS2)",
            uninstall,
        )
        .short("Desinstalar el paquete")
        .powershell()
        .group(LANGUAGES_GROUP)
        .subgroup("OCaml · MSYS2")
        .verb("Desinstalar")
        .requires(Some(MSYS2_OCAML_DETECT)),
        InstallAction::new(
            "windows-msys2-ocaml-version",
            "Ver versión de OCaml",
            version,
        )
        .short("Ver versión instalada")
        .powershell()
        .group(LANGUAGES_GROUP)
        .subgroup("OCaml · MSYS2")
        .verb("Versión")
        .requires(Some(MSYS2_OCAML_DETECT)),
    ]
}

/// Haskell no tiene un paquete WinGet estable para todo el toolchain. GHCup es
/// el instalador recomendado por el propio ecosistema y bootstrappea GHC,
/// Cabal, Stack y HLS en Windows mediante su script oficial de PowerShell.
fn windows_haskell_actions() -> Vec<InstallAction> {
    // El `try`, como en `chocolatey_command`: una directiva por GPO no la rompe.
    // 20-12-2026: `-InBash` hace que la última fase (la que instala GHC y
    // Cabal) corra en esta misma consola. Sin él, el script la lanza en una
    // ventana MinGW aparte que espera una tecla, y vuelve en seguida: la
    // terminal daba la acción por acabada sin Cabal, y HLint, Ormolu y
    // Fourmolu fallaban dejando ventanas abiertas («eso esta en otra ventana»).
    // Con «Programas» en la carpeta propia (`WTERMINAL_PROGRAMS`), GHCup y la
    // carpeta de Cabal van a `<programas>\Haskell.GHCup` en vez de `C:\ghcup`
    // y `C:\cabal` (20-12, Romen: «y no bastaria con mover ghcup
    // automaticamente a E?»: mejor instalarlo ahí desde el principio).
    let install = "$wtGhcup = @{}; if ($env:WTERMINAL_PROGRAMS) { $wtGhcupRoot = Join-Path $env:WTERMINAL_PROGRAMS 'Haskell.GHCup'; $wtGhcup = @{ InstallDir = $wtGhcupRoot; CabalDir = (Join-Path $wtGhcupRoot 'cabal') } }; try { Set-ExecutionPolicy Bypass -Scope Process -Force -ErrorAction Stop } catch { }; [System.Net.ServicePointManager]::SecurityProtocol = [System.Net.ServicePointManager]::SecurityProtocol -bor 3072; & ([ScriptBlock]::Create((Invoke-WebRequest https://www.haskell.org/ghcup/sh/bootstrap-haskell.ps1 -UseBasicParsing))) -Interactive -InBash -DisableCurl @wtGhcup";
    let manager = "$paths = @((Join-Path $env:USERPROFILE '.ghcup\\bin\\ghcup.exe'), 'C:\\ghcup\\bin\\ghcup.exe', $(if ($env:WTERMINAL_PROGRAMS) { Join-Path $env:WTERMINAL_PROGRAMS 'Haskell.GHCup\\ghcup\\bin\\ghcup.exe' })); $path = $paths | Where-Object { Test-Path $_ } | Select-Object -First 1; if (-not $path) { $command = Get-Command ghcup.exe -ErrorAction SilentlyContinue; if ($command) { $path = $command.Source } }; if (-not $path) { throw 'GHCup no está instalado.' }; & $path upgrade; if ($LASTEXITCODE -ne 0) { throw 'GHCup no pudo actualizarse.' }";
    let version = "$paths = @((Join-Path $env:USERPROFILE '.ghcup\\bin\\ghc.exe'), 'C:\\ghcup\\bin\\ghc.exe', $(if ($env:WTERMINAL_PROGRAMS) { Join-Path $env:WTERMINAL_PROGRAMS 'Haskell.GHCup\\ghcup\\bin\\ghc.exe' })); $path = $paths | Where-Object { Test-Path $_ } | Select-Object -First 1; if (-not $path) { $command = Get-Command ghc.exe -ErrorAction SilentlyContinue; if ($command) { $path = $command.Source } }; if (-not $path) { throw 'GHC no está instalado.' }; & $path --version";
    vec![
        InstallAction::new("windows-ghcup", "Haskell · GHCup", install)
            .short("Instalar con GHCup (sitio oficial)")
            .powershell()
            .group(LANGUAGES_GROUP)
            .subgroup("Haskell")
            .check(Some(GHCUP_TOOLCHAIN_DETECT))
            .hint(
                "GHCup es el instalador recomendado por Haskell para Windows. Puede instalar GHC, Cabal, Stack y Haskell Language Server; la primera ejecución es interactiva.",
            ),
        InstallAction::new("windows-ghcup-update", "Actualizar Haskell · GHCup", manager)
            .short("Actualizar el gestor y el toolchain")
            .powershell()
            .group(LANGUAGES_GROUP)
            .subgroup("Haskell")
            .verb("Actualizar")
            .requires(Some(GHCUP_MANAGER_DETECT)),
        // `ghcup nuke` quita todo lo que GHCup instaló (GHC, Cabal, Stack,
        // HLS y el propio GHCup); los paquetes de `cabal` en tu carpeta de
        // usuario y tus proyectos se quedan (15-12: «pon y quita»).
        InstallAction::new(
            "windows-ghcup-uninstall",
            "Desinstalar Haskell · GHCup",
            manager.replace("& $path upgrade; if ($LASTEXITCODE -ne 0) { throw 'GHCup no pudo actualizarse.' }", "& $path nuke; if ($LASTEXITCODE -ne 0) { throw 'GHCup no pudo desinstalarse.' }"),
        )
        .short("Desinstalar GHC, Cabal, Stack, HLS y GHCup")
        .powershell()
        .group(LANGUAGES_GROUP)
        .subgroup("Haskell")
        .verb("Desinstalar")
        .requires(Some(GHCUP_MANAGER_DETECT))
        .hint("Ejecuta «ghcup nuke»: borra todo lo que instaló GHCup. Tus proyectos y la caché de Cabal en tu carpeta de usuario se quedan."),
        InstallAction::new("windows-ghcup-version", "Ver versión de Haskell", version)
            .short("Ver versión de GHC")
            .powershell()
            .group(LANGUAGES_GROUP)
            .subgroup("Haskell")
            .verb("Versión")
            .requires(Some(GHCUP_TOOLCHAIN_DETECT)),
    ]
}

/// Capacidades de virtualización que pertenecen al propio Windows. No se
/// mezclan con QEMU/libvirt/virt-manager: esos siguen siendo el stack Linux o
/// WSL. En Windows el equivalente real es Hyper-V/Virtual Machine Platform;
/// QEMU y VirtualBox se ofrecen como aplicaciones nativas. VMware se excluye
/// deliberadamente: su descarga requiere portal/cuenta Broadcom y no es una
/// instalación automatizable desde esta aplicación.
/// ¿Expone este equipo virtualización por hardware? Deja `$wtVirt`. Device
/// Guard la da por disponible (`AvailableSecurityProperties` con 1,
/// «compatibilidad con la virtualización base») también con el hipervisor de
/// Windows ya en marcha, cuando la CPU deja de enseñar VT-x y SLAT; sin Device
/// Guard, la CPU (VT-x/AMD-V, SLAT y firmware). `HypervisorPresent` no sirve:
/// en una VM de VMware sin virtualización anidada también es `True` (29-11).
/// `WTERMINAL_FORCE_VIRTUALIZATION=1` la da por buena (si Windows se equivoca).
const VIRTUALIZATION_CHECK: &str = "$wtVirt = $false; try { $wtDg = Get-CimInstance -Namespace root\\Microsoft\\Windows\\DeviceGuard -ClassName Win32_DeviceGuard -ErrorAction Stop; if (@($wtDg.AvailableSecurityProperties) -contains 1) { $wtVirt = $true } } catch { }; if (-not $wtVirt) { $wtCpu = Get-CimInstance Win32_Processor -ErrorAction SilentlyContinue | Select-Object -First 1; if ($wtCpu.VirtualizationFirmwareEnabled -and $wtCpu.VMMonitorModeExtensions -and $wtCpu.SecondLevelAddressTranslationExtensions) { $wtVirt = $true } }; if ($env:WTERMINAL_FORCE_VIRTUALIZATION -eq '1') { $wtVirt = $true };";

/// Sin virtualización, activar una característica que la necesita queda
/// pendiente y Windows la deshace al arrancar (0x800f0922) junto con todo lo
/// demás pendiente: en la VM nueva se llevó también WSL1 por delante (29-11).
/// Mejor no pedirla y decir por qué.
fn require_virtualization(feature: &str) -> String {
    format!(
        "{VIRTUALIZATION_CHECK} if (-not $wtVirt) {{ throw 'Este equipo no expone virtualización por hardware (VT-x/AMD-V con SLAT): actívala en la BIOS/UEFI o, en una máquina virtual, activa la virtualización anidada. Sin ella, Windows deshace {feature} al reiniciar (0x800f0922) y con ella los demás cambios pendientes, como WSL. Si sabes que sí la tiene, WTERMINAL_FORCE_VIRTUALIZATION=1 salta esta comprobación.' }};"
    )
}

/// «Activar WSL»: con virtualización, la plataforma completa (WSL2); sin ella,
/// solo el componente de WSL1, que no la necesita.
fn wsl_platform_install_command() -> String {
    format!(
        "{VIRTUALIZATION_CHECK} if ($wtVirt) {{ wsl.exe --install --no-distribution }} else {{ Write-Host 'Este equipo no expone virtualización por hardware: se activa solo WSL1 (el Subsistema de Windows para Linux). WSL2 necesita la plataforma de máquina virtual, que Windows desharía al reiniciar junto con WSL1.'; dism.exe /online /enable-feature /featurename:Microsoft-Windows-Subsystem-Linux /all /norestart; if ($LASTEXITCODE -in @(0, 3010)) {{ $global:LASTEXITCODE = 0; Write-Host 'WSL1 activado: reinicia Windows y después instala una distribución desde este panel (irá como WSL1).' }} }}"
    )
}

/// «Desactivar WSL»: el paquete de WSL (`wsl --uninstall`, WSL 2.x de la
/// Store) y el componente de Windows. La plataforma de máquina virtual se
/// deja: la usan también Docker, Android y otras (tiene su propio
/// «Desactivar» en Virtualización). 3010 es «hace falta reiniciar».
const WSL_PLATFORM_DISABLE: &str = "wsl.exe --shutdown 2>$null; wsl.exe --uninstall; dism.exe /online /disable-feature /featurename:Microsoft-Windows-Subsystem-Linux /norestart; if ($LASTEXITCODE -in @(0, 3010)) { $global:LASTEXITCODE = 0; Write-Host 'WSL desactivado: reinicia Windows para terminar.' }";

/// Instalar una distro: como WSL1 si no hay virtualización (como WSL2 no
/// arrancaría y ni se registraba, 29-11).
fn wsl_distro_install_command(name: &str) -> String {
    let name = ps_single(name);
    format!(
        "{VIRTUALIZATION_CHECK} if ($wtVirt) {{ wsl.exe --install -d {name} }} else {{ Write-Host 'Sin virtualización por hardware: se instala como WSL1.'; wsl.exe --install -d {name} --version 1 }}"
    )
}

fn windows_virtualization_actions() -> Vec<InstallAction> {
    // `output_text` solo considera correcto el código de salida del proceso;
    // una expresión PowerShell que imprime False sigue terminando con código 0.
    // Las sondas deben convertir explícitamente el estado en exit 0/1 para que
    // el panel no oculte la acción de activar una característica deshabilitada.
    // `Get-WindowsOptionalFeature` exige administrador: sin elevar falla en
    // silencio y una característica activa salía como ausente. WMI responde
    // sin elevar; la segunda consulta conserva `EnablePending` si hay permisos.
    const HYPERV: &str = "powershell:if ((Get-CimInstance Win32_OptionalFeature -Filter \"Name='Microsoft-Hyper-V-All'\" -ErrorAction SilentlyContinue).InstallState -eq 1) { exit 0 }; if ((Get-WindowsOptionalFeature -Online -FeatureName Microsoft-Hyper-V-All -ErrorAction SilentlyContinue).State -in @('Enabled','EnablePending')) { exit 0 } else { exit 1 }";
    const VMP: &str = "powershell:if ((Get-CimInstance Win32_OptionalFeature -Filter \"Name='VirtualMachinePlatform'\" -ErrorAction SilentlyContinue).InstallState -eq 1) { exit 0 }; if ((Get-WindowsOptionalFeature -Online -FeatureName VirtualMachinePlatform -ErrorAction SilentlyContinue).State -in @('Enabled','EnablePending')) { exit 0 } else { exit 1 }";
    const SANDBOX: &str = "powershell:if ((Get-CimInstance Win32_OptionalFeature -Filter \"Name='Containers-DisposableClientVM'\" -ErrorAction SilentlyContinue).InstallState -eq 1) { exit 0 }; if ((Get-WindowsOptionalFeature -Online -FeatureName Containers-DisposableClientVM -ErrorAction SilentlyContinue).State -in @('Enabled','EnablePending')) { exit 0 } else { exit 1 }";
    let enable_feature = |feature: &str| {
        format!(
            "{} $script = '$ErrorActionPreference = ''Stop'';$feature = Get-WindowsOptionalFeature -Online -FeatureName {feature} -ErrorAction SilentlyContinue; if (-not $feature) {{ exit 2 }}; if ($feature.State -in @(''Enabled'',''EnablePending'')) {{ exit 0 }}; try {{ Enable-WindowsOptionalFeature -Online -FeatureName {feature} -All -NoRestart -ErrorAction Stop | Out-Null; exit 0 }} catch {{ exit 3 }}'; $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($script)); try {{ $elevated = Start-Process -FilePath powershell.exe -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ArgumentList ('-NoProfile -ExecutionPolicy Bypass -EncodedCommand ' + $encoded) -ErrorAction Stop; if ($elevated.ExitCode -eq 2) {{ throw 'La característica de Windows {feature} no está disponible en esta edición.' }} elseif ($elevated.ExitCode -ne 0) {{ throw ('La activación de {feature} terminó con el código ' + $elevated.ExitCode) }} else {{ Write-Host 'La característica está activada; puede ser necesario reiniciar Windows.' }} }} catch {{ throw ('No se pudo solicitar la elevación o activar {feature}: ' + $_.Exception.Message) }}",
            require_virtualization(feature),
        )
    };
    // 15-12 (Romen: «pon y quita, no solo pon»): cada «Activar» tiene su
    // «Desactivar», con la misma elevación y los mismos códigos.
    let disable_feature = |feature: &str| {
        format!(
            "$script = '$ErrorActionPreference = ''Stop'';$feature = Get-WindowsOptionalFeature -Online -FeatureName {feature} -ErrorAction SilentlyContinue; if (-not $feature) {{ exit 2 }}; if ($feature.State -in @(''Disabled'',''DisablePending'')) {{ exit 0 }}; try {{ Disable-WindowsOptionalFeature -Online -FeatureName {feature} -NoRestart -ErrorAction Stop | Out-Null; exit 0 }} catch {{ exit 3 }}'; $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($script)); try {{ $elevated = Start-Process -FilePath powershell.exe -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ArgumentList ('-NoProfile -ExecutionPolicy Bypass -EncodedCommand ' + $encoded) -ErrorAction Stop; if ($elevated.ExitCode -eq 2) {{ throw 'La característica de Windows {feature} no está disponible en esta edición.' }} elseif ($elevated.ExitCode -ne 0) {{ throw ('La desactivación de {feature} terminó con el código ' + $elevated.ExitCode) }} else {{ Write-Host 'La característica está desactivada; reinicia Windows para terminar.' }} }} catch {{ throw ('No se pudo solicitar la elevación o desactivar {feature}: ' + $_.Exception.Message) }}"
        )
    };
    let disable =
        |id: &str, label: &str, feature: &str, subgroup: &str, probe: &str, hint: &str| {
            InstallAction::new(id, label, disable_feature(feature))
                .short(label)
                .powershell()
                .group(VIRTUALIZATION_GROUP)
                .subgroup(subgroup)
                .verb("Desactivar")
                .requires(Some(probe))
                .hint(hint)
        };
    vec![
        disable(
            "windows-hyperv-disable",
            "Desactivar Hyper-V",
            "Microsoft-Hyper-V-All",
            "Hyper-V",
            HYPERV,
            "Las máquinas virtuales de Hyper-V dejan de arrancar (sus discos se quedan). Pide reiniciar Windows.",
        ),
        disable(
            "windows-vmp-disable",
            "Desactivar Virtual Machine Platform",
            "VirtualMachinePlatform",
            "Virtual Machine Platform",
            VMP,
            "WSL2, Docker Desktop y el subsistema de Android dejan de funcionar hasta volver a activarla. Pide reiniciar Windows.",
        ),
        disable(
            "windows-sandbox-disable",
            "Desactivar Windows Sandbox",
            "Containers-DisposableClientVM",
            "Windows Sandbox",
            SANDBOX,
            "Quita el entorno desechable de pruebas. Pide reiniciar Windows.",
        ),
        InstallAction::new(
            "windows-hyperv-enable",
            "Activar Hyper-V",
            enable_feature("Microsoft-Hyper-V-All"),
        )
        .short("Activar la plataforma Hyper-V")
        .powershell()
        .group(VIRTUALIZATION_GROUP)
        .subgroup("Hyper-V")
        .subgroup_description("Plataforma de virtualización de Windows para ejecutar máquinas virtuales.")
        .check(Some(HYPERV))
        .hint("Disponible en Windows Pro, Enterprise y Education; requiere permisos de administrador y normalmente reinicio."),
        InstallAction::new(
            "windows-vmp-enable",
            "Activar Virtual Machine Platform",
            enable_feature("VirtualMachinePlatform"),
        )
        .short("Activar soporte de máquinas virtuales y WSL2")
        .powershell()
        .group(VIRTUALIZATION_GROUP)
        .subgroup("Virtual Machine Platform")
        .subgroup_description("Componente de Windows que necesitan WSL2 y otras máquinas virtuales.")
        .check(Some(VMP))
        .hint("Es el componente que necesitan WSL2 y varias herramientas de virtualización; puede requerir reinicio."),
        InstallAction::new(
            "windows-sandbox-enable",
            "Activar Windows Sandbox",
            enable_feature("Containers-DisposableClientVM"),
        )
        .short("Activar entorno desechable de pruebas")
        .powershell()
        .group(VIRTUALIZATION_GROUP)
        .subgroup("Windows Sandbox")
        .subgroup_description("Entorno desechable y aislado para probar software sin tocar el sistema.")
        .check(Some(SANDBOX))
        .hint("Requiere Windows Pro, Enterprise, Education o IoT Enterprise, virtualización de hardware habilitada en BIOS/UEFI y reinicio de Windows."),
        InstallAction::new(
            "windows-hyperv-check",
            "Comprobar Hyper-V y virtualización",
            // `HypervisorPresent` no decía nada en una VM (siempre True): se
            // enseña si Windows ve virtualización por hardware utilizable.
            format!("{VIRTUALIZATION_CHECK} Get-CimInstance Win32_OptionalFeature -Filter \"Name='Microsoft-Hyper-V-All'\" | Select-Object Name, InstallState; [pscustomobject]@{{ VirtualizacionPorHardware = $wtVirt }}"),
        )
        .short("Ver estado de Hyper-V")
        .powershell()
        .group(VIRTUALIZATION_GROUP)
        .subgroup("Hyper-V")
        .subgroup_description("Plataforma de virtualización de Windows para ejecutar máquinas virtuales.")
        .verb("Comprobar")
        .requires(Some(HYPERV)),
    ]
}

fn mac_actions(projects_folder: &str, t: &Translator) -> Vec<InstallAction> {
    let mut actions = vec![
        git_pull_projects_posix_action(projects_folder),
        InstallAction::new(
            "brew-install",
            "Instalar Homebrew",
            "/bin/bash -c \"$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)\"",
        )
        .hint("Descarga y ejecuta el instalador oficial de Homebrew.")
        .check(Some("brew")),
        // 15-12 (Romen: «pon y quita, no solo pon»).
        InstallAction::new(
            "brew-uninstall",
            "Desinstalar Homebrew",
            "/bin/bash -c \"$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/uninstall.sh)\"",
        )
        .short("Desinstalar Homebrew")
        .verb("Desinstalar")
        .requires(Some("brew"))
        .hint("Ejecuta el desinstalador oficial de Homebrew: se lleva Homebrew y todo lo instalado con brew. Pide confirmación antes de borrar."),
    ];

    actions.extend(MAC_TOOLS.iter().chain(MAC_VIEWERS.iter()).flat_map(|tool| {
        let package = tool.package_for("brew").unwrap_or_default();
        tool_lifecycle_actions(tool, package, &BREW_COMMANDS, "brew", t)
    }));

    actions.extend(in_subgroup(
        DOCKER_GROUP,
        "Docker Desktop",
        vec![
            InstallAction::new(
                "brew-docker",
                "Instalar Docker Desktop (brew)",
                "brew install --cask docker",
            )
            .short("Instalar con brew")
            .hint(
                "Tras instalar hay que abrir Docker.app al menos una vez para arrancar el daemon.",
            )
            .check(Some("docker")),
            InstallAction::new(
                "brew-docker-uninstall",
                "Desinstalar Docker Desktop (brew)",
                "brew uninstall --cask docker",
            )
            .short("Desinstalar del sistema")
            .verb("Desinstalar")
            .requires(Some("docker"))
            .hint(
                "Elimina la aplicación. Las imágenes y volúmenes de ~/Library/Containers no se \
                 borran.",
            ),
            InstallAction::new(
                "brew-docker-version",
                "Ver versión de Docker",
                "docker --version",
            )
            .short("Ver versión instalada")
            .verb("Versión")
            .requires(Some("docker")),
            docker_check_action(),
            docker_list_action(),
            InstallAction::new(
                "docker-start-mac",
                "Iniciar Docker Desktop",
                "open -a Docker",
            )
            .short("Iniciar Docker Desktop")
            .verb("Iniciar")
            .requires(Some("docker")),
        ],
    ));

    actions.extend(in_subgroup(
        ADB_GROUP,
        ADB_SUBGROUP,
        vec![
            InstallAction::new(
                "brew-adb",
                "Instalar ADB / Android Platform Tools (brew)",
                "brew install android-platform-tools",
            )
            .short("Instalar con brew")
            .check(Some("adb")),
            InstallAction::new(
                "brew-adb-update",
                "Actualizar ADB a la última versión (brew)",
                "brew upgrade android-platform-tools",
            )
            .short("Actualizar a la última versión")
            .verb("Actualizar")
            .requires(Some("adb")),
            InstallAction::new(
                "brew-adb-uninstall",
                "Desinstalar ADB (brew)",
                "brew uninstall android-platform-tools",
            )
            .short("Desinstalar del sistema")
            .verb("Desinstalar")
            .requires(Some("adb")),
            InstallAction::new(
                "adb-check",
                "Ver dispositivos ADB conectados",
                "adb devices",
            )
            .short("Ver dispositivos conectados")
            .verb("Ver")
            .requires(Some("adb")),
            InstallAction::new("adb-version", "Ver versión de ADB", "adb version")
                .short("Ver versión instalada")
                .verb("Versión")
                .requires(Some("adb")),
        ],
    ));

    actions.extend(in_subgroup(
        SSH_GROUP,
        SSH_SUBGROUP,
        vec![
            InstallAction::new(
                "brew-ssh",
                "Instalar cliente SSH (brew)",
                "brew install openssh",
            )
            .short("Instalar con brew")
            .hint("macOS trae SSH preinstalado casi siempre.")
            .check(Some("ssh")),
            InstallAction::new(
                "brew-ssh-uninstall",
                "Desinstalar cliente SSH (brew)",
                "brew uninstall openssh",
            )
            .short("Desinstalar del sistema")
            .verb("Desinstalar")
            .requires(Some("ssh"))
            .hint(
                "Solo quita el OpenSSH instalado con brew; el que trae macOS de serie sigue ahí.",
            ),
            InstallAction::new("ssh-check", "Ver versión de SSH instalada", "ssh -V")
                .short("Ver versión instalada")
                .verb("Versión")
                .requires(Some("ssh")),
        ],
    ));

    actions.push(posix_sh_action());
    // Homebrew comparte los mismos ecosistemas de usuario que Linux: Python,
    // Node y las herramientas globales de cada lenguaje se mantienen en el
    // mismo catálogo para que el panel no pierda familias al cambiar de host.
    actions.push(python_pip_action("macos", None, "python3"));
    actions.push(elixir_otp_action("macos", None));
    actions.extend(ecosystem_actions("python3", "npm", false));
    actions.extend(ai_actions("macos", "python3", "npm", t));
    actions.push(
        InstallAction::new(
            "brew-update",
            "Actualizar paquetes (brew)",
            BREW_COMMANDS.update,
        )
        .verb("Actualizar"),
    );
    actions.extend(updates::posix_update_actions(
        "macos",
        None,
        None,
        &updates::skipped_sources(),
    ));
    actions
}

/// Añadir el repositorio de Microsoft e instalar PowerShell desde él.
///
/// `/etc/os-release` da `$ID` y `$VERSION_ID`, que es justo la ruta que usa
/// `packages.microsoft.com/config/`. Componerla en el momento en vez de dejarla
/// escrita evita que el catálogo se quede obsoleto con cada versión nueva de
/// Ubuntu o Debian.
///
/// `None` para pacman: en Arch esto no existe — ahí la vía es el AUR.
fn microsoft_repo_install(pkg_manager: &str) -> Option<String> {
    match pkg_manager {
        // `dpkg -i` deja el repo y su clave; el `apt update` siguiente ya ve el
        // paquete. El `.deb` se borra: no hace falta después.
        "apt" => Some(
            "sudo apt update && sudo apt install -y wget apt-transport-https \
             && . /etc/os-release \
             && wget -q \"https://packages.microsoft.com/config/$ID/$VERSION_ID/packages-microsoft-prod.deb\" \
             -O /tmp/packages-microsoft-prod.deb \
             && sudo dpkg -i /tmp/packages-microsoft-prod.deb \
             && rm -f /tmp/packages-microsoft-prod.deb \
             && sudo apt update && sudo apt install -y powershell"
                .to_string(),
        ),
        // En Fedora la versión va en `%fedora`, no en VERSION_ID de os-release,
        // que ahí trae lo mismo pero no en las derivadas.
        "dnf" => Some(
            "sudo rpm --import https://packages.microsoft.com/keys/microsoft.asc \
             && sudo dnf install -y \
             \"https://packages.microsoft.com/config/fedora/$(rpm -E %fedora)/packages-microsoft-prod.rpm\" \
             && sudo dnf install -y powershell"
                .to_string(),
        ),
        "zypper" => Some(
            "sudo rpm --import https://packages.microsoft.com/keys/microsoft.asc \
             && sudo zypper --non-interactive ar \
             https://packages.microsoft.com/sles/15/prod/ microsoft \
             && sudo zypper --gpg-auto-import-keys refresh \
             && sudo zypper install -y powershell"
                .to_string(),
        ),
        _ => None,
    }
}

/// snapd no siempre basta con instalarlo: en las distribuciones donde no viene
/// activado hay que arrancar su socket para que `snap install` funcione.
#[rustfmt::skip]
static SNAPD_INSTALL: &[(&str, &str)] = &[
    ("apt", "sudo apt install -y snapd"),
    ("dnf", "sudo dnf install -y snapd && sudo systemctl enable --now snapd.socket && sudo ln -sf /var/lib/snapd/snap /snap"),
    ("pacman", "sudo pacman -S --noconfirm snapd && sudo systemctl enable --now snapd.socket && sudo ln -sf /var/lib/snapd/snap /snap"),
    ("zypper", "sudo zypper install -y snapd && sudo systemctl enable --now snapd"),
];

/// Instalar Wine, con el soporte de 32 bits que necesita para servir de algo.
///
/// La mayoría de los `.exe` que alguien quiere abrir con Wine siguen siendo de
/// 32 bits, y un Wine sin la arquitectura i386 habilitada los rechaza con un
/// error que no dice por qué. En Debian y derivadas la arquitectura hay que
/// añadirla a mano ANTES de instalar; en las demás familias el paquete de
/// 32 bits viene con el principal o se resuelve solo.
///
/// Es la causa más común de "instalé Wine y no me funciona nada", así que va
/// dentro del propio comando de instalación y no en un aviso que se lee después.
fn wine_install_command(pkg_manager: &str, commands: &PkgCommands) -> String {
    if pkg_manager == "apt" {
        return format!(
            "sudo dpkg --add-architecture i386 && sudo apt update && {} wine wine32 wine64",
            commands.install
        );
    }
    format!("{} wine", commands.install)
}

/// Wine en Arch está en el repositorio multilib, que viene desactivado en una
/// instalación estándar: sin habilitarlo, pacman responde que el paquete no
/// existe igual que con PowerShell.
fn wine_hint(pkg_manager: &str) -> &'static str {
    if pkg_manager == "pacman" {
        "Wine aporta cmd/wscript compatibles, pero no sustituye Windows. En Arch está en el \
         repositorio multilib: si pacman dice que no encuentra el paquete, descomenta la sección \
         [multilib] de /etc/pacman.conf, ejecuta \"sudo pacman -Sy\" y vuelve a intentarlo."
    } else {
        "Wine aporta cmd/wscript compatibles, pero no sustituye Windows y algunos .cmd/.vbs \
         dependientes del sistema no funcionarán. Al terminar, \"cmd.exe · Wine\" aparece como \
         entorno en el selector."
    }
}

const COMPAT_BOTTLES: &str = "Bottles";
const COMPAT_STEAM: &str = "Steam · Proton";
const COMPAT_PROTONUP: &str = "Proton-GE · ProtonUp-Qt";
const COMPAT_LUTRIS: &str = "Lutris";
const COMPAT_QEMU: &str = "QEMU/KVM";
const COMPAT_LIBVIRT: &str = "libvirt";
const COMPAT_VIRT_MANAGER: &str = "virt-manager";
const COMPAT_GNOME_BOXES: &str = "GNOME Boxes";
const COMPAT_WINETRICKS: &str = "Winetricks";
const COMPAT_DXVK: &str = "DXVK";
const COMPAT_VKD3D: &str = "VKD3D-Proton";
const COMPAT_CABEXTRACT: &str = "cabextract";
const COMPAT_MSITOOLS: &str = "msitools";
const COMPAT_MINGW: &str = "MinGW-w64";
const COMPAT_CROSSOVER: &str = "CrossOver";
const BOTTLES_FLATPAK_ID: &str = "com.usebottles.bottles";
const CROSSOVER_INSTALLED: &str = "crossover:installed";
const CROSSOVER_VERSION_COMMAND: &str = "sh -c 'for candidate in \"$HOME/cxoffice/bin/crossover\" \"$HOME/cxoffice/bin/cxoffice\" \"/opt/cxoffice/bin/crossover\" \"/opt/cxoffice/bin/cxoffice\"; do if [ -x \"$candidate\" ]; then \"$candidate\" --version; exit $?; fi; done; if command -v crossover >/dev/null 2>&1; then crossover --version; elif command -v cxoffice >/dev/null 2>&1; then cxoffice --version; else echo \"CrossOver no está instalado en ~/cxoffice, /opt/cxoffice ni en PATH.\"; fi'";
const CROSSOVER_OPEN_COMMAND: &str = "sh -c 'for candidate in \"$HOME/cxoffice/bin/crossover\" \"$HOME/cxoffice/bin/cxoffice\" \"/opt/cxoffice/bin/crossover\" \"/opt/cxoffice/bin/cxoffice\"; do if [ -x \"$candidate\" ]; then exec \"$candidate\"; fi; done; echo \"No se encontró una instalación ejecutable de CrossOver.\" >&2; exit 1'";
const CROSSOVER_UPDATE_COMMAND: &str = "sh -c 'if [ -z \"${DISPLAY:-}\" ] && [ -z \"${WAYLAND_DISPLAY:-}\" ]; then echo \"No hay una sesión gráfica disponible para abrir el navegador.\" >&2; exit 1; fi; exec xdg-open https://www.codeweavers.com/crossover/download-links/'";
const CROSSOVER_UNINSTALL_COMMAND: &str = "sh -c 'for candidate in \"$HOME/cxoffice/bin/cxuninstall\" \"/opt/cxoffice/bin/cxuninstall\"; do if [ -x \"$candidate\" ]; then exec \"$candidate\"; fi; done; if command -v cxuninstall >/dev/null 2>&1; then exec cxuninstall; fi; echo \"No se encontró el desinstalador oficial de CrossOver.\" >&2; exit 1'";

fn compatibility_description(subgroup: &str) -> &'static str {
    match subgroup {
        COMPAT_BOTTLES => "Gestiona prefijos de Wine, runners y dependencias por aplicación.",
        COMPAT_STEAM => "Ejecuta juegos de Windows con Proton desde Steam.",
        COMPAT_PROTONUP => "Instala y actualiza Proton-GE y otros runners para Steam y Lutris.",
        COMPAT_LUTRIS => "Organiza juegos y launchers usando Wine, Proton y DOSBox.",
        COMPAT_QEMU => "Proporciona la virtualización para ejecutar Windows completo.",
        COMPAT_LIBVIRT => "Servicio y herramientas de administración para máquinas virtuales.",
        COMPAT_VIRT_MANAGER => "Interfaz avanzada para crear y administrar máquinas QEMU/KVM.",
        COMPAT_GNOME_BOXES => "Interfaz sencilla para crear y abrir máquinas virtuales.",
        COMPAT_WINETRICKS => "Instala DLL, fuentes y componentes habituales en prefijos Wine.",
        COMPAT_DXVK => "Traduce Direct3D 9/10/11 a Vulkan para aplicaciones y juegos Wine.",
        COMPAT_VKD3D => "Traduce Direct3D 12 a Vulkan para juegos Windows con Wine o Proton.",
        COMPAT_CABEXTRACT => "Extrae instaladores CAB usados por aplicaciones Windows.",
        COMPAT_MSITOOLS => "Inspecciona y trabaja con paquetes instaladores MSI.",
        COMPAT_MINGW => "Compila ejecutables Windows desde Linux con GCC y las herramientas GNU.",
        COMPAT_CROSSOVER => "Alternativa comercial a Wine con soporte para aplicaciones Windows.",
        _ => "Herramienta de compatibilidad para ejecutar o compilar software Windows.",
    }
}

/// Herramientas Linux que amplían Wine con runners, juegos, máquinas virtuales
/// y utilidades de desarrollo. Se mantienen fuera de `LINUX_TOOLS` para que no
/// aparezcan mezcladas con los lenguajes y el apartado de sistema.
#[rustfmt::skip]
static LINUX_WINDOWS_COMPAT_TOOLS: Lazy<Vec<(PkgTool, &'static str)>> = Lazy::new(|| vec![
    // Arch/CachyOS no publica Bottles en los repositorios oficiales. Cuando
    // no hay paquete para el gestor detectado, `bottles_flatpak_actions` crea
    // una instalación reproducible desde Flathub.
    (PkgTool { hint: Some("En Arch/CachyOS se instala como Flatpak (com.usebottles.bottles); en Debian/Fedora puede existir un paquete nativo."), ..pkg("compat-bottles", "Bottles", "bottles", &[("apt", "bottles"), ("dnf", "bottles")], Some("bottles --version"), WINDOWS_COMPAT_GROUP) }, COMPAT_BOTTLES),
    (pkg("compat-steam", "Steam · Proton", "steam", &[("default", "steam"), ("apt", "steam-installer"), ("pacman", "steam")], Some("steam --version"), WINDOWS_COMPAT_GROUP), COMPAT_STEAM),
    (PkgTool { hint: Some("ProtonUp-Qt suele distribuirse como Flatpak o AppImage cuando no aparece en los repositorios de la distribución."), ..pkg("compat-protonup", "Proton-GE · ProtonUp-Qt", "protonup-qt", &[("default", "protonup-qt"), ("pacman", "protonup-qt")], Some("protonup-qt --version"), WINDOWS_COMPAT_GROUP) }, COMPAT_PROTONUP),
    (pkg("compat-lutris", "Lutris", "lutris", &[("default", "lutris"), ("apt", "lutris"), ("dnf", "lutris"), ("pacman", "lutris")], Some("lutris --version"), WINDOWS_COMPAT_GROUP), COMPAT_LUTRIS),
    (pkg("compat-qemu", "QEMU/KVM", "qemu-system-x86_64", &[("default", "qemu-desktop"), ("apt", "qemu-system-x86"), ("dnf", "qemu-system-x86-core"), ("zypper", "qemu-x86"), ("apk", "qemu-system-x86_64")], Some("qemu-system-x86_64 --version"), WINDOWS_COMPAT_GROUP), COMPAT_QEMU),
    (pkg("compat-libvirt", "libvirt", "virsh", &[("default", "libvirt"), ("apt", "libvirt-daemon-system libvirt-clients"), ("dnf", "libvirt"), ("pacman", "libvirt"), ("zypper", "libvirt"), ("apk", "libvirt")], Some("virsh --version"), WINDOWS_COMPAT_GROUP), COMPAT_LIBVIRT),
    (pkg("compat-virt-manager", "virt-manager", "virt-manager", &[ ("default", "virt-manager") ], Some("virt-manager --version"), WINDOWS_COMPAT_GROUP), COMPAT_VIRT_MANAGER),
    (pkg("compat-gnome-boxes", "GNOME Boxes", "gnome-boxes", &[ ("default", "gnome-boxes") ], Some("gnome-boxes --version"), WINDOWS_COMPAT_GROUP), COMPAT_GNOME_BOXES),
    (pkg("compat-winetricks", "Winetricks", "winetricks", &[ ("default", "winetricks") ], Some("winetricks --version"), WINDOWS_COMPAT_GROUP), COMPAT_WINETRICKS),
    (pkg("compat-dxvk", "DXVK", "setup_dxvk", &[("default", "dxvk"), ("pacman", "dxvk-mingw-git")], Some("setup_dxvk"), WINDOWS_COMPAT_GROUP), COMPAT_DXVK),
    // El paquete vkd3d instala `vkd3d-compiler`, no un binario llamado
    // `vkd3d`. Usar el nombre del paquete como sonda dejaba la herramienta
    // marcada como ausente aunque estuviera instalada correctamente.
    (pkg("compat-vkd3d", "VKD3D-Proton", "vkd3d-compiler", &[("default", "vkd3d")], Some("vkd3d-compiler --version"), WINDOWS_COMPAT_GROUP), COMPAT_VKD3D),
    (pkg("compat-cabextract", "cabextract", "cabextract", &[ ("default", "cabextract") ], Some("cabextract --version"), WINDOWS_COMPAT_GROUP), COMPAT_CABEXTRACT),
    (pkg("compat-msitools", "msitools", "msiinfo", &[ ("default", "msitools") ], Some("msiinfo --version"), WINDOWS_COMPAT_GROUP), COMPAT_MSITOOLS),
    (pkg("compat-mingw", "MinGW-w64", "x86_64-w64-mingw32-gcc", &[("default", "mingw-w64-gcc"), ("apt", "mingw-w64"), ("dnf", "mingw64-gcc"), ("zypper", "mingw64-cross-gcc")], Some("x86_64-w64-mingw32-gcc --version"), WINDOWS_COMPAT_GROUP), COMPAT_MINGW),
]);

fn compatibility_open_action(
    id: &str,
    label: &str,
    command: &str,
    subgroup: &str,
    requires: &str,
    hint: &str,
) -> InstallAction {
    InstallAction::new(id, label, command)
        .short("Abrir configuración")
        .subgroup(subgroup)
        .subgroup_description(compatibility_description(subgroup))
        .group(WINDOWS_COMPAT_GROUP)
        .verb("Abrir")
        .requires(Some(requires))
        .hint(hint)
}

/// Bottles no está en los repositorios oficiales de Arch/CachyOS. En ese
/// caso la vía mantenida es Flatpak; la acción instala también Flatpak si aún
/// no existe y registra Flathub de forma idempotente. La detección usa el
/// AppID, no un supuesto ejecutable `bottles` en PATH: las aplicaciones
/// Flatpak no tienen por qué exportarlo ahí.
fn bottles_flatpak_actions(commands: &PkgCommands, has_flatpak: bool) -> Vec<InstallAction> {
    let install_flatpak = if has_flatpak {
        String::new()
    } else {
        format!("{} flatpak && ", commands.install)
    };
    let install = format!(
        "{install_flatpak}flatpak remote-add --if-not-exists --user flathub \
         https://dl.flathub.org/repo/flathub.flatpakrepo && \
         flatpak install --user -y flathub {BOTTLES_FLATPAK_ID}"
    );
    let probe = format!("flatpak:{BOTTLES_FLATPAK_ID}");
    let subgroup = COMPAT_BOTTLES;
    let description = compatibility_description(subgroup);
    let source = if has_flatpak {
        "Flatpak"
    } else {
        "Flatpak + gestor del sistema"
    };

    vec![
        InstallAction::new(
            "compat-bottles",
            format!("Instalar Bottles ({source})"),
            install,
        )
        .short(format!("Instalar Bottles con {source}"))
        .subgroup(subgroup)
        .subgroup_description(description)
        .group(WINDOWS_COMPAT_GROUP)
        .check(Some(&probe))
        .hint(format!(
            "Bottles se instala como Flatpak ({BOTTLES_FLATPAK_ID}) para funcionar también en Arch/CachyOS."
        )),
        InstallAction::new(
            "compat-bottles-update",
            "Actualizar Bottles",
            format!("flatpak update -y {BOTTLES_FLATPAK_ID}"),
        )
        .short("Actualizar a la última versión")
        .subgroup(subgroup)
        .subgroup_description(description)
        .group(WINDOWS_COMPAT_GROUP)
        .verb("Actualizar")
        .requires(Some(&probe)),
        InstallAction::new(
            "compat-bottles-uninstall",
            "Desinstalar Bottles",
            format!("flatpak uninstall -y --user {BOTTLES_FLATPAK_ID}"),
        )
        .short("Desinstalar del sistema")
        .subgroup(subgroup)
        .subgroup_description(description)
        .group(WINDOWS_COMPAT_GROUP)
        .verb("Desinstalar")
        .requires(Some(&probe))
        .hint("Solo elimina la aplicación Flatpak de Bottles; no borra tus prefijos ni datos de usuario."),
        InstallAction::new(
            "compat-bottles-version",
            "Ver versión de Bottles",
            format!("flatpak info {BOTTLES_FLATPAK_ID}"),
        )
        .short("Ver versión instalada")
        .subgroup(subgroup)
        .subgroup_description(description)
        .group(WINDOWS_COMPAT_GROUP)
        .verb("Versión")
        .requires(Some(&probe)),
        compatibility_open_action(
            "compat-bottles-open",
            "Abrir Bottles",
            &format!("flatpak run {BOTTLES_FLATPAK_ID}"),
            subgroup,
            &probe,
            "Gestiona prefijos separados, runners Wine/Proton, dependencias y configuración por aplicación.",
        ),
    ]
}

fn linux_windows_compatibility_actions(
    pm: &str,
    commands: &PkgCommands,
    has_flatpak: bool,
    t: &Translator,
) -> Vec<InstallAction> {
    let mut actions = Vec::new();
    let mut bottles_from_flatpak = false;
    for (tool, subgroup) in LINUX_WINDOWS_COMPAT_TOOLS.iter() {
        let Some(package) = tool.package_for(pm) else {
            if *subgroup == COMPAT_BOTTLES {
                actions.extend(bottles_flatpak_actions(commands, has_flatpak));
                bottles_from_flatpak = true;
            }
            continue;
        };
        let mut lifecycle = tool_lifecycle_actions(tool, package, commands, pm, t);
        // Cada herramienta tiene su propio acordeón: el nombre identifica el
        // programa y la descripción explica qué aporta, sin mezclar Wine,
        // Proton, virtualización y compiladores en categorías ambiguas.
        for action in &mut lifecycle {
            action.subgroup = Some((*subgroup).to_string());
            action.subgroup_description = Some(compatibility_description(subgroup).to_string());
        }
        actions.extend(lifecycle);
    }

    // CrossOver no es un paquete libre de los repositorios: requiere descarga
    // oficial y licencia. La descarga no se presenta como una instalación
    // completada. El comprobador queda siempre visible para que el usuario
    // pueda diagnosticar la ruta, y las acciones de abrir/actualizar/
    // desinstalar aparecen solo cuando la instalación está detectada.
    let mut open_actions = vec![
        InstallAction::new(
            "compat-crossover-download",
            "Descargar CrossOver",
            "sh -c 'if [ -z \"${DISPLAY:-}\" ] && [ -z \"${WAYLAND_DISPLAY:-}\" ]; then echo \"No hay una sesión gráfica disponible para abrir el navegador.\" >&2; exit 1; fi; exec xdg-open https://www.codeweavers.com/crossover/download-links/'",
        )
        .short("Abrir descarga oficial")
        .subgroup(COMPAT_CROSSOVER)
        .subgroup_description(compatibility_description(COMPAT_CROSSOVER))
        .group(WINDOWS_COMPAT_GROUP)
        .verb("Abrir")
        .check(Some(CROSSOVER_INSTALLED))
        .done("Descarga abierta; CrossOver todavía no está instalado.")
        .hint("Alternativa comercial a Wine con soporte técnico y buena integración de aplicaciones como Microsoft Office."),
        InstallAction::new(
            "compat-crossover-check",
            "Comprobar CrossOver",
            CROSSOVER_VERSION_COMMAND,
        )
        .short("Ver versión instalada")
        .subgroup(COMPAT_CROSSOVER)
        .subgroup_description(compatibility_description(COMPAT_CROSSOVER))
        .group(WINDOWS_COMPAT_GROUP)
        .verb("Verificar")
        .done("Comprobación de CrossOver terminada."),
        compatibility_open_action(
            "compat-crossover-open",
            "Abrir CrossOver",
            CROSSOVER_OPEN_COMMAND,
            COMPAT_CROSSOVER,
            CROSSOVER_INSTALLED,
            "Inicia la instalación de CrossOver detectada en ~/cxoffice, /opt/cxoffice o PATH.",
        ),
        InstallAction::new(
            "compat-crossover-update",
            "Actualizar CrossOver",
            CROSSOVER_UPDATE_COMMAND,
        )
        .short("Abrir descarga de la última versión")
        .subgroup(COMPAT_CROSSOVER)
        .subgroup_description(compatibility_description(COMPAT_CROSSOVER))
        .group(WINDOWS_COMPAT_GROUP)
        .verb("Actualizar")
        .requires(Some(CROSSOVER_INSTALLED))
        .done("Descarga de actualización abierta; ejecuta el instalador oficial para completar la actualización.")
        .hint("CrossOver se actualiza mediante el instalador oficial de CodeWeavers; no se reemplaza silenciosamente ninguna instalación."),
        InstallAction::new(
            "compat-crossover-uninstall",
            "Desinstalar CrossOver",
            CROSSOVER_UNINSTALL_COMMAND,
        )
        .short("Abrir desinstalador oficial")
        .subgroup(COMPAT_CROSSOVER)
        .subgroup_description(compatibility_description(COMPAT_CROSSOVER))
        .group(WINDOWS_COMPAT_GROUP)
        .verb("Desinstalar")
        .requires(Some(CROSSOVER_INSTALLED))
        .hint("Abre el desinstalador oficial de CrossOver; podrás decidir allí si conservas las botellas."),
        compatibility_open_action(
            "compat-lutris-open",
            "Abrir Lutris",
            "lutris",
            COMPAT_LUTRIS,
            "lutris",
            "Centraliza juegos, launchers y runners Wine, Proton y DOSBox.",
        ),
        compatibility_open_action(
            "compat-steam-open",
            "Abrir Steam",
            "steam",
            COMPAT_STEAM,
            "steam",
            "Gestiona juegos Windows con Proton y permite seleccionar Proton-GE desde Steam.",
        ),
        compatibility_open_action(
            "compat-protonup-open",
            "Abrir ProtonUp-Qt",
            "protonup-qt",
            COMPAT_PROTONUP,
            "protonup-qt",
            "Instala y gestiona Proton-GE y otros runners para Steam y Lutris.",
        ),
        compatibility_open_action(
            "compat-virt-manager-open",
            "Abrir virt-manager",
            "virt-manager",
            COMPAT_VIRT_MANAGER,
            "virt-manager",
            "Gestiona máquinas virtuales QEMU/KVM; ofrece la compatibilidad más completa, con mayor consumo.",
        ),
        compatibility_open_action(
            "compat-gnome-boxes-open",
            "Abrir GNOME Boxes",
            "gnome-boxes",
            COMPAT_GNOME_BOXES,
            "gnome-boxes",
            "Interfaz sencilla para crear y abrir máquinas virtuales QEMU/KVM.",
        ),
    ];
    if !bottles_from_flatpak {
        open_actions.push(compatibility_open_action(
            "compat-bottles-open",
            "Abrir Bottles",
            "bottles",
            COMPAT_BOTTLES,
            "bottles",
            "Gestiona prefijos separados, runners Wine/Proton, dependencias y configuración por aplicación.",
        ));
    }
    actions.extend(open_actions);
    actions
}

/// PowerShell NO está en los repositorios oficiales de ninguna distribución
/// grande: Microsoft lo publica por su cuenta (repo propio, Snap o tarball), y
/// en Arch vive en el AUR. Escribir `pacman -S powershell` o `apt install
/// powershell` en la terminal solo produce "no se ha encontrado el paquete",
/// que es exactamente lo que veía el usuario. Así que las acciones se generan a
/// partir de lo que ESTE sistema puede usar de verdad, y si no hay ninguna vía
/// disponible se ofrece primero el requisito (snapd) en vez de un comando
/// condenado a fallar.
///
/// `aur_helper` es `paru` o `yay` si alguno está instalado. Se invocan SIN sudo
/// a propósito: piden ellos la contraseña cuando toca y makepkg se niega a
/// ejecutarse como root.
fn power_shell_actions(
    pkg_manager: &str,
    has_snap: bool,
    aur_helper: Option<&str>,
    t: &Translator,
) -> Vec<InstallAction> {
    let aur = aur_helper.filter(|_| pkg_manager == "pacman");
    let mut installers = Vec::new();

    // La vía que Microsoft documenta para esta familia de distribución: su
    // propio repositorio. Es la primera de la lista donde existe, porque deja
    // PowerShell como un paquete más del sistema — se actualiza con el resto y
    // se desinstala con el gestor, cosa que ni Snap ni un tarball dan.
    //
    // La URL se compone en el momento a partir de /etc/os-release en vez de
    // llevar la distribución escrita: así vale igual para Ubuntu 22.04 que para
    // Debian 12 sin tocar el catálogo.
    if let Some(command) = microsoft_repo_install(pkg_manager) {
        installers.push(
            InstallAction::new(
                "pkg-pwsh-msrepo",
                "Instalar PowerShell (repositorio de Microsoft)",
                command,
            )
            .short("Instalar desde el repositorio de Microsoft")
            .check(Some("pwsh"))
            .hint(
                "Añade el repositorio oficial de Microsoft para esta distribución y luego instala \
                 el paquete. Es la vía que Microsoft documenta: PowerShell queda como un paquete \
                 normal del sistema y se actualiza con los demás.",
            ),
        );
    }

    if let Some(aur) = aur {
        installers.push(
            InstallAction::new(
                "pkg-pwsh-aur",
                format!("Instalar PowerShell (AUR · {aur})"),
                format!(
                    "{aur} -S {} --noconfirm powershell-bin",
                    if aur == "paru" {
                        "--skipreview --noprovides"
                    } else {
                        "--answerdiff=None --answeredit=None --noprovides"
                    }
                ),
            )
            .short(format!("Instalar desde el AUR con {aur}"))
            .check(Some("pwsh"))
            .hint(
                "powershell-bin son los binarios oficiales de Microsoft empaquetados para Arch. El \
                 asistente del AUR no se ejecuta como root: pedirá la contraseña cuando la \
                 necesite.",
            ),
        );
    }
    if has_snap {
        installers.push(
            InstallAction::new(
                "pkg-pwsh-snap",
                "Instalar PowerShell (Snap oficial)",
                "sudo snap install powershell --classic",
            )
            .short("Instalar desde Snap")
            .check(Some("pwsh"))
            .hint(
                "Instala el paquete estable de PowerShell publicado en Snap. PowerShell aparecerá \
                 como entorno al refrescar.",
            ),
        );
    }
    // Ninguna vía directa disponible. En vez de escribir un comando que se sabe
    // que va a fallar, se ofrece el requisito que sí está en los repositorios
    // oficiales de todas las distribuciones.
    if installers.is_empty() {
        let install = linux_pkg_commands(pkg_manager)
            .map(|commands| commands.install)
            .unwrap_or_default();
        let snapd = SNAPD_INSTALL
            .iter()
            .find(|(name, _)| *name == pkg_manager)
            .map(|(_, command)| (*command).to_string())
            .unwrap_or_else(|| format!("{install} snapd"));
        let arch = if pkg_manager == "pacman" {
            " (en Arch vive en el AUR)"
        } else {
            ""
        };
        installers.push(
            InstallAction::new(
                "pkg-pwsh-snapd",
                t.tp(
                    "action.pkg-pwsh.label",
                    &[("source", pkg_manager.to_string())],
                    "Instalar snapd, requisito para PowerShell ({source})",
                ),
                snapd,
            )
            .short(t.tp(
                "action.pkg-pwsh.shortLabel",
                &[("source", pkg_manager.to_string())],
                "Instalar snapd con {source}",
            ))
            .check(Some("snap"))
            .hint(format!(
                "Microsoft no publica PowerShell en los repositorios de las distribuciones{arch}, \
                 así que \"{install} powershell\" solo responde que el paquete no existe. Snap es \
                 la vía soportada: instala snapd, refresca este panel y aparecerá \"Instalar \
                 PowerShell (Snap oficial)\"."
            )),
        );
        if pkg_manager == "pacman" {
            installers.push(
                InstallAction::new(
                    "pkg-paru",
                    "Instalar paru, asistente del AUR",
                    "sudo pacman -S --needed --noconfirm base-devel git \
                     && git clone https://aur.archlinux.org/paru-bin.git /tmp/paru-bin \
                     && cd /tmp/paru-bin && makepkg -si",
                )
                .short("Instalar el asistente del AUR")
                .check(Some("paru"))
                .hint(
                    "Alternativa a snapd en Arch: paru da acceso al AUR, donde está powershell-bin. \
                     Clona el repositorio del propio asistente y lo compila con makepkg; revisa el \
                     comando antes de aceptarlo.",
                ),
            );
        }
    }

    // El primero de la lista es la vía recomendada en ESTE sistema y conserva
    // el id estable `pkg-pwsh`: es al que apunta la sugerencia automática de
    // `command_not_found` cuando la shell responde "pwsh: orden no encontrada".
    installers[0].id = "pkg-pwsh".to_string();

    // Actualizar y desinstalar solo por una vía que exista aquí. Sin
    // repositorio de Microsoft, AUR ni Snap no se ofrece ninguna: no hay forma
    // de saber de dónde salió el pwsh instalado, y adivinarlo con el gestor de
    // la distribución reproduciría el mismo "paquete no encontrado".
    //
    // El repositorio de Microsoft va primero porque, una vez añadido, PowerShell
    // es un paquete normal: se actualiza y se quita con el gestor del sistema.
    if let (Some(commands), true) = (
        linux_pkg_commands(pkg_manager),
        microsoft_repo_install(pkg_manager).is_some(),
    ) {
        installers.push(
            InstallAction::new(
                "pkg-pwsh-update",
                "Actualizar PowerShell",
                format!("{} powershell", commands.update_one),
            )
            .short("Actualizar a la última versión")
            .verb("Actualizar")
            .requires(Some("pwsh")),
        );
        installers.push(
            InstallAction::new(
                "pkg-pwsh-uninstall",
                "Desinstalar PowerShell",
                format!("{} powershell", commands.remove),
            )
            .short("Desinstalar del sistema")
            .verb("Desinstalar")
            .requires(Some("pwsh"))
            .hint("El repositorio de Microsoft se queda añadido; quitarlo es aparte."),
        );
    } else if let Some(aur) = aur {
        installers.push(
            InstallAction::new(
                "pkg-pwsh-update",
                format!("Actualizar PowerShell (AUR · {aur})"),
                format!(
                    "{aur} -S {} --noconfirm powershell-bin",
                    if aur == "paru" {
                        "--skipreview --noprovides"
                    } else {
                        "--answerdiff=None --answeredit=None --noprovides"
                    }
                ),
            )
            .short("Actualizar a la última versión")
            .verb("Actualizar")
            .requires(Some("pwsh")),
        );
        installers.push(
            InstallAction::new(
                "pkg-pwsh-uninstall",
                "Desinstalar PowerShell",
                "sudo pacman -Rs --noconfirm powershell-bin",
            )
            .short("Desinstalar del sistema")
            .verb("Desinstalar")
            .requires(Some("pwsh")),
        );
    } else if has_snap {
        installers.push(
            InstallAction::new(
                "pkg-pwsh-update",
                "Actualizar PowerShell (Snap)",
                "sudo snap refresh powershell",
            )
            .short("Actualizar a la última versión")
            .verb("Actualizar")
            .requires(Some("pwsh")),
        );
        installers.push(
            InstallAction::new(
                "pkg-pwsh-uninstall",
                "Desinstalar PowerShell (Snap)",
                "sudo snap remove powershell",
            )
            .short("Desinstalar del sistema")
            .verb("Desinstalar")
            .requires(Some("pwsh")),
        );
    }

    installers.push(
        InstallAction::new("pkg-pwsh-version", "Ver versión de PowerShell", "pwsh -v")
            .short("Ver versión instalada")
            .verb("Versión")
            .requires(Some("pwsh")),
    );
    installers
}

// Nombres de paquete que cambian de una distro a otra. Los lenguajes y las
// shells llevan los suyos en LINUX_TOOLS; aquí quedan solo los de las
// herramientas que no pasan por tool_lifecycle_actions.
#[rustfmt::skip]
static LINUX_DOCKER_PKG: &[(&str, &str)] = &[("apt", "docker.io"), ("dnf", "moby-engine"), ("pacman", "docker"), ("zypper", "docker"), ("apk", "docker")];
#[rustfmt::skip]
static LINUX_ADB_PKG: &[(&str, &str)] = &[("apt", "android-tools-adb"), ("dnf", "android-tools"), ("pacman", "android-tools"), ("zypper", "android-tools"), ("apk", "android-tools")];
#[rustfmt::skip]
static LINUX_SSH_PKG: &[(&str, &str)] = &[("apt", "openssh-client"), ("dnf", "openssh-clients"), ("pacman", "openssh"), ("zypper", "openssh-clients"), ("apk", "openssh-client")];

fn package_for(table: &[(&str, &'static str)], pkg_manager: &str) -> &'static str {
    super::system_profile::name_keys(pkg_manager)
        .into_iter()
        .find_map(|key| table.iter().find(|(name, _)| *name == key))
        .map(|(_, package)| *package)
        .unwrap_or_default()
}

fn linux_actions(context: &InstallContext, t: &Translator) -> Vec<InstallAction> {
    let pkg_manager = context.pkg_manager.as_deref();
    let has_snap = context.has_snap;
    let has_flatpak = context.has_flatpak;
    let projects_folder = context.projects_folder.as_str();
    let aur_helper = context.aur_helper.as_deref();
    let known_manager = pkg_manager.is_some_and(|name| linux_pkg_commands(name).is_some());
    // Un gestor desconocido (o ninguno) cae en apt: es el más extendido y sus
    // comandos son los que más probabilidades tienen de servir.
    let pm = pkg_manager
        .filter(|name| linux_pkg_commands(name).is_some())
        .unwrap_or("apt");
    let commands = linux_pkg_commands(pm).expect("apt siempre está en la tabla");
    // Con la raíz de solo lectura, o sin gestor conocido, las herramientas
    // van a Homebrew si está: instala en el usuario y no se pierde con la
    // siguiente imagen del sistema. Lo que brew no tiene sigue con el gestor.
    let user_store = context.has_brew && (context.read_only.is_some() || !known_manager);

    let mut actions = vec![git_pull_projects_posix_action(projects_folder)];

    // Estos componentes no tienen paquete oficial en Arch. Si no hay paru o
    // yay, se ofrece primero el requisito dentro de "Lenguajes" y se omiten
    // sus acciones de ciclo de vida: así el instalador guiado nunca genera un
    // `pacman -S` condenado a responder "paquete no encontrado".
    if pm == "pacman"
        && aur_helper.is_none()
        && LINUX_TOOLS.iter().any(|tool| tool.aur_package.is_some())
    {
        actions.push(aur_helper_install_action(
            "pkg-paru-languages",
            LANGUAGES_GROUP,
        ));
    }

    actions.extend(
        LINUX_TOOLS
            .iter()
            .chain(LINUX_VIEWERS.iter())
            .chain(FILE_MANAGER_TOOLS.iter())
            .flat_map(|tool| {
                if user_store {
                    if let Some(package) = tool.package_for("brew") {
                        return tool_lifecycle_actions(tool, package, &BREW_COMMANDS, "brew", t);
                    }
                }
                if pm == "pacman" {
                    if let Some(package) = tool.aur_package {
                        return aur_helper
                            .map(|helper| aur_tool_lifecycle_actions(tool, package, helper, t))
                            .unwrap_or_default();
                    }
                }
                let Some(package) = tool.package_for(pm) else {
                    return Vec::new();
                };
                tool_lifecycle_actions(tool, package, commands, pm, t)
            }),
    );
    actions.extend(linux_code_editor_actions(pm, commands, t));
    actions.extend(linux_blesh_actions());
    actions.push(posix_sh_action());
    actions.push(python_pip_action("linux", Some(pm), "python3"));
    actions.push(elixir_otp_action("linux", Some(pm)));
    actions.extend(ecosystem_actions("python3", "npm", false));
    actions.extend(ai_actions("linux", "python3", "npm", t));

    // En Linux "Compatibilidad Windows" es lo que en Windows es WSL: la forma
    // de ejecutar lo del otro sistema. PowerShell y Wine son dos herramientas
    // distintas, así que cada una lleva su propio plegable.
    actions.extend(in_subgroup(
        WINDOWS_COMPAT_GROUP,
        "PowerShell",
        power_shell_actions(pm, has_snap, aur_helper, t),
    ));
    actions.extend(in_subgroup(
        WINDOWS_COMPAT_GROUP,
        "Wine · cmd.exe y VBS",
        vec![
            InstallAction::new(
                "pkg-wine",
                t.tp(
                    "action.pkg-wine.label",
                    &[("source", pm.to_string())],
                    "Instalar compatibilidad CMD/VBS con Wine ({source})",
                ),
                wine_install_command(pm, commands),
            )
            .short(t.tp(
                "action.installShort",
                &[("source", pm.to_string())],
                "Instalar con {source}",
            ))
            .check(Some("wine"))
            .hint(wine_hint(pm)),
            InstallAction::new(
                "wine-check",
                "Comprobar CMD compatible de Wine",
                "wine cmd /c ver",
            )
            .short("Comprobar que el CMD responde")
            .verb("Verificar")
            .requires(Some("wine")),
            // Muchos .exe y .msi antiguos necesitan componentes de Windows que
            // Wine no puede redistribuir (vcrun, .NET, fuentes básicas).
            // winetricks es la herramienta con la que se instalan, y sin ella
            // "Wine no funciona" acaba siendo "le falta una DLL".
            InstallAction::new(
                "pkg-winetricks",
                "Instalar winetricks (componentes de Windows para Wine)",
                format!("{} winetricks", commands.install),
            )
            .short("Instalar winetricks")
            .check(Some("winetricks"))
            .requires(Some("wine"))
            .hint(
                "Instala dentro del prefijo de Wine los componentes que Wine no puede \
                 redistribuir (Visual C++, .NET, fuentes). Es lo que hace falta cuando un .exe \
                 se queja de una DLL que falta.",
            ),
            InstallAction::new(
                "pkg-wine-update",
                "Actualizar Wine",
                format!("{} wine", commands.update_one),
            )
            .short("Actualizar a la última versión")
            .verb("Actualizar")
            .requires(Some("wine")),
            InstallAction::new(
                "pkg-wine-uninstall",
                "Desinstalar Wine",
                format!("{} wine", commands.remove),
            )
            .short("Desinstalar del sistema")
            .verb("Desinstalar")
            .requires(Some("wine"))
            .hint("El prefijo con los programas instalados (~/.wine) no se borra."),
        ],
    ));
    actions.extend(linux_windows_compatibility_actions(
        pm,
        commands,
        has_flatpak,
        t,
    ));

    let docker_pkg = package_for(LINUX_DOCKER_PKG, pm);
    actions.extend(in_subgroup(
        DOCKER_GROUP,
        "Docker",
        vec![
            InstallAction::new(
                "pkg-docker",
                t.tp(
                    "action.pkg-docker.label",
                    &[("source", pm.to_string())],
                    "Instalar Docker ({source})",
                ),
                format!("{} {docker_pkg}", commands.install),
            )
            .short(t.tp(
                "action.installShort",
                &[("source", pm.to_string())],
                "Instalar con {source}",
            ))
            .check(Some("docker"))
            .hint(
                "Instala el motor y el cliente, pero no arranca el daemon automáticamente. Para \
                 iniciarlo usa la acción separada. Para usar docker sin sudo: sudo usermod -aG docker \
                 $USER (requiere cerrar sesión y volver a entrar).",
            ),
            InstallAction::new(
                "pkg-docker-update",
                "Actualizar Docker",
                format!("{} {docker_pkg}", commands.update_one),
            )
            .short("Actualizar a la última versión")
            .verb("Actualizar")
            .requires(Some("docker")),
            InstallAction::new(
                "pkg-docker-uninstall",
                "Desinstalar Docker",
                format!(
                    "sudo systemctl disable --now docker; {} {docker_pkg}",
                    commands.remove
                ),
            )
            .short("Desinstalar del sistema")
            .verb("Desinstalar")
            .requires(Some("docker"))
            .hint(
                "Detiene el servicio y elimina el paquete. Las imágenes y volúmenes en \
                 /var/lib/docker no se borran.",
            ),
            InstallAction::new("pkg-docker-version", "Ver versión de Docker", "docker --version")
                .short("Ver versión instalada")
                .verb("Versión")
                .requires(Some("docker")),
            docker_check_action(),
            docker_list_action(),
            InstallAction::new(
                "docker-start-linux",
                "Iniciar servicio Docker",
                "sudo systemctl start docker",
            )
            .short("Iniciar el servicio")
            .hint(
                "En Linux el daemon es un servicio del sistema: requiere sudo, por eso la app no lo \
                 arranca sola.",
            )
            .verb("Iniciar")
            .requires(Some("docker")),
        ],
    ));

    let adb_pkg = package_for(LINUX_ADB_PKG, pm);
    actions.extend(in_subgroup(
        ADB_GROUP,
        ADB_SUBGROUP,
        vec![
            InstallAction::new(
                "pkg-adb",
                t.tp(
                    "action.pkg-adb.label",
                    &[("source", pm.to_string())],
                    "Instalar ADB / Android Platform Tools ({source})",
                ),
                format!("{} {adb_pkg}", commands.install),
            )
            .short(t.tp(
                "action.installShort",
                &[("source", pm.to_string())],
                "Instalar con {source}",
            ))
            .check(Some("adb")),
            InstallAction::new(
                "pkg-adb-update",
                t.tp(
                    "action.pkg-adb-update.label",
                    &[("source", pm.to_string())],
                    "Actualizar ADB a la última versión ({source})",
                ),
                format!("{} {adb_pkg}", commands.update_one),
            )
            .short(t.t("action.updateShort", "Actualizar a la última versión"))
            .verb("Actualizar")
            .requires(Some("adb")),
            InstallAction::new(
                "pkg-adb-uninstall",
                "Desinstalar ADB",
                format!("{} {adb_pkg}", commands.remove),
            )
            .short("Desinstalar del sistema")
            .verb("Desinstalar")
            .requires(Some("adb")),
            InstallAction::new(
                "adb-check",
                "Ver dispositivos ADB conectados",
                "adb devices",
            )
            .short("Ver dispositivos conectados")
            .verb("Ver")
            .requires(Some("adb")),
            InstallAction::new("adb-version", "Ver versión de ADB", "adb version")
                .short("Ver versión instalada")
                .verb("Versión")
                .requires(Some("adb")),
        ],
    ));

    let ssh_pkg = package_for(LINUX_SSH_PKG, pm);
    actions.extend(in_subgroup(
        SSH_GROUP,
        SSH_SUBGROUP,
        vec![
            InstallAction::new(
                "pkg-ssh",
                t.tp(
                    "action.pkg-ssh.label",
                    &[("source", pm.to_string())],
                    "Instalar cliente SSH ({source})",
                ),
                format!("{} {ssh_pkg}", commands.install),
            )
            .short(t.tp(
                "action.installShort",
                &[("source", pm.to_string())],
                "Instalar con {source}",
            ))
            .check(Some("ssh")),
            InstallAction::new(
                "pkg-ssh-update",
                "Actualizar cliente SSH",
                format!("{} {ssh_pkg}", commands.update_one),
            )
            .short("Actualizar a la última versión")
            .verb("Actualizar")
            .requires(Some("ssh")),
            InstallAction::new(
                "pkg-ssh-uninstall",
                "Desinstalar cliente SSH",
                format!("{} {ssh_pkg}", commands.remove),
            )
            .short("Desinstalar del sistema")
            .verb("Desinstalar")
            .requires(Some("ssh")),
            InstallAction::new("ssh-check", "Ver versión de SSH instalada", "ssh -V")
                .short("Ver versión instalada")
                .verb("Versión")
                .requires(Some("ssh")),
        ],
    ));

    actions.push(
        InstallAction::new(
            "pkg-update",
            "Actualizar paquetes del sistema",
            commands.update,
        )
        .verb("Actualizar"),
    );
    actions.extend(updates::posix_update_actions(
        "linux",
        Some(commands),
        aur_helper,
        &updates::skipped_sources(),
    ));
    if context.has_brew {
        actions.push(
            InstallAction::new(
                "brew-update",
                "Actualizar paquetes (brew)",
                BREW_COMMANDS.update,
            )
            .verb("Actualizar")
            .requires(Some("brew")),
        );
    }
    if let Some(read_only) = context.read_only {
        apply_read_only(&mut actions, read_only, pm, commands, known_manager);
    }
    actions
}

/// En un sistema de solo lectura cada acción del gestor del sistema dice lo
/// que va a pasar; en NixOS sin gestor conocido no se ofrece el apt de
/// respaldo, que ahí no existe.
fn apply_read_only(
    actions: &mut Vec<InstallAction>,
    read_only: ReadOnlySystem,
    pm: &str,
    commands: &PkgCommands,
    known_manager: bool,
) {
    let uses_system = |action: &InstallAction| {
        [
            commands.install,
            commands.update,
            commands.update_one,
            commands.remove,
        ]
        .into_iter()
        .chain(commands.remove_core)
        .any(|prefix| action.command.contains(prefix))
    };
    if read_only == ReadOnlySystem::Nix && !known_manager {
        actions.retain(|action| !uses_system(action));
        actions.push(
            InstallAction::new(
                "nix-profile-list",
                "Ver lo instalado en tu perfil de Nix",
                "nix profile list || nix-env -q",
            )
            .short("Ver tu perfil de Nix")
            .verb("Ver")
            .requires(Some("nix"))
            .hint(read_only_note(read_only, pm, false)),
        );
        return;
    }
    let image_based = super::system_profile::manager(pm).is_some_and(|manager| manager.image_based);
    let note = read_only_note(read_only, pm, image_based);
    for action in actions.iter_mut().filter(|action| uses_system(action)) {
        action.hint = Some(match action.hint.take() {
            Some(hint) => format!("{hint} {note}"),
            None => note.clone(),
        });
    }
}

fn read_only_note(read_only: ReadOnlySystem, pm: &str, image_based: bool) -> String {
    if image_based {
        format!(
            "Sistema de imagen: {pm} añade el paquete como una capa sobre la imagen y el \
             cambio entra en el siguiente arranque. Para herramientas de tu usuario, Homebrew \
             o un contenedor (toolbox, distrobox) no necesitan reiniciar."
        )
    } else if read_only == ReadOnlySystem::Nix {
        "NixOS: el sistema se declara en su configuración (configuration.nix o un flake). \
         Para probar una herramienta sin instalarla: nix-shell -p <paquete>."
            .to_string()
    } else {
        format!(
            "La raíz del sistema es de solo lectura: {pm} puede negarse a instalar o perder lo \
             instalado con la siguiente actualización del sistema. Homebrew instala en tu \
             usuario y no se ve afectado."
        )
    }
}

// ---- Ensamblado ----

/// Red de seguridad para las acciones sueltas que no declaran apartado. Antes
/// comparaba con `starts_with` y las de id `pkg-docker-*` / `pkg-adb-*` caían
/// en "Sistema y herramientas": Docker aparecía a la vez ahí y en su propio
/// apartado. Ahora el nombre de la herramienta se busca en cualquier tramo del
/// id, no solo al principio.
fn default_group(mut action: InstallAction) -> InstallAction {
    if !action.group.is_empty() {
        return action;
    }
    let parts: Vec<&str> = action.id.split('-').collect();
    let has = |name: &str| parts.contains(&name);
    action.group = if has("docker") {
        DOCKER_GROUP
    } else if has("adb") {
        ADB_GROUP
    } else if has("ssh") {
        SSH_GROUP
    } else if has("update") || has("upgrade") || has("pull") {
        UPDATES_GROUP
    } else {
        TOOLS_GROUP
    }
    .to_string();
    action
}

/// Completa la finalidad en una sola frontera para que instalar, actualizar,
/// comprobar y desinstalar compartan el mismo texto semántico. Así `hint`
/// puede limitarse a requisitos, permisos y procedencia.
fn describe_action(mut action: InstallAction) -> InstallAction {
    if action.description.is_none() {
        if let Some(description) = action_description(&action.id) {
            action.description = Some(description.to_string());
        } else if let Some(description) = action.subgroup_description.clone() {
            action.description = Some(description);
        }
    }
    // La de un programa dentro del apartado no explica el apartado entero.
    if action.subgroup_description.is_none()
        && action.subgroup_item.is_none()
        && action.group != FRAMEWORKS_GROUP
        && action.group != WSL_GROUP
    {
        action.subgroup_description = action.description.clone();
    }
    action
}

/// El panel se pinta en el orden en que llegan las acciones, así que el orden
/// de los apartados se decide aquí y no depende de en qué punto del catálogo
/// esté escrita cada acción. Dentro de cada apartado se respeta el orden
/// original: el frontend es quien coloca lo instalado antes que lo pendiente.
fn sort_by_group(mut actions: Vec<InstallAction>) -> Vec<InstallAction> {
    let rank = |name: &str| {
        GROUP_ORDER
            .iter()
            .position(|group| *group == name)
            .unwrap_or(GROUP_ORDER.len())
    };
    // `sort_by` es estable, así que dos acciones del mismo apartado conservan
    // el orden en el que las escribió el catálogo.
    actions.sort_by(|a, b| {
        rank(&a.group).cmp(&rank(&b.group)).then_with(|| {
            // Dos apartados fuera del orden fijo: alfabético, para que al menos
            // sea estable y previsible. Hoy no ocurre — todo apartado del
            // catálogo está en GROUP_ORDER — pero un apartado nuevo sin
            // declarar tiene que caer en algún sitio concreto.
            a.group.cmp(&b.group)
        })
    });
    actions
}

/// El catálogo completo para este sistema, ya ordenado por apartados. Sigue sin
/// filtrar: qué acciones tienen sentido aquí lo decide quien las pide, que es
/// el único que sabe qué comandos existen en el PATH.
/// 22-11 (Romen, cargo-binstall: «requires rustc 1.100 or newer» con 1.96):
/// «no debería fallar, sino actualizar». Si `cargo install` falla y hay
/// rustup, se actualiza Rust (`rustup update stable`) y se reintenta UNA vez,
/// diciéndolo en pantalla. En Windows va en PowerShell (la acción se adapta a
/// cualquier pestaña; PowerShell 5 no entiende `||`); en Linux y macOS,
/// `a || b && c`, que bash, zsh y fish leen igual. La sonda sigue leyendo el
/// paquete tras `--verbose`.
fn cargo_retry_with_newer_rust(mut action: InstallAction, windows: bool) -> InstallAction {
    let command = action.command.trim().to_string();
    let is_cargo_install =
        command.starts_with("cargo install --verbose ") && !command.contains(['&', '|', ';']);
    if !is_cargo_install {
        return action;
    }
    action.command = if windows {
        action.shell = Some("powershell".into());
        format!(
            "{command} ; if ($LASTEXITCODE -ne 0 -and (Get-Command rustup -ErrorAction SilentlyContinue)) {{ Write-Host 'Cargo no pudo instalarlo; suele ser que pide un Rust más nuevo. Se actualiza Rust (rustup update stable) y se reintenta una vez.'; rustup update stable; if ($LASTEXITCODE -eq 0) {{ {command} }} }}"
        )
    } else {
        format!("{command} || rustup update stable && {command}")
    };
    action
}

fn with_privilege(
    mut action: InstallAction,
    privilege: Option<super::system_profile::Privilege>,
) -> InstallAction {
    if let Some(command) = privilege
        .and_then(|privilege| super::system_profile::apply_privilege(&action.command, privilege))
    {
        action.command = command;
    }
    action
}

/// Id de «Actualizar todo (todos los orígenes)».
pub const UPGRADE_EVERYTHING_ID: &str = "upgrade-everything";

pub fn get_install_actions(context: &InstallContext, t: &Translator) -> Vec<InstallAction> {
    let actions = match context.platform.as_str() {
        "windows" => windows_actions(context.wsl.as_ref(), &context.projects_folder, t),
        "macos" => mac_actions(&context.projects_folder, t),
        _ => linux_actions(context, t),
    };
    let windows = context.platform == "windows";
    // El catálogo escribe `sudo`; en un Linux sin sudo (root, doas, run0,
    // pkexec) se cambia por lo que haya.
    let privilege = match context.platform.as_str() {
        "windows" | "macos" => None,
        _ => context.privilege,
    };
    sort_by_group(
        actions
            .into_iter()
            .map(|action| cargo_retry_with_newer_rust(action, windows))
            .map(|action| with_privilege(action, privilege))
            .map(default_group)
            .map(describe_action)
            .map(|action| if windows { mark_admin(action) } else { action })
            .collect(),
    )
}

/// Los programas del apartado «Shells» en Windows, sin los que solo elevan.
#[cfg(all(test, windows))]
pub(crate) fn windows_shells() -> impl Iterator<Item = &'static str> {
    WINDOWS_TOOLS
        .iter()
        .filter(|tool| tool.group == SHELLS_GROUP && tool.cmd != "gsudo")
        .map(|tool| tool.cmd)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 22-11: una herramienta de Rust que pide un Rust más nuevo no falla:
    /// se actualiza Rust y se reintenta una vez; la sonda sigue igual.
    #[test]
    fn cargo_reintenta_con_un_rust_mas_nuevo() {
        let windows = get_install_actions(&contexto("windows"), &t());
        let binstall = windows
            .iter()
            .find(|a| a.id == "framework-cargo-binstall")
            .unwrap();
        assert_eq!(binstall.shell.as_deref(), Some("powershell"));
        assert!(binstall
            .command
            .starts_with("cargo install --verbose cargo-binstall ; if ($LASTEXITCODE -ne 0"));
        assert!(binstall.command.contains("rustup update stable"));
        assert_eq!(
            binstall.check_cmd.as_deref(),
            Some("ecosystem:cargo|cargo|cargo-binstall")
        );
        let linux = get_install_actions(&contexto("linux"), &t());
        let binstall = linux
            .iter()
            .find(|a| a.id == "framework-cargo-binstall")
            .unwrap();
        assert_eq!(
            binstall.command,
            "cargo install --verbose cargo-binstall || rustup update stable && cargo install --verbose cargo-binstall"
        );
    }

    /// 22-11: si la instalación falla, se dice por qué con lo que apuntó
    /// Windows Installer (con VirtualBox solo salía «código de salida: 1»).
    #[test]
    fn una_instalacion_fallida_explica_lo_que_dijo_windows_installer() {
        let command = winget_install_command("Oracle.VirtualBox");
        assert!(command.starts_with("$wtStart = Get-Date; $wtTarget = $null; $wtBefore"));
        assert!(command.contains("ProviderName = 'MsiInstaller'; StartTime = $wtStart"));
        assert!(command.contains("Windows Installer explica el fallo:"));
        assert!(command.contains("if ($wtCode -ne 0)"));
        // «Ya instalado y sin versión nueva» (0x8A15002B, 0x8A150061) no es
        // un fallo (22-11, «Preparar OTP para Mix» salía en rojo).
        assert!(command.contains("if ($wtCode -in @(-1978335189, -1978335135))"));
        assert!(command
            .contains("Oracle.VirtualBox ya estaba instalado y no hay una versión más nueva"));
    }

    /// 21-11 (VirtualBox, Romen): su instalador rechaza la carpeta propia
    /// («Invalid installation directory specified!»): va a la de siempre y no
    /// se ofrece moverlo. Los demás la intentan y, si el instalador falla, se
    /// repite una vez sin ella.
    #[test]
    fn virtualbox_se_instala_en_su_carpeta_y_los_demas_reintentan_sin_la_propia() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let command = |id: &str| {
            actions
                .iter()
                .find(|action| action.id == id)
                .unwrap_or_else(|| panic!("falta {id}"))
                .command
                .clone()
        };
        let vbox = command("winget-virtualbox");
        assert!(
            vbox.contains("if ($env:WTERMINAL_PROGRAMS -and '') {"),
            "{vbox}"
        );
        let other = actions
            .iter()
            .find(|action| {
                // «Actualizar todo» también sabe instalar: no es una de estas.
                action.command.starts_with("$wtStart") && action.id != "winget-virtualbox"
            })
            .expect("otra instalación de WinGet")
            .command
            .clone();
        assert!(
            other.contains("if ($env:WTERMINAL_PROGRAMS -and '1') {"),
            "{other}"
        );
        for text in [&vbox, &other] {
            assert!(
                text.contains("if ($wtCode -eq -1978335226 -and $wtLocation.Count) {"),
                "{text}"
            );
            assert!(
                text.contains("$wtLocation = @(); $wtTarget = $null; winget install --id"),
                "{text}"
            );
            assert!(
                !text.contains("__OWN__") && !text.contains("__INSTALL__"),
                "{text}"
            );
        }
    }
    use crate::wsl_env::{InstalledDistro, OnlineDistro};

    fn t() -> Translator {
        Translator::default()
    }

    fn contexto(platform: &str) -> InstallContext {
        InstallContext {
            platform: platform.to_string(),
            projects_folder: "C:\\Proyectos".to_string(),
            ..InstallContext::default()
        }
    }

    fn linux_con(pm: &str) -> InstallContext {
        InstallContext {
            pkg_manager: Some(pm.to_string()),
            ..contexto("linux")
        }
    }

    /// 21-12 (Romen: «piénsalo por stores, repos, permisos»): el catálogo
    /// escribe sudo y se adapta a lo que tenga el sistema.
    #[test]
    fn los_permisos_se_adaptan_a_root_doas_y_run0() {
        use crate::packages::system_profile::Privilege;
        let git = |privilege| {
            let context = InstallContext {
                privilege,
                ..linux_con("apt")
            };
            buscar(&get_install_actions(&context, &t()), "pkg-git")
                .command
                .clone()
        };
        assert_eq!(git(None), "sudo apt install -y git");
        assert_eq!(git(Some(Privilege::Sudo)), "sudo apt install -y git");
        assert_eq!(git(Some(Privilege::Root)), "apt install -y git");
        assert_eq!(git(Some(Privilege::Doas)), "doas apt install -y git");
        assert_eq!(git(Some(Privilege::Run0)), "run0 apt install -y git");
        // macOS no se toca.
        let mac = InstallContext {
            privilege: Some(Privilege::Root),
            ..contexto("macos")
        };
        assert!(get_install_actions(&mac, &t())
            .iter()
            .any(|action| action.command.contains("sudo ")));
    }

    #[test]
    fn un_gestor_que_no_se_penso_para_el_catalogo_sirve_por_su_fila() {
        let void = get_install_actions(&linux_con("xbps"), &t());
        assert_eq!(
            buscar(&void, "pkg-git").command,
            "sudo xbps-install -Sy git"
        );
        assert_eq!(
            buscar(&void, "pkg-update").command,
            "sudo xbps-install -Syu"
        );
        // rpm-ostree lee los nombres de dnf.
        let atomic = InstallContext {
            read_only: Some(ReadOnlySystem::Ostree),
            ..linux_con("rpm-ostree")
        };
        let actions = get_install_actions(&atomic, &t());
        let java = buscar(&actions, "pkg-java");
        assert_eq!(
            java.command,
            "sudo rpm-ostree install -y --idempotent java-latest-openjdk-devel"
        );
        assert!(java
            .hint
            .as_deref()
            .unwrap_or_default()
            .contains("siguiente arranque"));
    }

    #[test]
    fn con_la_raiz_de_solo_lectura_y_homebrew_las_herramientas_van_a_brew() {
        let steamos = InstallContext {
            read_only: Some(ReadOnlySystem::ReadOnlyRoot),
            has_brew: true,
            ..linux_con("pacman")
        };
        let actions = get_install_actions(&steamos, &t());
        assert_eq!(buscar(&actions, "pkg-node").command, "brew install node");
        assert_eq!(
            buscar(&actions, "pkg-kubectl").command,
            "brew install kubernetes-cli"
        );
        assert!(actions.iter().any(|action| action.id == "brew-update"));
        // Lo que brew no tiene sigue con el gestor, avisando.
        let vlc = buscar(&actions, "viewer-media");
        assert_eq!(vlc.command, "sudo pacman -S --noconfirm vlc");
        assert!(vlc
            .hint
            .as_deref()
            .unwrap_or_default()
            .contains("solo lectura"));
        // Sin Homebrew: el gestor, con el aviso.
        let sin_brew = InstallContext {
            has_brew: false,
            ..steamos
        };
        let git = buscar(&get_install_actions(&sin_brew, &t()), "pkg-git").clone();
        assert_eq!(git.command, "sudo pacman -S --noconfirm git");
        assert!(git.hint.unwrap_or_default().contains("Homebrew"));
        // Un Linux normal con Homebrew instalado sigue con su gestor.
        let normal = InstallContext {
            has_brew: true,
            ..linux_con("apt")
        };
        assert_eq!(
            buscar(&get_install_actions(&normal, &t()), "pkg-node").command,
            "sudo apt install -y nodejs npm"
        );
    }

    #[test]
    fn en_nixos_no_se_ofrece_el_apt_de_respaldo() {
        let nixos = InstallContext {
            read_only: Some(ReadOnlySystem::Nix),
            ..contexto("linux")
        };
        let actions = get_install_actions(&nixos, &t());
        let apt: Vec<_> = actions
            .iter()
            .filter(|action| action.command.contains("apt "))
            .map(|action| format!("{}: {}", action.id, action.command))
            .collect();
        assert!(apt.is_empty(), "{apt:#?}");
        assert!(actions.iter().any(|action| action.id == "nix-profile-list"));
        // Con Homebrew, las herramientas van a brew.
        let con_brew = InstallContext {
            has_brew: true,
            ..nixos
        };
        assert_eq!(
            buscar(&get_install_actions(&con_brew, &t()), "pkg-git").command,
            "brew install git"
        );
    }

    /// 06-12, suite destructiva: con el paquete de NSudo quitado, el NSudo que
    /// trae WinSlim hacía que el panel siguiera ofreciendo «Desinstalar NSudo
    /// (Chocolatey)». Actualizar y desinstalar con Chocolatey piden su paquete.
    #[test]
    fn actualizar_y_desinstalar_con_chocolatey_piden_su_paquete_y_no_cualquier_copia() {
        let actions = get_install_actions(&contexto("windows"), &t());
        for id in ["choco-nsudo", "choco-ant", "choco-maven", "choco-dart"] {
            for suffix in ["-update", "-uninstall"] {
                let action = buscar(&actions, &format!("{id}{suffix}"));
                let requires = action.requires_cmd.as_deref().unwrap_or_default();
                assert!(
                    requires.ends_with("|__package__"),
                    "{id}{suffix}: {requires}"
                );
            }
            // «Ver versión» vale con el programa de cualquier fuente.
            let version = buscar(&actions, &format!("{id}-version"));
            assert!(!version
                .requires_cmd
                .as_deref()
                .unwrap_or_default()
                .ends_with("|__package__"));
        }
    }

    /// 06-12: «Ver versión de R» era `R --version` y la acción corre en
    /// PowerShell, donde `r` es el alias de Invoke-History: fallaba siempre.
    /// Ninguna orden de PowerShell del catálogo empieza por un alias que tape
    /// el nombre de un programa.
    #[test]
    fn ninguna_orden_de_powershell_empieza_por_un_alias_que_tape_un_programa() {
        const ALIASES: &[&str] = &[
            "r", "h", "curl", "wget", "sc", "sort", "diff", "tee", "kill", "ps", "man", "rd", "md",
            "del", "dir", "ls", "cat", "cp", "mv", "rm", "where", "select", "measure", "compare",
            "start", "history", "type", "gc", "gl", "gp", "gm", "gi", "ni", "iwr",
        ];
        let actions = get_install_actions(&contexto("windows"), &t());
        let wrong: Vec<String> = actions
            .iter()
            .filter(|action| {
                action
                    .shell
                    .as_deref()
                    .is_some_and(|shell| shell.to_ascii_lowercase().contains("powershell"))
            })
            .filter_map(|action| {
                let first = action
                    .command
                    .trim()
                    .split(|c: char| c.is_whitespace() || c == ';' || c == '|')
                    .next()?
                    .to_ascii_lowercase();
                ALIASES
                    .contains(&first.as_str())
                    .then(|| format!("{}: {}", action.id, action.command))
            })
            .collect();
        assert!(
            wrong.is_empty(),
            "órdenes que empiezan por un alias de PowerShell: {wrong:?}"
        );
        assert_eq!(
            buscar(&actions, "winget-r-version").command,
            "R.exe --version"
        );
    }

    fn buscar<'a>(actions: &'a [InstallAction], id: &str) -> &'a InstallAction {
        actions
            .iter()
            .find(|action| action.id == id)
            .unwrap_or_else(|| panic!("no existe la accion '{id}'"))
    }

    fn distro(name: &str, pkg_manager: &str) -> InstalledDistro {
        InstalledDistro {
            name: name.to_string(),
            shell: "/bin/bash".to_string(),
            package_manager: Some(pkg_manager.to_string()),
            shells: vec!["bash".to_string()],
            tools: vec![],
            detailed: true,
            probe_error: false,
            listing_error: false,
            previous_inventory: false,
            unrunnable: vec![],
            host_files_hidden: false,
        }
    }

    #[test]
    fn cada_herramienta_de_windows_ofrece_su_ciclo_de_vida_completo() {
        let actions = get_install_actions(&contexto("windows"), &t());
        for sufijo in ["", "-update", "-uninstall", "-version"] {
            let id = format!("winget-git{sufijo}");
            assert!(
                actions.iter().any(|action| action.id == id),
                "falta la accion '{id}'"
            );
        }
    }

    #[test]
    fn inteligencia_artificial_reune_clis_y_modelos_locales_con_requisitos() {
        let actions = get_install_actions(&contexto("windows"), &t());
        for id in [
            "winget-ollama",
            "winget-claude-code",
            "winget-lmstudio",
            "ai-gemini-cli",
            "ai-codex-cli",
            "ai-copilot-cli",
            "ai-qwen-code",
            "ai-opencode",
            "ai-aider",
        ] {
            assert_eq!(buscar(&actions, id).group, AI_GROUP, "{id}");
        }
        // En Windows Claude Code usa su instalador nativo, no npm.
        assert!(!actions.iter().any(|action| action.id == "ai-claude-code"));
        assert_eq!(
            buscar(&actions, "ai-gemini-cli").command,
            "npm install --global @google/gemini-cli"
        );
        assert!(buscar(&actions, "ai-gemini-cli-uninstall")
            .command
            .contains("@google/gemini-cli"));
        assert_eq!(
            buscar(&actions, "ai-aider").command,
            "python -m pip install --user aider-chat"
        );

        let model = buscar(&actions, "ai-model-qwen3-8-27b");
        assert_eq!(model.command, "ollama pull qwen3.8:27b");
        assert_eq!(model.check_cmd.as_deref(), Some("ollama-model:qwen3.8:27b"));
        assert_eq!(model.requires_cmd.as_deref(), Some("ollama"));
        assert_eq!(model.subgroup.as_deref(), Some(AI_MODELS_SUBGROUP));
        assert!(model
            .hint
            .as_deref()
            .unwrap_or_default()
            .contains("Necesita ≈ 20 GB"));
        let remove = buscar(&actions, "ai-model-qwen3-8-27b-uninstall");
        assert_eq!(remove.command, "ollama rm qwen3.8:27b");
        assert_eq!(
            remove.requires_cmd.as_deref(),
            Some("ollama-model:qwen3.8:27b")
        );
        assert_eq!(
            actions
                .iter()
                .filter(|action| action.id.starts_with("ai-model-")
                    && !action.id.ends_with("-uninstall"))
                .count(),
            crate::environments::ai::OLLAMA_MODELS.len()
        );
        // Clink no abre pestañas: es un complemento de cmd (sugerencias y
        // colores), con PSReadLine y ble.sh.
        let clink = buscar(&actions, "winget-clink");
        assert_eq!(clink.group, SHELL_ADDONS_GROUP);
        assert_eq!(clink.check_cmd.as_deref(), Some(CLINK_DETECT));
        // gsudo sí abre pestañas (las shells elevadas del selector): es el puente opcional para abrir NSudo sin ser
        // administrador, y explica que es lo mismo que el sudo de Windows.
        let gsudo = buscar(&actions, "winget-gsudo");
        assert_eq!(gsudo.group, SHELLS_GROUP);
        assert!(gsudo.command.contains("gerardog.gsudo"));
        assert!(gsudo.hint.as_deref().unwrap_or_default().contains("NSudo"));
        assert!(gsudo.description.is_some());
        assert!(actions
            .iter()
            .any(|action| action.id == "winget-gsudo-uninstall"));
        assert!(GROUP_ORDER.contains(&AI_GROUP));
        assert_eq!(crate::i18n::group_key_for(AI_GROUP), Some("group.ai"));
        // Las cabeceras de las listas describen la lista, no su primer elemento.
        for action in actions.iter().filter(|action| {
            matches!(
                action.subgroup.as_deref(),
                Some(AI_CLI_SUBGROUP | AI_MODELS_SUBGROUP)
            )
        }) {
            let subgroup_description = action.subgroup_description.as_deref().unwrap_or_default();
            assert_ne!(
                Some(subgroup_description),
                action.description.as_deref(),
                "{}",
                action.id
            );
            assert!(subgroup_description.len() > 30, "{}", action.id);
        }
    }

    #[test]
    fn en_linux_claude_code_y_las_clis_llegan_por_npm_y_ollama_por_la_distribucion() {
        let mut context = contexto("linux");
        context.pkg_manager = Some("pacman".to_string());
        let actions = get_install_actions(&context, &t());
        assert_eq!(
            buscar(&actions, "ai-claude-code").command,
            "npm install --global @anthropic-ai/claude-code"
        );
        assert_eq!(buscar(&actions, "pkg-ollama").group, AI_GROUP);
        assert_eq!(
            buscar(&actions, "ai-model-gpt-oss-20b").command,
            "ollama pull gpt-oss:20b"
        );
        let mut apt = contexto("linux");
        apt.pkg_manager = Some("apt".to_string());
        let sin_paquete = get_install_actions(&apt, &t());
        assert!(
            !sin_paquete.iter().any(|action| action.id == "pkg-ollama"),
            "apt no empaqueta Ollama"
        );
    }

    #[test]
    fn ahk2exe_se_instala_aparte_con_el_script_oficial_de_autohotkey() {
        let actions = windows_ahk2exe_actions();
        let install = buscar(&actions, "ahk2exe-install");
        assert_eq!(install.subgroup.as_deref(), Some("AutoHotkey v2"));
        assert!(install.command.contains("install-ahk2exe.ahk"));
        assert!(install.command.contains("'/Y'"), "no debe preguntar");
        assert!(install.command.contains("Verb = 'RunAs'"));
        assert_eq!(install.check_cmd.as_deref(), Some(AHK2EXE_DETECT));
        assert_eq!(install.requires_cmd.as_deref(), Some(AUTOHOTKEY_DETECT));
        assert!(AHK2EXE_DETECT.contains("Compiler\\Ahk2Exe.exe"));
        let uninstall = buscar(&actions, "ahk2exe-uninstall");
        assert!(uninstall
            .command
            .contains("Join-Path $ahkDir.Dir 'Compiler'"));
        assert_eq!(uninstall.requires_cmd.as_deref(), Some(AHK2EXE_DETECT));
        assert!(buscar(&actions, "ahk2exe-version")
            .command
            .contains("VersionInfo"));
    }

    #[test]
    fn autohotkey_ofrece_instalador_y_deteccion_fuera_del_path() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let install = buscar(&actions, "winget-autohotkey");
        assert_eq!(install.group, LANGUAGES_GROUP);
        assert_eq!(install.check_cmd.as_deref(), Some(AUTOHOTKEY_DETECT));
        assert!(install.command.contains("AutoHotkey.AutoHotkey"));
        assert_eq!(
            buscar(&actions, "winget-autohotkey-version").command,
            AUTOHOTKEY_VERSION
        );
    }

    #[test]
    fn windows_reincorpora_lenguajes_con_fuente_nativa_o_toolchain_real() {
        let actions = get_install_actions(&contexto("windows"), &t());
        for id in [
            "winget-haxe",
            "winget-octave",
            "winget-racket",
            "winget-sbcl",
            "winget-swipl",
            "winget-sqlite",
        ] {
            let action = buscar(&actions, id);
            assert_eq!(action.group, LANGUAGES_GROUP, "{id}");
            assert!(action.check_cmd.is_some(), "{id} sin detección");
            assert!(action.command.contains("winget install --id"), "{id}");
        }
        let ocaml = buscar(&actions, "windows-msys2-ocaml");
        assert!(ocaml.command.contains("MSYS2.MSYS2"));
        assert!(ocaml.command.contains(MSYS2_OCAML_PACKAGE));
        assert_eq!(ocaml.check_cmd.as_deref(), Some(MSYS2_OCAML_DETECT));
        let msys2 = buscar(&actions, "windows-msys2-toolchain");
        assert!(msys2.command.contains("MSYS2.MSYS2"));
        assert!(msys2.command.contains(MSYS2_PACKAGES));
        assert!(msys2.command.contains("$env:ProgramFiles"));
        assert_eq!(msys2.check_cmd.as_deref(), Some(MSYS2_DETECT));
        for id in [
            "windows-msys2-toolchain-update",
            "windows-msys2-toolchain-uninstall",
            "windows-msys2-toolchain-version",
        ] {
            let command = &buscar(&actions, id).command;
            assert!(
                command.contains("$env:LOCALAPPDATA"),
                "{id} no busca la raíz real"
            );
            assert!(
                !command.contains("C:\\msys64\\usr\\bin\\bash.exe"),
                "{id} fija una ruta"
            );
        }
        let ghcup = buscar(&actions, "windows-ghcup");
        assert!(ghcup
            .command
            .contains("www.haskell.org/ghcup/sh/bootstrap-haskell.ps1"));
        // La última fase en esta consola: sin ventana aparte que espere tecla.
        assert!(ghcup.command.contains(" -Interactive -InBash "));
        // Con la carpeta propia, GHCup y Cabal van a `programas\Haskell.GHCup`.
        assert!(ghcup
            .command
            .contains("InstallDir = $wtGhcupRoot; CabalDir ="));
        assert!(ghcup.command.ends_with(" @wtGhcup"));
        assert!(GHCUP_TOOLCHAIN_DETECT.contains("'Haskell.GHCup\\ghcup\\bin\\ghci.exe'"));
        assert_eq!(ghcup.check_cmd.as_deref(), Some(GHCUP_TOOLCHAIN_DETECT));
    }

    #[test]
    fn las_versiones_de_virtualizacion_son_comandos_y_no_sondas_internas() {
        let actions = get_install_actions(&contexto("windows"), &t());
        for id in ["winget-qemu-version", "winget-virtualbox-version"] {
            let command = &buscar(&actions, id).command;
            assert!(!command.starts_with("powershell:"), "{id}: {command}");
            assert!(command.contains("Get-Command"), "{id}: {command}");
        }
    }

    #[test]
    fn las_versiones_de_windows_no_pueden_cerrar_la_powershell_interactiva() {
        let actions = get_install_actions(&contexto("windows"), &t());
        for id in [
            "winget-qemu-version",
            "winget-virtualbox-version",
            "winget-autohotkey-version",
        ] {
            let command = &buscar(&actions, id).command;
            assert!(
                command.contains("throw"),
                "{id} no informa el fallo: {command}"
            );
            assert!(
                !command.contains("exit 1"),
                "{id} podría cerrar la shell: {command}"
            );
        }
    }

    #[test]
    fn instalar_y_actualizar_nunca_se_ofrecen_a_la_vez_para_la_misma_herramienta() {
        let actions = get_install_actions(&contexto("windows"), &t());
        // Instalar se oculta si el comando ya está; actualizar se muestra solo
        // si está. Las dos condiciones son excluyentes sobre el mismo comando.
        assert_eq!(
            buscar(&actions, "winget-go").check_cmd.as_deref(),
            Some("winget:GoLang.Go|go")
        );
        assert_eq!(
            buscar(&actions, "winget-go-update").requires_cmd.as_deref(),
            Some("winget:GoLang.Go|go")
        );
        assert!(buscar(&actions, "winget-go").requires_cmd.is_none());
        assert!(buscar(&actions, "winget-go-update").check_cmd.is_none());
    }

    #[test]
    fn una_aplicacion_de_escritorio_no_se_detecta_y_pregunta_a_winget_por_su_version() {
        let actions = get_install_actions(&contexto("windows"), &t());
        // ImageGlass no deja ejecutable en el PATH: la detección se hace por
        // el inventario de WinGet.
        let instalar = buscar(&actions, "viewer-image");
        assert_eq!(
            instalar.check_cmd.as_deref(),
            Some("winget:DuongDieuPhap.ImageGlass|__package__")
        );
        let version = buscar(&actions, "viewer-image-version");
        assert_eq!(
            version.command,
            "winget list --id DuongDieuPhap.ImageGlass -e --source winget --accept-source-agreements --disable-interactivity"
        );
        assert_eq!(version.verb.as_deref(), Some("Comprobar"));
    }

    #[test]
    fn actualizar_con_winget_adopta_instalaciones_ajenas_y_no_falla_si_esta_al_dia() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let command = &buscar(&actions, "winget-git-update").command;
        assert!(command.contains("winget list --id Git.Git"));
        assert!(command.contains("winget install --id Git.Git"));
        assert!(command.contains("winget upgrade --id Git.Git"));
        assert!(command.contains("no hay actualizaciones disponibles"));
        assert!(command.contains("--source winget"));
        assert!(command.contains("--disable-interactivity"));
    }

    #[test]
    fn desinstalar_winget_desde_admin_reenvia_paquetes_de_usuario_a_shell_no_elevada() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let command = &buscar(&actions, "winget-bun-uninstall").command;
        assert!(command.contains("--scope user"));
        assert!(command.contains("WindowsBuiltInRole]::Administrator"));
        assert!(command.contains("Shell.Application"));
        assert!(command.contains("wsterm-winget-uninstall-"));
        assert!(command.contains("LASTEXITCODE"));
    }

    #[test]
    fn instalar_con_winget_descarga_en_la_carpeta_propia_y_restaura_temp() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let command = &buscar(&actions, "winget-git").command;
        let install = command.find("winget install").unwrap();
        let redirect = command.find("$env:TEMP = $wtDl").unwrap();
        let restore = command.find("$env:TEMP = $wtOldTemp").unwrap();
        assert!(redirect < install && install < restore, "{command}");
        assert!(command.contains("if ($env:WTERMINAL_DOWNLOADS)"));
        // Se restauran también si se interrumpe (Ctrl+C): en un `finally`.
        assert!(
            command.contains("try { winget install --id Git.Git"),
            "{command}"
        );
        assert!(
            command.contains(
                // 21-11: el reintento sin la carpeta propia también va dentro.
                "$wtCode = $LASTEXITCODE } } finally { $env:TEMP = $wtOldTemp; $env:TMP = $wtOldTmp }"
            ),
            "{command}"
        );
    }

    #[test]
    fn instalar_con_winget_acepta_contratos_y_fija_el_origen() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let command = &buscar(&actions, "winget-git").command;
        assert!(command.contains("--accept-source-agreements"));
        assert!(command.contains("--accept-package-agreements"));
        assert!(command.contains("--source winget"));
        assert!(command.contains("--disable-interactivity"));
    }

    #[test]
    fn ruby_deja_el_devkit_listo_al_instalarse() {
        // 29-11: Rails, Jekyll, Puma y Sidekiq fallaban con «make failed: No
        // such file or directory - make»; GnuWin32.Make no servía.
        let actions = get_install_actions(&contexto("windows"), &t());
        let command = &buscar(&actions, "winget-ruby").command;
        assert!(command.contains("RubyInstallerTeam.Ruby.3.3"));
        assert!(command.ends_with(&format!(
            "if ($LASTEXITCODE -eq 0) {{ {RUBY_DEVKIT_SETUP} }}"
        )));
        assert!(!command.contains("GnuWin32"));
        assert!(RUBY_DEVKIT_SETUP.contains("ridk.cmd"));
        assert!(RUBY_DEVKIT_SETUP.contains("install 1 2 3"));
        // Para quien ya tiene Ruby sin el DevKit, una acción propia.
        let devkit = buscar(&actions, "windows-ruby-devkit");
        assert_eq!(devkit.command, RUBY_DEVKIT_SETUP);
        assert_eq!(devkit.check_cmd.as_deref(), Some(RUBY_DEVKIT_DETECT));
        assert_eq!(devkit.requires_cmd.as_deref(), Some("ruby"));
        assert!(RUBY_DEVKIT_DETECT.contains(r"'usr\bin\make.exe'"));
        assert!(RUBY_DEVKIT_DETECT.contains(r"'ucrt64\bin\gcc.exe'"));
        // Va antes que los frameworks de Ruby que lo necesitan.
        let position = |id: &str| actions.iter().position(|action| action.id == id).unwrap();
        assert!(position("windows-ruby-devkit") < position("framework-rails"));
    }

    #[test]
    fn composer_se_instala_en_las_tres_plataformas_antes_que_los_frameworks_de_php() {
        // 29-11: los 14 frameworks de PHP fallaban con «"composer" no se
        // reconoce como un comando interno o externo».
        let windows = get_install_actions(&contexto("windows"), &t());
        let composer = buscar(&windows, "windows-composer");
        assert_eq!(composer.command, COMPOSER_INSTALL);
        assert_eq!(composer.check_cmd.as_deref(), Some("composer"));
        assert_eq!(composer.requires_cmd.as_deref(), Some("php"));
        for needle in [
            "https://getcomposer.org/installer",
            "https://composer.github.io/installer.sig",
            "SHA384",
            "composer.bat",
            "vendor\\bin",
            "WTERMINAL_PROGRAMS",
        ] {
            assert!(COMPOSER_INSTALL.contains(needle), "falta {needle}");
        }
        // 29-11: la firma llegaba como bytes y, sin parar en el primer error,
        // se saltaba la comprobación y seguía hasta un composer.bat sin phar.
        for script in [COMPOSER_INSTALL, RACKET_OFFICIAL_INSTALL] {
            assert!(script.starts_with("& { $ErrorActionPreference = 'Stop';"));
            assert!(script.ends_with(" }"));
        }
        assert!(COMPOSER_INSTALL.contains("-is [byte[]]"));
        assert_eq!(
            buscar(&windows, "windows-composer-update").command,
            "composer self-update"
        );
        let position = |id: &str| windows.iter().position(|action| action.id == id).unwrap();
        assert!(position("windows-composer") < position("framework-laravel"));
        // 29-11: Pest chocaba con el PHPUnit ya instalado en el proyecto global.
        let pest = buscar(&windows, "framework-pest");
        // 29-11: y se quedaba esperando «Do you trust "pestphp/pest-plugin"…».
        let allow =
            "composer global config --no-plugins allow-plugins.pestphp/pest-plugin true && ";
        assert_eq!(
            pest.command,
            format!("{allow}composer global require pestphp/pest phpunit/phpunit --with-all-dependencies")
        );
        assert_eq!(
            pest.check_cmd.as_deref(),
            Some("ecosystem:composer|composer|pestphp/pest")
        );
        assert_eq!(
            buscar(&windows, "framework-pest-update").command,
            format!("{allow}composer global update pestphp/pest phpunit/phpunit --with-all-dependencies")
        );
        // Los demás no llevan permisos de plugins.
        assert_eq!(
            buscar(&windows, "framework-laravel").command,
            "composer global require laravel/installer --with-all-dependencies"
        );
        let linux = get_install_actions(&contexto("linux"), &t());
        assert!(buscar(&linux, "pkg-composer").command.contains("composer"));
        let mac = get_install_actions(&contexto("macos"), &t());
        assert!(buscar(&mac, "brew-composer").command.contains("composer"));
    }

    #[test]
    fn sin_virtualizacion_no_se_piden_caracteristicas_que_windows_desharia() {
        // 29-11: sin virtualización anidada, la plataforma de VM fallaba al
        // arrancar (0x800f0922) y Windows deshacía también WSL1.
        let actions = get_install_actions(&contexto("windows"), &t());
        for id in [
            "windows-hyperv-enable",
            "windows-vmp-enable",
            "windows-sandbox-enable",
        ] {
            let command = &buscar(&actions, id).command;
            assert!(command.starts_with(VIRTUALIZATION_CHECK), "{id}");
            assert!(
                command.contains("if (-not $wtVirt) { throw 'Este equipo no expone virtualización"),
                "{id}"
            );
        }
        assert!(VIRTUALIZATION_CHECK.contains("Win32_DeviceGuard"));
        assert!(VIRTUALIZATION_CHECK.contains("WTERMINAL_FORCE_VIRTUALIZATION"));
        assert!(!VIRTUALIZATION_CHECK.contains("HypervisorPresent"));
        // Activar WSL: la plataforma completa o, sin virtualización, solo WSL1.
        let wsl = wsl_platform_install_command();
        assert!(wsl.contains("if ($wtVirt) { wsl.exe --install --no-distribution }"));
        assert!(wsl.contains("/featurename:Microsoft-Windows-Subsystem-Linux"));
        assert!(!wsl.contains("VirtualMachinePlatform"));
        assert!(windows_command_needs_admin(&wsl));
        // Una distro: como WSL1 sin virtualización, y sin pedir administrador.
        let distro = wsl_distro_install_command("Ubuntu");
        assert!(distro.contains("wsl.exe --install -d 'Ubuntu' }"));
        assert!(distro.contains("wsl.exe --install -d 'Ubuntu' --version 1"));
        assert!(!windows_command_needs_admin(&distro));
    }

    #[cfg(windows)]
    #[test]
    fn las_ordenes_de_virtualizacion_son_powershell_valido() {
        for script in [
            wsl_platform_install_command(),
            wsl_distro_install_command("Ubuntu"),
            format!(
                "{} exit 0",
                require_virtualization("VirtualMachinePlatform")
            ),
        ] {
            let output = std::process::Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    &format!("$null = [ScriptBlock]::Create(@'\n{script}\n'@); 'ok'"),
                ])
                .output()
                .unwrap();
            assert!(
                String::from_utf8_lossy(&output.stdout).contains("ok"),
                "{script}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }

    /// En esta VM (virtualización anidada activada el 29-11) la comprobación
    /// tiene que dar que sí: si diera que no, bloquearía WSL2 sin motivo.
    #[cfg(windows)]
    #[test]
    #[ignore = "depende de la virtualización del equipo; se pasa a mano"]
    fn la_comprobacion_de_virtualizacion_ve_la_de_este_equipo() {
        let output = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &format!("{VIRTUALIZATION_CHECK} $wtVirt"),
            ])
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "True");
    }

    #[cfg(windows)]
    #[test]
    fn composer_y_el_devkit_de_ruby_son_powershell_valido() {
        for script in [
            COMPOSER_INSTALL,
            RUBY_DEVKIT_SETUP,
            RUBY_DEVKIT_DETECT.strip_prefix("powershell:").unwrap(),
        ] {
            let output = std::process::Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    &format!("$null = [ScriptBlock]::Create(@'\n{script}\n'@); 'ok'"),
                ])
                .output()
                .unwrap();
            assert!(
                String::from_utf8_lossy(&output.stdout).contains("ok"),
                "{script}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }

    #[test]
    fn php_usa_la_rama_estable_cuyo_manifiesto_apunta_al_archivo_vigente() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let command = &buscar(&actions, "winget-php").command;

        assert!(command.contains("--id PHP.PHP.8.5 "));
        assert!(!command.contains("PHP.PHP.8.3"));
    }

    #[test]
    fn los_editores_de_codigo_se_muestran_en_un_subgrupo_comun() {
        let actions = get_install_actions(&contexto("windows"), &t());
        assert_eq!(
            buscar(&actions, "viewer-code").check_cmd.as_deref(),
            Some("winget:Microsoft.VisualStudioCode|code")
        );
        assert_eq!(
            buscar(&actions, "viewer-code").subgroup.as_deref(),
            Some("Editores de código")
        );
        assert!(actions.iter().any(|a| a.id == "editor-vscodium-win"
            && a.subgroup.as_deref() == Some("Editores de código")));
        for id in ["editor-visualstudio-win", "editor-jetbrains-toolbox-win"] {
            assert!(
                actions
                    .iter()
                    .any(|a| a.id == id && a.subgroup.as_deref() == Some("Editores de código")),
                "falta {id} en el submenú de IDE"
            );
        }
        for (id, package, command) in [
            ("editor-vscodium-win", "VSCodium.VSCodium", "codium"),
            ("editor-zed-win", "ZedIndustries.Zed", "zed"),
            ("editor-notepadpp-win", "Notepad++.Notepad++", "notepad++"),
            ("editor-sublime-win", "SublimeHQ.SublimeText.4", "subl"),
            ("editor-cursor-win", "Anysphere.Cursor", "cursor"),
            (
                "editor-visualstudio-win",
                "Microsoft.VisualStudio.2022.Community",
                "devenv",
            ),
            (
                "editor-jetbrains-toolbox-win",
                "JetBrains.Toolbox",
                "jetbrains-toolbox",
            ),
        ] {
            assert_eq!(
                buscar(&actions, id).check_cmd.as_deref(),
                Some(format!("winget:{package}|{command}").as_str()),
                "{id} debe detectar la instalación de escritorio por WinGet y PATH",
            );
        }
    }

    #[test]
    fn linux_incluye_code_oss_como_visor_de_codigo() {
        let actions = get_install_actions(&contexto("linux"), &t());
        let code_oss = buscar(&actions, "viewer-code-oss");
        assert_eq!(code_oss.check_cmd.as_deref(), Some("code"));
        assert_eq!(code_oss.subgroup.as_deref(), Some("Editores de código"));
        assert_eq!(code_oss.command, "sudo apt install -y code-oss");

        let arch = get_install_actions(
            &InstallContext {
                pkg_manager: Some("pacman".to_string()),
                ..contexto("linux")
            },
            &t(),
        );
        assert_eq!(
            buscar(&arch, "viewer-code-oss").command,
            "sudo pacman -S --noconfirm code"
        );

        for platform in ["windows", "macos"] {
            let actions = get_install_actions(&contexto(platform), &t());
            assert!(
                !actions.iter().any(|action| action.id == "viewer-code-oss"),
                "Code - OSS no debe aparecer en {platform}"
            );
        }
    }

    #[test]
    fn linux_expone_la_compatibilidad_windows_por_programa_y_descripcion() {
        let actions = get_install_actions(&contexto("linux"), &t());
        let expected = [
            ("compat-bottles", COMPAT_BOTTLES),
            ("compat-crossover-download", COMPAT_CROSSOVER),
            ("compat-steam", COMPAT_STEAM),
            ("compat-protonup", COMPAT_PROTONUP),
            ("compat-lutris", COMPAT_LUTRIS),
            ("compat-qemu", COMPAT_QEMU),
            ("compat-libvirt", COMPAT_LIBVIRT),
            ("compat-virt-manager", COMPAT_VIRT_MANAGER),
            ("compat-gnome-boxes", COMPAT_GNOME_BOXES),
            ("compat-winetricks", COMPAT_WINETRICKS),
            ("compat-dxvk", COMPAT_DXVK),
            ("compat-vkd3d", COMPAT_VKD3D),
            ("compat-cabextract", COMPAT_CABEXTRACT),
            ("compat-msitools", COMPAT_MSITOOLS),
            ("compat-mingw", COMPAT_MINGW),
        ];
        for (id, category) in expected {
            let action = buscar(&actions, id);
            assert_eq!(
                action.group, WINDOWS_COMPAT_GROUP,
                "{id} fuera de compatibilidad"
            );
            assert_eq!(
                action.subgroup.as_deref(),
                Some(category),
                "{id} en categoría incorrecta"
            );
            assert_eq!(
                action.subgroup_description.as_deref(),
                Some(compatibility_description(category)),
                "{id} sin descripción coherente"
            );
        }
        assert_eq!(
            buscar(&actions, "compat-bottles-open").verb.as_deref(),
            Some("Abrir")
        );
    }

    #[test]
    fn arch_no_intenta_instalar_bottles_con_un_paquete_que_no_existe() {
        let actions = get_install_actions(
            &InstallContext {
                platform: "linux".to_string(),
                pkg_manager: Some("pacman".to_string()),
                has_flatpak: false,
                ..contexto("linux")
            },
            &t(),
        );
        let install = buscar(&actions, "compat-bottles");
        assert!(install.command.contains("pacman -S --noconfirm flatpak"));
        assert!(install.command.contains(BOTTLES_FLATPAK_ID));
        assert!(!install.command.ends_with(" bottles"));
        assert_eq!(
            install.check_cmd.as_deref(),
            Some("flatpak:com.usebottles.bottles")
        );
        assert_eq!(
            buscar(&actions, "compat-bottles-open").command,
            "flatpak run com.usebottles.bottles"
        );
        assert_eq!(
            buscar(&actions, "compat-bottles-open")
                .requires_cmd
                .as_deref(),
            Some("flatpak:com.usebottles.bottles")
        );
    }

    #[test]
    fn bottles_con_flatpak_no_repite_la_instalacion_del_gestor() {
        let actions = get_install_actions(
            &InstallContext {
                platform: "linux".to_string(),
                pkg_manager: Some("pacman".to_string()),
                has_flatpak: true,
                ..contexto("linux")
            },
            &t(),
        );
        let install = buscar(&actions, "compat-bottles");
        assert!(!install.command.contains("pacman"));
        assert!(install.command.starts_with("flatpak remote-add"));
    }

    #[test]
    fn descargar_crossover_no_se_presenta_como_instalacion_completada() {
        let actions = get_install_actions(&contexto("linux"), &t());
        let download = buscar(&actions, "compat-crossover-download");
        assert!(download.command.contains("xdg-open"));
        assert_eq!(download.check_cmd.as_deref(), Some(CROSSOVER_INSTALLED));
        assert_eq!(
            download.done.as_deref(),
            Some("Descarga abierta; CrossOver todavía no está instalado.")
        );
        assert_eq!(download.verb.as_deref(), Some("Abrir"));
        let check = buscar(&actions, "compat-crossover-check");
        assert!(check.command.contains("$HOME/cxoffice/bin"));
        assert_eq!(check.requires_cmd, None);
        assert!(check.done.is_some());
        assert_eq!(
            buscar(&actions, "compat-crossover-open")
                .requires_cmd
                .as_deref(),
            Some(CROSSOVER_INSTALLED)
        );
        assert_eq!(
            buscar(&actions, "compat-crossover-update")
                .requires_cmd
                .as_deref(),
            Some(CROSSOVER_INSTALLED)
        );
        assert!(buscar(&actions, "compat-crossover-uninstall")
            .command
            .contains("cxuninstall"));
    }

    #[test]
    fn vkd3d_sondea_el_compilador_que_instala_el_paquete() {
        let actions = get_install_actions(&contexto("linux"), &t());
        let vkd3d = buscar(&actions, "compat-vkd3d");
        assert_eq!(vkd3d.check_cmd.as_deref(), Some("vkd3d-compiler"));
        assert_eq!(
            buscar(&actions, "compat-vkd3d-version").command,
            "vkd3d-compiler --version"
        );
    }

    #[test]
    fn los_programas_y_acciones_de_compatibilidad_se_traducen() {
        let actions = get_install_actions(&contexto("linux"), &t());
        let bottles = buscar(&actions, "compat-bottles-open").translated("en");
        assert_eq!(bottles.subgroup.as_deref(), Some("Bottles"));
        assert_eq!(
            bottles.subgroup_description.as_deref(),
            Some("Manages Wine prefixes, runners and dependencies per app.")
        );
        assert_eq!(bottles.verb.as_deref(), Some("Open"));
        assert_eq!(bottles.label, "Open Bottles");
    }

    #[test]
    fn la_compatibilidad_windows_de_linux_no_se_mezcla_con_windows_nativo() {
        let actions = get_install_actions(&contexto("windows"), &t());
        for id in [
            "compat-bottles",
            "compat-steam",
            "compat-qemu",
            "compat-winetricks",
            "compat-mingw",
        ] {
            assert!(
                !actions.iter().any(|action| action.id == id),
                "{id} no debe aparecer en Windows nativo"
            );
        }
    }

    #[test]
    fn la_virtualizacion_nativa_de_windows_no_se_presenta_como_compatibilidad() {
        let actions = get_install_actions(&contexto("windows"), &t());
        for id in [
            "winget-qemu",
            "winget-virtualbox",
            "windows-hyperv-enable",
            "windows-vmp-enable",
        ] {
            assert_eq!(buscar(&actions, id).group, VIRTUALIZATION_GROUP, "{id}");
            assert_eq!(
                buscar(&actions, id).translated("es").group_key,
                Some("group.virt".to_string()),
                "{id} sin traducción de virtualización"
            );
        }
        assert!(!actions
            .iter()
            .any(|action| action.group == WINDOWS_COMPAT_GROUP));
    }

    /// Los siete «Quita el editor con WinGet…» seguidos: lo que se repite en una
    /// tarjeta sobra. Cada distribución por instalar es un programa distinto.
    #[test]
    fn ninguna_ayuda_se_repite_en_la_misma_tarjeta() {
        for platform in ["windows", "linux", "macos"] {
            let mut seen = std::collections::BTreeMap::new();
            for action in get_install_actions(&contexto(platform), &t()) {
                // Instalarlo y lo que pide tenerlo no salen a la vez.
                let install = crate::commands_install::is_install_action(&action);
                let (Some(card), Some(hint)) = (action.subgroup, action.hint) else {
                    continue;
                };
                if action.id.starts_with("wsl-distro-") {
                    continue;
                }
                let place = (action.group, card, action.subgroup_item, install, hint);
                if let Some(other) = seen.insert(place.clone(), action.id.clone()) {
                    panic!(
                        "{platform}: {other} y {} dicen lo mismo en {place:?}",
                        action.id
                    );
                }
            }
        }
    }

    /// «Editores de código» se explicaba con lo que es Visual Studio Code.
    #[test]
    fn un_apartado_no_se_explica_con_uno_de_sus_programas() {
        for platform in ["windows", "linux", "macos"] {
            for action in get_install_actions(&contexto(platform), &t()) {
                if action.subgroup_item.is_some() && action.description.is_some() {
                    assert_ne!(
                        action.subgroup_description, action.description,
                        "{platform}: {}",
                        action.id
                    );
                }
            }
        }
    }

    #[test]
    fn cada_editor_conserva_su_nombre_dentro_del_submenu() {
        for platform in ["linux", "windows"] {
            let actions = get_install_actions(&contexto(platform), &t());
            let editors: Vec<&InstallAction> = actions
                .iter()
                .filter(|action| action.subgroup.as_deref() == Some(CODE_EDITORS_SUBGROUP))
                .collect();
            assert!(!editors.is_empty(), "{platform}: no hay editores");
            // Instalar es la que lleva el nombre con «(código y texto)»;
            // actualizar y desinstalar lo nombran tras el verbo.
            for editor in editors.into_iter().filter(|editor| {
                !matches!(editor.verb.as_deref(), Some("Actualizar" | "Desinstalar"))
            }) {
                let short = editor.short_label.as_deref().unwrap_or_default();
                assert_ne!(short, "Instalar con pacman", "{platform}: {}", editor.id);
                assert_ne!(short, "Instalar con winget", "{platform}: {}", editor.id);
                assert!(
                    short.contains("código") || short.contains("descarga oficial"),
                    "{platform}: el editor {} perdió su nombre: {short}",
                    editor.id
                );
            }
        }
    }

    #[test]
    fn las_cuatro_acciones_de_una_herramienta_comparten_plegable() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let subgrupos: Vec<Option<&str>> = ["", "-update", "-uninstall", "-version"]
            .iter()
            .map(|sufijo| {
                buscar(&actions, &format!("winget-python{sufijo}"))
                    .subgroup
                    .as_deref()
            })
            .collect();
        assert!(subgrupos.iter().all(|s| *s == Some("Python")));
    }

    #[test]
    fn windows_ofrece_virtualizacion_nativa_y_no_confunde_wsl_con_linux() {
        let actions = get_install_actions(&contexto("windows"), &t());
        for id in [
            "windows-hyperv-enable",
            "windows-vmp-enable",
            "windows-sandbox-enable",
            "winget-qemu",
            "winget-virtualbox",
        ] {
            assert!(actions.iter().any(|action| action.id == id), "falta {id}");
        }
        assert!(!actions
            .iter()
            .any(|action| action.id.starts_with("vmware-")));
        assert!(!actions.iter().any(|action| {
            action
                .subgroup
                .as_deref()
                .is_some_and(|subgroup| subgroup.to_ascii_lowercase().contains("vmware"))
        }));
        assert!(!actions
            .iter()
            .any(|action| action.id == "compat-virt-manager"));
        assert!(!actions.iter().any(|action| action.id == "compat-libvirt"));
        assert!(actions
            .iter()
            .find(|action| action.id == "windows-hyperv-enable")
            .and_then(|action| action.check_cmd.as_deref())
            .is_some_and(|check| check.starts_with("powershell:")));
    }

    #[test]
    fn las_sondas_de_programas_movibles_miran_tambien_su_carpeta_registrada() {
        // AutoHotkey, Clink, QEMU, VirtualBox y MSYS2 instalados con
        // `winget --location` (o en otra carpeta) no están en Program Files
        // ni en el PATH: la sonda y la orden de versión leen la carpeta que el
        // instalador dejó en las claves de desinstalación.
        for (name, script) in [
            ("AutoHotkey", AUTOHOTKEY_DETECT),
            ("AutoHotkey (versión)", AUTOHOTKEY_VERSION),
            ("Clink", CLINK_DETECT),
            ("Clink (versión)", CLINK_VERSION),
            ("MSYS2", MSYS2_DETECT),
            ("OCaml de MSYS2", MSYS2_OCAML_DETECT),
            ("QEMU (versión)", QEMU_VERSION),
            ("VirtualBox (versión)", VIRTUALBOX_VERSION),
        ] {
            assert!(
                script.contains("CurrentVersion\\Uninstall\\*")
                    && script.contains("$global:wtUninstallEntries"),
                "{name}: {script}"
            );
        }
        let actions = get_install_actions(&contexto("windows"), &t());
        for id in [
            "winget-qemu",
            "winget-virtualbox",
            "windows-msys2-toolchain-update",
        ] {
            let action = buscar(&actions, id);
            let text = format!(
                "{} {:?} {:?}",
                action.command, action.check_cmd, action.requires_cmd
            );
            assert!(text.contains("$global:wtUninstallEntries"), "{id}: {text}");
        }
        // Tras instalar MSYS2 con WinGet la lista de raíces se vuelve a leer:
        // se vacía la caché del registro, que si no seguía siendo la de antes
        // de instalar (28-11). Y se busca también en la carpeta propia.
        for id in ["windows-msys2-toolchain", "windows-msys2-ocaml"] {
            let install = buscar(&actions, id).command.clone();
            assert_eq!(
                install.matches("$global:wtUninstallEntries =").count(),
                3,
                "{id}: {install}"
            );
            assert!(
                install.contains("$global:wtUninstallEntries = $null; $roots"),
                "{id}: {install}"
            );
            assert!(install.contains("'MSYS2.MSYS2' })"), "{id}: {install}");
            // El núcleo de MSYS2 se actualiza aparte: si cierra esta bash,
            // la segunda pasada termina la instalación.
            assert!(install.contains(MSYS2_CORE_UPDATE), "{id}: {install}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn las_carpetas_registradas_se_leen_sin_errores_en_windows_powershell() {
        let script = concat!(
            "$ErrorActionPreference = 'Stop'; $dirs = ",
            registered_install_dirs!("*"),
            "; $again = ",
            registered_install_dirs!("*"),
            "; if ($dirs.Count -eq $again.Count) { 'ok' } else { 'distinto' }"
        );
        let output = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output()
            .expect("powershell");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && stdout.trim() == "ok",
            "{stdout} {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn todas_las_sondas_de_powershell_del_catalogo_van_en_el_proceso_unico() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let scripts: Vec<&str> = actions
            .iter()
            .flat_map(|action| [action.check_cmd.as_deref(), action.requires_cmd.as_deref()])
            .flatten()
            .filter_map(|command| command.strip_prefix("powershell:"))
            .collect();
        assert!(scripts.len() >= 5, "{scripts:?}");
        for script in scripts {
            assert!(
                crate::packages::commands::powershell_batchable(script),
                "una sonda nueva debe poder ir en el proceso único (exit 0/1 de primer nivel): {script}"
            );
        }
    }

    #[test]
    fn las_sondas_de_virtualizacion_no_dependen_de_un_exe_en_path() {
        let actions = get_install_actions(&contexto("windows"), &t());
        for id in ["winget-qemu", "winget-virtualbox"] {
            let action = buscar(&actions, id);
            assert!(
                action
                    .check_cmd
                    .as_deref()
                    .is_some_and(|check| check.starts_with("powershell:")),
                "{id} debe comprobar rutas instaladas fuera de PATH"
            );
        }
        assert!(buscar(&actions, "winget-qemu-version")
            .command
            .contains("ProgramFiles"));
        assert!(buscar(&actions, "winget-virtualbox-version")
            .command
            .contains("ProgramFiles"));
    }

    #[test]
    fn las_sondas_de_caracteristicas_windows_convierten_false_en_fallo() {
        let actions = get_install_actions(&contexto("windows"), &t());
        for id in [
            "windows-hyperv-enable",
            "windows-vmp-enable",
            "windows-sandbox-enable",
        ] {
            let check = buscar(&actions, id)
                .check_cmd
                .as_deref()
                .expect("la característica debe tener sonda");
            assert!(
                check.contains("exit 0") && check.contains("exit 1"),
                "{id}: {check}"
            );
            assert!(
                check.contains("EnablePending"),
                "{id}: la sonda debe aceptar una activación pendiente de reinicio: {check}"
            );
        }
    }

    #[test]
    fn las_caracteristicas_windows_se_detectan_sin_elevar() {
        let actions = get_install_actions(&contexto("windows"), &t());
        for id in [
            "windows-hyperv-enable",
            "windows-vmp-enable",
            "windows-sandbox-enable",
        ] {
            let check = buscar(&actions, id).check_cmd.clone().unwrap();
            let script = check.strip_prefix("powershell:").unwrap();
            assert!(script.contains("Win32_OptionalFeature"), "{id}");
            assert!(
                crate::packages::commands::powershell_batchable(script),
                "{id}"
            );
        }
    }

    #[test]
    fn las_caracteristicas_windows_se_elevan_y_dan_un_error_claro_si_no_existen() {
        let actions = get_install_actions(&contexto("windows"), &t());
        for (id, feature) in [
            ("windows-hyperv-enable", "Microsoft-Hyper-V-All"),
            ("windows-vmp-enable", "VirtualMachinePlatform"),
            ("windows-sandbox-enable", "Containers-DisposableClientVM"),
        ] {
            let action = buscar(&actions, id);
            assert!(
                action
                    .command
                    .contains("Start-Process -FilePath powershell.exe -Verb RunAs")
                    && action.command.contains("-Wait -PassThru")
                    && action.command.contains(feature)
                    && action.command.contains("-EncodedCommand")
                    && action.command.contains("Text.Encoding]::Unicode.GetBytes")
                    && action.command.contains("-WindowStyle Hidden")
                    && action
                        .command
                        .contains("no está disponible en esta edición")
                    && action.command.contains("throw 'La característica")
                    && action.command.contains("throw ('La activación")
                    && action.command.contains("throw ('No se pudo solicitar")
                    && action.command.contains("EnablePending")
                    // Los `exit` quedan únicamente dentro del script
                    // codificado que ejecuta el proceso elevado. La shell
                    // interactiva nunca debe cerrarse al terminar la acción.
                    && !action.command.contains("; Write-Error")
                    && !action.command.contains("; exit 1 }}")
                    && !action.command.contains("; exit 0 }}")
                    && !action.command.contains('"')
                    && !action.command.contains("exit $elevated.ExitCode"),
                "{id} no prepara una elevación segura para {feature}: {}",
                action.command
            );
        }
        let sandbox = buscar(&actions, "windows-sandbox-enable");
        let hint = sandbox.hint.as_deref().unwrap_or_default();
        assert!(hint.contains("IoT Enterprise"));
        assert!(hint.contains("BIOS/UEFI"));
        assert!(hint.contains("reinicio"));
    }

    #[cfg(windows)]
    #[test]
    fn instalar_con_winget_usa_la_carpeta_de_programas_solo_si_existe_la_variable() {
        let command = winget_install_command("Git.Git");
        assert!(command.contains("winget install --id Git.Git -e --source winget"));
        assert!(command.contains("Join-Path $env:WTERMINAL_PROGRAMS 'Git.Git'"));
        assert!(command.contains("@wtLocation"));
        assert!(!command.contains("__PKG__") && !command.contains("__FLAGS__"));
        // Mover a la carpeta propia es opcional y pide permiso: nunca sin preguntar.
        assert!(command.contains("Read-Host") && command.contains("-Verb RunAs"));
        // El código de salida de winget no se pierde con la comprobación final.
        assert!(command.ends_with("$global:LASTEXITCODE = $wtCode"));
    }

    #[test]
    fn kotlin_se_instala_de_jetbrains_con_su_suma_y_no_de_chocolatey() {
        let actions = get_install_actions(&contexto("windows"), &t());
        assert!(
            !actions.iter().any(|a| a.id == "choco-kotlin"),
            "Chocolatey trae kotlinc 1.5.20"
        );
        let install = buscar(&actions, "kotlin-install");
        assert_eq!(install.group, LANGUAGES_GROUP);
        assert_eq!(install.subgroup.as_deref(), Some("Kotlin"));
        assert_eq!(install.check_cmd.as_deref(), Some("kotlinc"));
        assert!(install
            .command
            .contains("https://api.github.com/repos/JetBrains/kotlin/releases/latest"));
        assert!(install.command.contains("Get-FileHash -Algorithm SHA256"));
        assert!(install.command.contains("($asset.name + '.sha256')"));
        // La suma se comprueba antes de descomprimir nada.
        assert!(
            install.command.find("Get-FileHash").unwrap()
                < install.command.find("Expand-Archive").unwrap()
        );
        assert!(install
            .command
            .contains("if ($env:WTERMINAL_PROGRAMS) { $env:WTERMINAL_PROGRAMS }"));
        assert!(install.command.contains("'kotlinc\\bin'"));
        for id in ["kotlin-update", "kotlin-version", "kotlin-uninstall"] {
            assert_eq!(
                buscar(&actions, id).requires_cmd.as_deref(),
                Some("kotlinc"),
                "{id}"
            );
        }
        assert!(buscar(&actions, "kotlin-uninstall")
            .command
            .contains("-ne $bin"));
        assert!(action_description("kotlin-install").is_some());
    }

    #[test]
    fn chocolatey_tambien_respeta_la_carpeta_de_programas() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let maven = buscar(&actions, "choco-maven");
        assert!(maven.command.contains("install maven -y --no-progress"));
        // `--install-directory` solo existe en las ediciones de pago: la libre
        // rechaza la orden entera (comprobado en la VM).
        assert!(!maven.command.contains("--install-directory"));
        assert!(maven
            .command
            .contains("Join-Path $env:WTERMINAL_PROGRAMS 'chocolatey'"));
        assert!(maven.command.contains("$env:ChocolateyToolsLocation"));
        // Y queda guardada para el usuario si no la tenía: los guiones de los
        // paquetes la leen del registro (06-12, «Desinstalar Nim»).
        assert!(maven.command.contains(
            "[Environment]::SetEnvironmentVariable('ChocolateyToolsLocation', $env:ChocolateyToolsLocation, 'User')"
        ));
        for suffix in ["-update", "-uninstall"] {
            let action = buscar(&actions, &format!("choco-maven{suffix}"));
            assert!(action
                .command
                .contains("'ChocolateyToolsLocation', $env:ChocolateyToolsLocation, 'User'"));
        }
        // Si su instalador acaba en Program Files, se ofrece moverlo igual.
        assert!(maven
            .command
            .contains("Join-Path $env:WTERMINAL_PROGRAMS 'maven'"));
        let postgres = buscar(&actions, "winget-postgresql");
        assert!(postgres
            .command
            .contains("install postgresql -y --no-progress"));
        assert!(!postgres.command.contains("--install-directory"));
        // Elixir de Chocolatey no entra en el PATH por sí solo.
        let elixir = buscar(&actions, "choco-elixir");
        assert!(elixir.command.contains("lib\\elixir\\tools\\bin"));
        assert!(elixir.command.contains("SetEnvironmentVariable('Path'"));
        // Con Chocolatey ya instalado, su carpeta sale de choco.exe (28-11).
        assert!(elixir
            .command
            .contains("if ($choco -and -not $env:ChocolateyInstall)"));
        // Instalar, actualizar y desinstalar con Chocolatey piden
        // administrador; ver la versión no (28-11).
        for suffix in ["", "-update", "-uninstall"] {
            let id = format!("choco-maven{suffix}");
            assert!(buscar(&actions, &id).admin, "{id}");
        }
        assert!(!buscar(&actions, "choco-maven-version").admin);
        // El plan B de WinGet por Chocolatey no eleva toda la instalación.
        assert!(!buscar(&actions, "winget-racket").admin);
    }

    /// 05-12: con el OpenSSH de WinGet en el PATH, «Desinstalar cliente SSH»
    /// se ofrecía aunque la capacidad de Windows no estuviera instalada: daba
    /// ✔ y ssh seguía ahí. Instalar y ver la versión siguen aceptando
    /// cualquier `ssh`; desinstalar solo sale con la capacidad presente.
    #[test]
    fn desinstalar_ssh_solo_se_ofrece_con_la_capacidad_de_windows() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let install = buscar(&actions, "winget-ssh");
        assert_eq!(
            install.check_cmd.as_deref(),
            Some("windowscapability:OpenSSH.Client~~~~0.0.1.0|ssh")
        );
        let version = buscar(&actions, "ssh-check");
        assert_eq!(version.requires_cmd, install.check_cmd);
        let uninstall = buscar(&actions, "winget-ssh-uninstall");
        assert_eq!(
            uninstall.requires_cmd.as_deref(),
            Some("windowscapability:OpenSSH.Client~~~~0.0.1.0")
        );
        assert!(uninstall.command.contains("Remove-WindowsCapability"));
        assert!(install.admin && uninstall.admin);
    }

    #[test]
    fn php_de_winget_queda_con_php_ini_y_las_extensiones_que_pide_composer() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let php = buscar(&actions, "winget-php");
        assert!(php.command.contains("--id PHP.PHP.8.5 "));
        for ext in ["intl", "mbstring", "openssl", "zip", "curl"] {
            assert!(php.command.contains(&format!("'{ext}'")), "{ext}");
        }
        // Un php.ini que ya exista no se toca.
        assert!(php.command.contains("if (-not (Test-Path $wtIni))"));
    }

    #[cfg(windows)]
    #[test]
    fn instalar_con_winget_tiene_sintaxis_powershell_valida_en_todo_el_catalogo() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let parser = r#"
$source = [Environment]::GetEnvironmentVariable('LTERMINAL_WINGET_SYNTAX_SOURCE')
$tokens = $null; $errors = $null
[System.Management.Automation.Language.Parser]::ParseInput($source, [ref]$tokens, [ref]$errors) | Out-Null
if ($errors.Count -gt 0) { $errors | ForEach-Object { [Console]::Error.WriteLine($_.Message) }; exit 1 }
exit 0
"#;
        let commands: Vec<&InstallAction> = actions
            .iter()
            .filter(|action| action.command.contains("winget install --id"))
            .collect();
        assert!(commands.len() > 40, "{}", commands.len());
        for action in commands {
            let output = std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command", parser])
                .env("LTERMINAL_WINGET_SYNTAX_SOURCE", &action.command)
                .output()
                .expect("Windows PowerShell");
            assert!(
                output.status.success(),
                "{}: {}",
                action.id,
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }

    /// Con un `winget` simulado: con la variable instala en `<carpeta>\<id>` y
    /// no pregunta nada; sin ella, la orden es la de siempre (sin --location).
    #[cfg(windows)]
    #[test]
    fn instalar_con_winget_va_a_la_carpeta_de_programas_con_un_winget_simulado() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(
            bin.join("winget.cmd"),
            "@echo off\r\necho %*>\"%~dp0args.txt\"\r\n:loop\r\nif \"%~1\"==\"\" goto end\r\nif \"%~1\"==\"--location\" (mkdir \"%~2\" & echo x>\"%~2\\app.exe\")\r\nshift\r\ngoto loop\r\n:end\r\nexit /b 0\r\n",
        )
        .unwrap();
        let programs = dir.path().join("programas");
        let path = format!(
            "{};{}",
            bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let run = |with_programs: bool| {
            let mut command = std::process::Command::new("powershell.exe");
            command
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    &format!("{}; exit $LASTEXITCODE", winget_install_command("Git.Git")),
                ])
                .env("PATH", &path);
            if with_programs {
                command.env("WTERMINAL_PROGRAMS", &programs);
            } else {
                command.env_remove("WTERMINAL_PROGRAMS");
            }
            let output = command.output().expect("Windows PowerShell");
            let args = std::fs::read_to_string(bin.join("args.txt")).unwrap_or_default();
            (output, args)
        };
        let (output, args) = run(true);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(args.contains("--location"), "{args}");
        assert!(programs.join("Git.Git").join("app.exe").is_file());
        assert!(!String::from_utf8_lossy(&output.stdout).contains("no respetó"));
        let (output, args) = run(false);
        assert!(output.status.success());
        assert!(!args.contains("--location"), "{args}");
    }

    /// 07-12: «Actualizar todo con winget» acababa en error porque el MSIX de
    /// ChatGPT pide administrador (0x80073D28) y WinGet no se eleva solo. Con
    /// un winget y un gsudo simulados: solo lo que pide administrador se
    /// reintenta elevado, y el ✔ llega solo si nada intentado quedó pendiente.
    #[cfg(windows)]
    #[test]
    fn actualizar_todo_reintenta_elevado_solo_lo_que_pide_administrador() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(
            bin.join("winget.cmd"),
            [
                "@echo off",
                "echo %*>>\"%~dp0calls.txt\"",
                "if \"%1\"==\"upgrade\" if \"%2\"==\"--all\" goto all",
                "if \"%1\"==\"upgrade\" if \"%2\"==\"--id\" goto one",
                "if \"%1\"==\"list\" goto list",
                "if \"%1\"==\"upgrade\" goto table",
                "exit /b 0",
                ":table",
                "echo Nombre    Id               Version        Disponible",
                "echo --------------------------------------------------------",
                "echo Prueba    WTerminal.Prueba 4.3.2          4.3.3",
                "echo QuickLook QL-Win.QuickLook 4.5.0.0        4.6.0",
                "echo 2 actualizaciones disponibles.",
                "exit /b 0",
                ":all",
                "echo Nombre    Id               Version        Disponible",
                "echo --------------------------------------------------------",
                "echo ChatGPT   OpenAI.ChatGPT   26.1111.2228.0 26.1201.5006.0",
                "echo Helm      Helm.Helm        4.3.2          4.3.3",
                "echo QuickLook QL-Win.QuickLook 4.5.0.0        4.6.0",
                "echo 3 actualizaciones disponibles.",
                "echo.",
                "echo (1/2) Encontrado ChatGPT [OpenAI.ChatGPT] Version 26.1201.5006.0",
                "if \"%FAKE_MODE%\"==\"ok\" echo Instalado correctamente",
                "if \"%FAKE_MODE%\"==\"msi\" echo Instalado correctamente",
                "if \"%FAKE_MODE%\"==\"other\" echo Error del instalador con el codigo de salida: 0x80070005",
                "if \"%FAKE_MODE%\"==\"listzero\" echo Error del instalador con el codigo de salida: 0x80070005",
                "if \"%FAKE_MODE%\"==\"restart\" echo Se instalo correctamente. Reinicie la aplicacion para completar la actualizacion.",
                "if \"%FAKE_MODE%\"==\"admin\" echo Error del instalador con el codigo de salida: 0x80073d28 : The package installation failed because administrator privileges are required.",
                "if \"%FAKE_MODE%\"==\"deferred\" echo Error del instalador con el codigo de salida: 0x80073d28 : The package installation failed because administrator privileges are required.",
                "if \"%FAKE_MODE%\"==\"mixed\" echo Error del instalador con el codigo de salida: 0x80073d28 : The package installation failed because administrator privileges are required.",
                "echo (2/2) Encontrado Helm [Helm.Helm] Version 4.3.3",
                "if \"%FAKE_MODE%\"==\"mixed\" echo Error del instalador con el codigo de salida: 0x80070020",
                "if \"%FAKE_MODE%\"==\"msi\" echo Error del instalador con el codigo de salida: 1603",
                "if \"%FAKE_MODE%\"==\"msi\" echo El registro del instalador esta disponible en: %~dp0helm.log",
                "if not \"%FAKE_MODE%\"==\"mixed\" if not \"%FAKE_MODE%\"==\"msi\" echo Instalado correctamente",
                "if \"%FAKE_MODE%\"==\"ok\" exit /b 0",
                "exit /b -1978335188",
                ":one",
                "if \"%3\"==\"QL-Win.QuickLook\" exit /b -1978335189",
                "echo hecho>\"%~dp0%3.done\"",
                "exit /b 0",
                ":list",
                "if \"%FAKE_MODE%\"==\"mixed\" if \"%3\"==\"Helm.Helm\" goto pending",
                "if \"%FAKE_MODE%\"==\"deferred\" if \"%3\"==\"OpenAI.ChatGPT\" goto pending",
                "if \"%FAKE_MODE%\"==\"restart\" if \"%3\"==\"OpenAI.ChatGPT\" goto pending",
                "if exist \"%~dp0%3.done\" exit /b -1978335212",
                "if \"%FAKE_MODE%\"==\"other\" if \"%3\"==\"OpenAI.ChatGPT\" goto pending",
                // 11-12, WinGet real: «no hay ninguno» también sale con código 0.
                "if \"%FAKE_MODE%\"==\"listzero\" (echo No se encontro ningun paquete que coincida con los criterios de entrada.& exit /b 0)",
                "exit /b -1978335212",
                ":pending",
                "echo Nombre Id Version Disponible",
                "echo Paquete %3 1.0 2.0",
                "exit /b 0",
                "",
            ]
            .join("\r\n"),
        )
        .unwrap();
        std::fs::write(
            bin.join("gsudo.cmd"),
            "@echo off\r\necho %*>>\"%~dp0gsudo-calls.txt\"\r\n%*\r\nexit /b %errorlevel%\r\n",
        )
        .unwrap();
        // El registro de un MSI para el usuario que no pudo escribir en su
        // carpeta (11-12, MongoDB Shell en la VM).
        std::fs::write(
            bin.join("helm.log"),
            "MSI (s) (68:24) [10:34:33:884]: Product: Helm -- Error 1304. Error writing to file: C:\\x\\helm.exe.\r\n",
        )
        .unwrap();
        let path = format!(
            "{};{}",
            bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let run = |mode: &str| {
            for file in [
                "calls.txt",
                "gsudo-calls.txt",
                "OpenAI.ChatGPT.done",
                "Helm.Helm.done",
            ] {
                let _ = std::fs::remove_file(bin.join(file));
            }
            let output = std::process::Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    &format!("{WINGET_UPGRADE_ALL}; exit $LASTEXITCODE"),
                ])
                .env("PATH", &path)
                .env("FAKE_MODE", mode)
                .env("WTERMINAL_PROGRAMS", dir.path().join("programas"))
                .output()
                .expect("Windows PowerShell");
            let read = |name: &str| std::fs::read_to_string(bin.join(name)).unwrap_or_default();
            let errors = String::from_utf8_lossy(&output.stderr);
            assert!(errors.trim().is_empty(), "{errors}");
            (
                output.status.code(),
                String::from_utf8_lossy(&output.stdout).into_owned(),
                read("calls.txt"),
                read("gsudo-calls.txt"),
            )
        };
        // Todo bien: ni reintento ni consultas de más.
        let (code, stdout, calls, gsudo) = run("ok");
        assert_eq!(code, Some(0), "{stdout}{calls}");
        assert!(gsudo.is_empty(), "{gsudo}");
        assert_eq!(calls.lines().count(), 3, "{calls}");
        assert!(!calls.contains("--location"), "{calls}");
        // 27-12: lo que tiene su carpeta en la carpeta propia se actualiza en
        // ella, antes que el resto (Deno, PHP y Racket se iban a C:).
        let own = dir.path().join("programas").join("WTerminal.Prueba");
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join("helm.exe"), "x").unwrap();
        let (code, stdout, calls, _) = run("ok");
        assert_eq!(code, Some(0), "{stdout}");
        let one = calls
            .find("upgrade --id WTerminal.Prueba -e")
            .unwrap_or_else(|| panic!("{calls}"));
        assert!(one < calls.find("upgrade --all").unwrap(), "{calls}");
        assert!(
            calls.contains(&format!("--location {}", own.display())),
            "{calls}"
        );
        std::fs::remove_dir_all(&own).unwrap();
        // 08-12, en un equipo real: QuickLook salía en la tabla y WinGet no
        // lo intentaba («no se aplica a su sistema o requisitos»). Se pide por
        // su Id, se dice el motivo y no se desinstala; lo que sí intentó, no.
        assert!(calls.contains("upgrade --id QL-Win.QuickLook"), "{calls}");
        assert!(
            stdout.contains("QL-Win.QuickLook (de 4.5.0.0 a 4.6.0) no entra"),
            "{stdout}"
        );
        assert!(stdout.contains("no sirve para este equipo"), "{stdout}");
        assert!(!calls.contains("uninstall"), "{calls}");
        assert!(!stdout.contains("OpenAI.ChatGPT (de"), "{stdout}");
        // El resumen dice qué cambió y de qué versión a cuál.
        assert!(stdout.contains("Actualizados: 2, en 0 min"), "{stdout}");
        assert!(stdout.contains("Helm.Helm: de 4.3.2 a 4.3.3"), "{stdout}");
        // Un fallo que no es de permisos no se eleva: sigue en error, pero
        // dice cuál y por qué (11-12: acababa en ✘ sin una palabra).
        let (code, stdout, _, gsudo) = run("other");
        assert_eq!(code, Some(-1_978_335_188), "{stdout}");
        assert!(gsudo.is_empty(), "{gsudo}");
        assert!(!stdout.contains("Necesitan permisos"), "{stdout}");
        assert!(
            stdout.contains("Siguen sin actualizar: OpenAI.ChatGPT."),
            "{stdout}"
        );
        assert!(
            stdout.contains(
                "OpenAI.ChatGPT: Error del instalador con el codigo de salida: 0x80070005"
            ),
            "{stdout}"
        );
        // «Reinicie la aplicación» sin nada que pida administrador (11-12,
        // PowerShell 7 en uso en la VM): está aplicado, no se pregunta a la
        // lista por él y la acción acaba con ✔.
        let (code, stdout, calls, gsudo) = run("restart");
        assert_eq!(code, Some(0), "{stdout}\n{calls}");
        assert!(gsudo.is_empty(), "{gsudo}");
        assert!(
            stdout.contains("Se aplican al volver a abrirlas"),
            "{stdout}"
        );
        assert!(!calls.contains("list --id OpenAI.ChatGPT"), "{calls}");
        // 11-12, WinGet real: «No se encontró ningún paquete» con código 0 no
        // es «pendiente»; hace falta que la lista lo nombre (bat salía como
        // «Siguen sin actualizar» recién actualizado).
        let (code, stdout, _, _) = run("listzero");
        assert_eq!(code, Some(0), "{stdout}");
        assert!(!stdout.contains("Siguen sin actualizar"), "{stdout}");
        if crate::platform::is_process_elevated() {
            // Ya elevado (GitHub): no se reintenta, y lo que la lista sigue
            // dando por pendiente queda en error.
            let (code, stdout, _, gsudo) = run("deferred");
            assert_eq!(code, Some(-1_978_335_188), "{stdout}");
            assert!(gsudo.is_empty(), "{gsudo}");
            return;
        }
        // ChatGPT pide administrador: solo él se reintenta, con gsudo, y al
        // no quedar nada pendiente la acción acaba con ✔.
        let (code, stdout, calls, gsudo) = run("admin");
        assert_eq!(code, Some(0), "{stdout}\n{calls}");
        assert!(
            stdout.contains("Necesitan permisos de administrador: OpenAI.ChatGPT."),
            "{stdout}"
        );
        // La salida de PowerShell sin consola va en la página OEM: solo ASCII.
        assert!(stdout.contains("Actualizado. Si WinGet pid"), "{stdout}");
        assert!(gsudo.contains("-EncodedCommand"), "{gsudo}");
        assert!(calls.contains("upgrade --id OpenAI.ChatGPT -e"), "{calls}");
        assert!(!calls.contains("upgrade --id Helm.Helm"), "{calls}");
        assert!(
            calls.contains("list --id Helm.Helm -e --upgrade-available"),
            "{calls}"
        );
        // Lo reintentado vale por la respuesta de WinGet elevado: no se
        // pregunta a la lista por él.
        assert!(!calls.contains("list --id OpenAI.ChatGPT"), "{calls}");
        // 07-12, en un equipo real: ChatGPT estaba abierto, WinGet elevado
        // lo dejó preparado («Reinicie la aplicación…») y la lista lo seguía
        // dando por pendiente. Se actualizó: ✔.
        let (code, stdout, _, _) = run("deferred");
        assert_eq!(code, Some(0), "{stdout}");
        assert!(!stdout.contains("Siguen sin actualizar"), "{stdout}");
        // ChatGPT se arregla elevado, pero Helm falló por otra cosa y sigue
        // pendiente: la acción no se da por buena.
        let (code, stdout, _, gsudo) = run("mixed");
        assert_eq!(code, Some(-1_978_335_188), "{stdout}");
        assert!(!gsudo.is_empty());
        assert!(
            stdout.contains("Siguen sin actualizar: Helm.Helm"),
            "{stdout}"
        );
        // Un MSI para el usuario que no pudo escribir en su carpeta (1603 y
        // 1304 en su registro) se reintenta elevado, solo él.
        let (code, stdout, calls, gsudo) = run("msi");
        assert_eq!(code, Some(0), "{stdout}\n{calls}");
        assert!(
            stdout.contains("Necesitan permisos de administrador: Helm.Helm."),
            "{stdout}"
        );
        assert!(!gsudo.is_empty());
        assert!(calls.contains("upgrade --id Helm.Helm -e"), "{calls}");
        assert!(!calls.contains("upgrade --id OpenAI.ChatGPT"), "{calls}");
    }

    /// 29-12, en el equipo de Romen: OP Auto Clicker pasó de MSI a EXE y WinGet
    /// solo decía «desinstale el paquete e instale la versión más reciente».
    /// Se reinstala; sin la descarga no se toca nada y, si la nueva falla,
    /// vuelve la anterior. Con WinGet simulado, cada final posible.
    #[cfg(windows)]
    #[test]
    fn actualizar_todo_reinstala_lo_que_cambia_de_instalador_sin_dejarte_sin_el() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(
            bin.join("winget.cmd"),
            [
                "@echo off",
                "echo %*>>\"%~dp0calls.txt\"",
                "if \"%1\"==\"upgrade\" if \"%2\"==\"--id\" goto one",
                "if \"%1\"==\"upgrade\" goto table",
                "if \"%1\"==\"download\" goto download",
                "if \"%1\"==\"uninstall\" goto uninstall",
                "if \"%1\"==\"install\" goto install",
                "if \"%1\"==\"list\" if \"%FAKE_MODE%\"==\"quitado\" exit /b -1978335212",
                "if \"%1\"==\"list\" echo Prueba %FAKE_ID% V4.0",
                "exit /b 0",
                ":table",
                "echo Nombre          Id      Version Disponible",
                "echo --------------------------------------------------------",
                "echo OP Auto Clicker %FAKE_ID% V4.0    4.1",
                "echo 1 actualizaciones disponibles.",
                "exit /b 0",
                ":one",
                "if \"%FAKE_MODE%\"==\"aparte\" exit /b 0",
                "if \"%FAKE_MODE%\"==\"fijado\" exit /b -1978335128",
                "if \"%FAKE_MODE%\"==\"raro\" exit /b 7",
                // Los WinGet anteriores a su código propio solo lo dicen.
                "if \"%FAKE_MODE%\"==\"antiguo\" echo A newer version was found, but the install technology is different from the current version installed. Please uninstall the package and install the newer version.",
                "if \"%FAKE_MODE%\"==\"antiguo\" exit /b -1978335189",
                "exit /b -1978335090",
                ":download",
                "if \"%FAKE_MODE%\"==\"sinred\" exit /b 5",
                "exit /b 0",
                ":uninstall",
                "if \"%FAKE_MODE%\"==\"noquita\" exit /b 6",
                "if \"%FAKE_MODE%\"==\"quitado\" exit /b 3010",
                "exit /b 0",
                ":install",
                "if \"%FAKE_MODE%\"==\"perdido\" exit /b 9",
                "if \"%FAKE_MODE%\"==\"vuelve\" if not \"%5\"==\"--version\" exit /b 9",
                "exit /b 0",
                "",
            ]
            .join("\r\n"),
        )
        .unwrap();
        let path = format!(
            "{};{}",
            bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let run = |mode: &str, id: &str, reinstall: bool| {
            let _ = std::fs::remove_file(bin.join("calls.txt"));
            let command = updates::winget_upgrade_all(reinstall);
            let output = std::process::Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    &format!("{command}; Write-Host ('LEFT=' + ($global:wtLeft -join ',')); exit $LASTEXITCODE"),
                ])
                .env("PATH", &path)
                .env("FAKE_MODE", mode)
                .env("FAKE_ID", id)
                .env("WTERMINAL_PROGRAMS", dir.path().join("programas"))
                .output()
                .expect("Windows PowerShell");
            let errors = String::from_utf8_lossy(&output.stderr);
            assert!(errors.trim().is_empty(), "{mode}: {errors}");
            let calls = std::fs::read_to_string(bin.join("calls.txt")).unwrap_or_default();
            // Solo las órdenes que cambian algo, en su orden.
            let changes: Vec<String> = calls
                .lines()
                .filter(|line| {
                    ["download", "uninstall", "install"]
                        .iter()
                        .any(|verb| line.starts_with(verb))
                })
                .map(|line| {
                    let old = if line.contains("--version V4.0") {
                        " V4.0"
                    } else {
                        ""
                    };
                    format!("{}{old}", line.split(' ').next().unwrap())
                })
                .collect();
            (
                output.status.code(),
                String::from_utf8_lossy(&output.stdout).into_owned(),
                changes.join(" > "),
            )
        };
        const ID: &str = "OPAutoClicker.OPAutoClicker";
        let kept = format!("LEFT={ID}");
        let whole = "download > uninstall > install";
        // (qué pasa, órdenes que cambian algo, código, qué queda, qué se dice)
        for (mode, changes, code, left, says) in [
            ("cambia", whole, 0, "LEFT=", "de V4.0 a 4.1 (reinstalado)"),
            ("antiguo", whole, 0, "LEFT=", "de V4.0 a 4.1 (reinstalado)"),
            // El desinstalador pide reiniciar, pero el programa ya no está.
            ("quitado", whole, 0, "LEFT=", "de V4.0 a 4.1 (reinstalado)"),
            ("aparte", "", 0, "LEFT=", "Actualizados: 1"),
            (
                "sinred",
                "download",
                0,
                &kept,
                "se queda la que tienes, sin tocar",
            ),
            (
                "noquita",
                "download > uninstall",
                0,
                &kept,
                "no se instala la nueva",
            ),
            (
                "vuelve",
                "download > uninstall > install > install V4.0",
                0,
                &kept,
                "Vuelves a tener la V4.0",
            ),
            (
                "perdido",
                "download > uninstall > install > install V4.0",
                1,
                &kept,
                "se ha quedado sin instalar",
            ),
            ("fijado", "", 0, &kept, "se respeta"),
            (
                "raro",
                "",
                0,
                &kept,
                "Para reintentarlo: winget upgrade --id",
            ),
        ] {
            let (got, stdout, did) = run(mode, ID, true);
            assert_eq!(did, changes, "{mode}: {stdout}");
            assert_eq!(got, Some(code), "{mode}: {stdout}");
            assert!(
                stdout.lines().any(|line| line.trim() == left),
                "{mode}: {stdout}"
            );
            assert!(stdout.contains(says), "{mode}: {stdout}");
        }
        // Apagado en Ajustes, o si WTerminal lo está usando: solo las órdenes.
        for (id, reinstall) in [(ID, false), ("Microsoft.PowerShell", true)] {
            let (code, stdout, did) = run("cambia", id, reinstall);
            assert_eq!((code, did.as_str()), (Some(0), ""), "{stdout}");
            for order in ["uninstall", "install"] {
                assert!(
                    stdout.contains(&format!("  winget {order} --id {id} -e")),
                    "{stdout}"
                );
            }
        }
    }

    /// 27-12: Racket abría su desinstalador al actualizar y se quedaba
    /// esperando. A lo que va a actualizarse y no dice cómo quitarse en
    /// silencio se le escribe su orden; a lo demás no se le toca nada.
    #[cfg(windows)]
    #[test]
    fn antes_de_actualizar_el_desinstalador_queda_en_silencio() {
        let dir = tempfile::tempdir().unwrap();
        let nsis = dir.path().join("Con espacios").join("Uninstall.exe");
        std::fs::create_dir_all(nsis.parent().unwrap()).unwrap();
        std::fs::write(&nsis, b"MZ....NullsoftInst....").unwrap();
        let other = dir.path().join("otro.exe");
        std::fs::write(&other, b"MZ").unwrap();
        let tag = format!("WT{}", std::process::id());
        let script = format!(
            r#"$root = 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall'; $names = @('a', 'b', 'c', 'd') | ForEach-Object {{ "{tag}-$_" }};
            try {{
            foreach ($n in $names) {{ New-Item -Path "$root\$n" | Out-Null; Set-ItemProperty "$root\$n" DisplayName "$n programa de prueba"; Set-ItemProperty "$root\$n" UninstallString '"{nsis}"' }};
            Set-ItemProperty "$root\{tag}-b" QuietUninstallString 'la suya'; Set-ItemProperty "$root\{tag}-c" UninstallString '"{other}"';
            $wtRows = @('Nombre Id Version', '--------------------', '{tag}-a programa de prueba X.A 1 2', '{tag}-b programa de prueba X.B 1 2', '{tag}-c programa de prueba X.C 1 2', '', '{tag}-d programa de prueba X.D 1 2');
            {prepare}
            foreach ($n in $names) {{ Write-Output ("$n=" + (Get-ItemProperty "$root\$n").QuietUninstallString) }}
            }} finally {{ foreach ($n in $names) {{ Remove-Item "$root\$n" -Recurse -ErrorAction SilentlyContinue }} }}"#,
            nsis = nsis.display(),
            other = other.display(),
            prepare = winget_prepare!(),
        );
        let file = dir.path().join("prueba.ps1");
        std::fs::write(&file, format!("\u{feff}{script}")).unwrap();
        let output = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(&file)
            .output()
            .expect("Windows PowerShell");
        let stdout = String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n");
        let line = |name: &str| {
            stdout
                .lines()
                .find_map(|line| line.strip_prefix(&format!("{tag}-{name}=")))
                .unwrap_or_else(|| panic!("{stdout}\n{}", String::from_utf8_lossy(&output.stderr)))
                .to_string()
        };
        assert_eq!(
            line("a"),
            format!(
                "\"{}\" /S _?={}",
                nsis.display(),
                nsis.parent().unwrap().display()
            )
        );
        assert_eq!(line("b"), "la suya");
        assert_eq!(
            line("c"),
            "",
            "no se sabe quitar en silencio: no se inventa"
        );
        assert_eq!(line("d"), "", "no está en la tabla: no se toca");
    }

    #[cfg(windows)]
    #[test]
    fn los_comandos_de_virtualizacion_y_sus_scripts_elevados_tienen_sintaxis_powershell_valida() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let parser = r#"
$ErrorActionPreference = 'Stop'
$source = [Environment]::GetEnvironmentVariable('LTERMINAL_SANDBOX_SYNTAX_SOURCE')
$tokens = $null
$errors = $null
[System.Management.Automation.Language.Parser]::ParseInput($source, [ref]$tokens, [ref]$errors) | Out-Null
if ($errors.Count -gt 0) {
    $errors | ForEach-Object { [Console]::Error.WriteLine($_.Message) }
    exit 1
}
$prefixEnd = $source.IndexOf('$encoded =')
if ($prefixEnd -lt 0) { throw 'Falta la creación de -EncodedCommand.' }
Invoke-Expression $source.Substring(0, $prefixEnd)
$innerTokens = $null
$innerErrors = $null
[System.Management.Automation.Language.Parser]::ParseInput($script, [ref]$innerTokens, [ref]$innerErrors) | Out-Null
if ($innerErrors.Count -gt 0) {
    $innerErrors | ForEach-Object { [Console]::Error.WriteLine($_.Message) }
    exit 1
}
exit 0
"#;
        for id in [
            "windows-hyperv-enable",
            "windows-vmp-enable",
            "windows-sandbox-enable",
        ] {
            let action = buscar(&actions, id);
            let output = std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command", parser])
                .env("LTERMINAL_SANDBOX_SYNTAX_SOURCE", &action.command)
                .output()
                .expect("Windows incluye Windows PowerShell para validar estas acciones");
            assert!(
                output.status.success(),
                "{id} contiene sintaxis PowerShell inválida:\n{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }

    /// 06-12, suite destructiva: «Desinstalar MariaDB» abría el asistente del
    /// MSI y se quedaba esperando. Desinstalar con WinGet va en silencio.
    #[test]
    fn desinstalar_con_winget_no_abre_el_asistente_del_programa() {
        let actions = get_install_actions(&contexto("windows"), &t());
        for id in [
            "winget-mariadb-uninstall",
            "winget-postgresql-uninstall",
            "winget-r-uninstall",
        ] {
            let command = &buscar(&actions, id).command;
            assert_eq!(command.matches("winget uninstall").count(), 2, "{id}");
            assert_eq!(
                command.matches("winget uninstall --id").count(),
                command.matches("-e --silent").count(),
                "{id}"
            );
            // Su desinstalación en silencio: la que registró o la de su tipo
            // de instalador, y se espera a que deje «Aplicaciones instaladas».
            for piece in [
                "$wtEntry.QuietUninstallString",
                "' /qn /norestart'",
                "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART",
                "--mode unattended",
                "-match 'Nullsoft'",
                "while ((Test-Path -LiteralPath $wtKey)",
                "-Recurse -Filter *.exe",
            ] {
                assert!(command.contains(piece), "{id}: falta {piece}");
            }
        }
    }

    #[test]
    fn la_accion_de_chocolatey_no_rompe_cmd_con_comillas_internas() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let command = &buscar(&actions, "winget-postgresql").command;
        assert!(command.contains("ChocolateyInstall + '\\bin;'"));
        assert!(!command.contains("$env:Path = \""));
    }

    #[test]
    fn chocolatey_sondea_el_paquete_y_no_solo_un_shim_del_path() {
        let actions = get_install_actions(&contexto("windows"), &t());
        for (id, capability, package) in [
            (
                "choco-elixir",
                "chocolatey:elixir|elixir",
                "chocolatey:elixir|__package__",
            ),
            (
                "choco-dart",
                "chocolatey:dart-sdk|dart",
                "chocolatey:dart-sdk|__package__",
            ),
        ] {
            let action = buscar(&actions, id);
            assert_eq!(action.check_cmd.as_deref(), Some(capability), "{id}");
            // Actualizar pide el paquete de Chocolatey, no cualquier copia del
            // programa (06-12: el NSudo de WinSlim).
            assert_eq!(
                buscar(&actions, &format!("{id}-update"))
                    .requires_cmd
                    .as_deref(),
                Some(package),
                "{id}-update"
            );
            assert_eq!(
                buscar(&actions, &format!("{id}-version"))
                    .requires_cmd
                    .as_deref(),
                Some(capability),
                "{id}-version"
            );
        }
    }

    #[test]
    fn docker_de_windows_cae_bajo_el_mismo_plegable_que_su_instalador() {
        let actions = get_install_actions(&contexto("windows"), &t());
        // Instalar, verificar y arrancar Docker tienen que quedar juntos: antes
        // se repartían entre "Docker Desktop" y acciones sueltas del apartado.
        for id in ["winget-docker", "docker-check", "docker-start-win"] {
            let action = buscar(&actions, id);
            assert_eq!(action.group, DOCKER_GROUP, "{id} fuera del apartado Docker");
            assert_eq!(action.subgroup.as_deref(), Some("Docker Desktop"), "{id}");
        }
    }

    #[test]
    fn cada_sistema_solo_ofrece_su_forma_de_arrancar_docker() {
        let windows = get_install_actions(&contexto("windows"), &t());
        assert!(windows.iter().any(|action| action.id == "docker-start-win"));
        assert!(!windows
            .iter()
            .any(|action| action.id == "docker-start-linux"));

        let linux = get_install_actions(&contexto("linux"), &t());
        assert!(linux.iter().any(|action| action.id == "docker-start-linux"));
        assert!(!linux.iter().any(|action| action.id == "docker-start-win"));
        assert_eq!(
            buscar(&linux, "docker-start-linux").command,
            "sudo systemctl start docker"
        );
    }

    #[test]
    fn windows_incluye_nsudo_lenguajes_y_kubernetes_en_el_catalogo() {
        let actions = get_install_actions(&contexto("windows"), &t());
        for id in [
            "choco-nsudo",
            "winget-bun",
            "winget-julia",
            "winget-r",
            "winget-dotnet",
            "winget-llvm",
            "winget-cmake",
            "winget-openvpn",
            "winget-wireguard",
            "winget-tailscale",
            "winget-kubectl",
            "winget-helm",
            "winget-k9s",
            "winget-minikube",
            "winget-kind",
            "winget-kustomize",
            "winget-podman",
            "winget-gh",
            "winget-git-lfs",
            "winget-ripgrep",
            "winget-fzf",
            "winget-terraform",
            "winget-opentofu",
            "winget-aws-cli",
            "winget-azure-cli",
            "winget-erlang",
            "winget-maxima",
            "choco-elixir",
            "choco-nim",
            "choco-scala",
        ] {
            assert!(
                actions.iter().any(|action| action.id == id),
                "falta {id} en Windows"
            );
        }
        for id in [
            "winget-kubectl",
            "winget-helm",
            "winget-k9s",
            "winget-minikube",
            "winget-kind",
            "winget-kustomize",
            "winget-podman",
        ] {
            assert_eq!(buscar(&actions, id).group, DOCKER_GROUP, "{id}");
        }
        // NSudo abre shells elevadas en el selector, como gsudo.
        assert_eq!(buscar(&actions, "choco-nsudo").group, SHELLS_GROUP);
        assert_eq!(
            buscar(&actions, "psreadline-predictions").group,
            SHELL_ADDONS_GROUP
        );
    }

    #[test]
    fn windows_no_depende_de_ids_retirados_de_winget_para_herramientas_alternativas() {
        let actions = get_install_actions(&contexto("windows"), &t());
        for (id, package) in [
            ("choco-nsudo", "install nsudo"),
            ("choco-dart", "install dart-sdk"),
            ("choco-maven", "install maven"),
            ("choco-gradle", "install gradle"),
            ("choco-ant", "install ant"),
        ] {
            let action = buscar(&actions, id);
            assert!(action.command.contains(package), "{id} no usa {package}");
            assert!(
                action
                    .command
                    .contains("https://community.chocolatey.org/install.ps1"),
                "{id} no prepara Chocolatey si falta"
            );
            assert!(action.label.contains("Chocolatey"));
        }
        for id in [
            "winget-nsudo",
            "winget-kotlin",
            "winget-maven",
            "winget-gradle",
            "winget-ant",
        ] {
            assert!(
                !actions.iter().any(|action| action.id == id),
                "sigue presente {id}"
            );
        }
    }

    #[test]
    fn postgres_usa_id_versionado_y_fallback_sin_busqueda_ambigua() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let install = buscar(&actions, "winget-postgresql");
        assert!(install.command.contains("--id PostgreSQL.PostgreSQL.18"));
        assert!(install.command.contains("install postgresql"));
        assert!(install
            .command
            .contains("https://community.chocolatey.org/install.ps1"));
        assert!(!install.command.contains("--id PostgreSQL.PostgreSQL "));
        assert!(!actions.iter().any(|action| action.id == "choco-postgresql"));
        assert!(install
            .command
            .contains("WinGet no pudo instalar PostgreSQL + psql;"));
    }

    #[test]
    fn las_gemas_se_instalan_sin_documentacion_y_la_sonda_sigue_viendo_el_paquete() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let rails = buscar(&actions, "framework-rails");
        assert!(rails
            .command
            .starts_with("gem install --user-install --no-document rails && powershell "));
        // 20-12: su carpeta `bin` va al PATH del usuario.
        assert!(rails.command.contains("ruby -e 'print Gem.user_dir'"));
        assert!(!rails.command.contains('%'));
        assert_eq!(rails.command.matches('"').count(), 2);
        assert_eq!(rails.check_cmd.as_deref(), Some("ecosystem:gem|gem|rails"));
        // LuaRocks: el intérprete bien puesto y sus lanzadores en el PATH.
        let busted = buscar(&actions, "framework-luarocks-busted");
        assert!(busted.command.starts_with(LUAROCKS_INTERPRETER_FIX));
        assert!(busted
            .command
            .contains("&& luarocks install busted && powershell "));
        assert!(busted.command.contains("luarocks config deploy_bin_dir"));
        assert!(!busted.command.contains('%'));
        assert_eq!(
            busted.check_cmd.as_deref(),
            Some("ecosystem:luarocks|luarocks|busted")
        );
        assert_eq!(busted.requires_cmd.as_deref(), Some("luarocks"));
        let linux = get_install_actions(&contexto("linux"), &t());
        assert_eq!(
            buscar(&linux, "framework-luarocks-busted").command,
            "luarocks install busted"
        );
    }

    #[test]
    fn racket_usa_el_instalador_oficial_si_el_manifiesto_de_winget_falla() {
        // 29-11: el manifiesto de WinGet seguía con un hash viejo y el paquete
        // de Chocolatey se quedó en Racket 9.0.
        let actions = get_install_actions(&contexto("windows"), &t());
        let install = buscar(&actions, "winget-racket");
        assert!(install.command.contains("--id Racket.Racket"));
        assert!(install.command.contains("WinGet no pudo instalar Racket;"));
        assert!(install
            .command
            .ends_with(&format!("{RACKET_OFFICIAL_INSTALL} }}")));
        assert!(!install.command.contains("install racket -y"));
        assert!(!install.command.contains("PostgreSQL"));
        for needle in [
            "https://download.racket-lang.org/version.txt",
            "SHA256",
            "Get-FileHash",
            "/S",
            "/D=$wtDir",
            "WTERMINAL_PROGRAMS",
        ] {
            assert!(RACKET_OFFICIAL_INSTALL.contains(needle), "falta {needle}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn el_instalador_oficial_de_racket_es_powershell_valido() {
        let output = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &format!("$null = [ScriptBlock]::Create(@'\n{RACKET_OFFICIAL_INSTALL}\n'@); 'ok'"),
            ])
            .output()
            .unwrap();
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("ok"),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn erlang_usa_el_identificador_otp_publicado_por_winget() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let install = buscar(&actions, "winget-erlang");
        assert!(install.command.contains("--id Erlang.ErlangOTP"));
        assert!(!install.command.contains("--id Erlang.Erlang "));

        let otp_for_hex = elixir_otp_action("windows", None);
        assert!(otp_for_hex.command.contains("--id Erlang.ErlangOTP"));
        assert!(!otp_for_hex.command.contains("--id Erlang.Erlang "));
    }

    #[test]
    fn el_script_de_adb_no_lleva_comillas_dobles_porque_cmd_lo_envuelve_con_ellas() {
        // wrap_powershell_command mete el script entero entre comillas dobles
        // para invocarlo desde cmd.exe: una comilla doble dentro lo partiría.
        assert!(!ADB_INSTALL_PS.contains('"'));
        assert!(!ADB_UNINSTALL_PS.contains('"'));
        assert!(!KOTLIN_INSTALL_PS.contains('"'));
        assert!(!KOTLIN_UNINSTALL_PS.contains('"'));
    }

    #[test]
    fn sin_wsl_solo_se_ofrece_activar_la_plataforma() {
        let actions = get_install_actions(&contexto("windows"), &t());
        assert!(actions.iter().any(|a| a.id == "wsl-install-base"));
        assert!(!actions.iter().any(|a| a.id == "wsl-update"));
    }

    #[test]
    fn una_distro_ya_instalada_no_vuelve_a_ofrecerse_en_el_catalogo_en_linea() {
        let context = InstallContext {
            wsl: Some(WslContext {
                available: true,
                installed: vec![distro("Ubuntu", "apt")],
                online: vec![
                    OnlineDistro {
                        name: "Ubuntu".to_string(),
                        friendly_name: "Ubuntu LTS".to_string(),
                    },
                    OnlineDistro {
                        name: "Debian".to_string(),
                        friendly_name: "Debian GNU/Linux".to_string(),
                    },
                ],
            }),
            ..contexto("windows")
        };
        let actions = get_install_actions(&context, &t());
        assert!(!actions.iter().any(|a| a.id == "wsl-distro-ubuntu"));
        assert_eq!(
            buscar(&actions, "wsl-distro-debian").label,
            "Instalar Debian GNU/Linux"
        );
    }

    #[test]
    fn dentro_de_una_distro_solo_se_ofrece_lo_que_la_sonda_no_encontro() {
        let mut ubuntu = distro("Ubuntu", "apt");
        ubuntu.shells = vec!["bash".to_string(), "zsh".to_string()];
        ubuntu.tools = vec!["git".to_string()];
        let context = InstallContext {
            wsl: Some(WslContext {
                available: true,
                installed: vec![ubuntu],
                online: vec![],
            }),
            ..contexto("windows")
        };
        let actions = get_install_actions(&context, &t());
        // bash, zsh y git ya están; fish, node y python3 no.
        for ausente in ["wsl-ubuntu-bash", "wsl-ubuntu-zsh", "wsl-ubuntu-git"] {
            assert!(!actions.iter().any(|a| a.id == ausente), "{ausente} sobra");
        }
        for presente in ["wsl-ubuntu-fish", "wsl-ubuntu-node", "wsl-ubuntu-python"] {
            assert!(actions.iter().any(|a| a.id == presente), "falta {presente}");
        }
    }

    #[test]
    fn wsl_reutiliza_el_catalogo_linux_y_ofrece_ciclo_de_vida() {
        let mut ubuntu = distro("Ubuntu", "apt");
        ubuntu.tools = vec![
            "git".to_string(),
            "sqlite3".to_string(),
            "python3".to_string(),
        ];
        let context = InstallContext {
            wsl: Some(WslContext {
                available: true,
                installed: vec![ubuntu],
                online: vec![],
            }),
            ..contexto("windows")
        };
        let actions = get_install_actions(&context, &t());

        let gcc = buscar(&actions, "wsl-ubuntu-gcc");
        assert!(gcc.command.contains("apt install -y build-essential"));
        assert_eq!(gcc.group, WSL_GROUP);
        // La distro es el subgrupo y la herramienta su hijo.
        assert!(gcc
            .subgroup
            .as_deref()
            .is_some_and(|subgroup| subgroup.starts_with("Ubuntu · ")));
        assert_eq!(
            gcc.subgroup_item.as_deref(),
            Some("C/C++ · GCC y herramientas de compilación")
        );

        // Lo que la sonda marcó como instalado ya no ofrece instalación, pero
        // sí actualización, desinstalación y versión dentro de WSL.
        assert!(!actions
            .iter()
            .any(|action| action.id == "wsl-ubuntu-sqlite"));
        for id in [
            "wsl-ubuntu-sqlite-update",
            "wsl-ubuntu-sqlite-uninstall",
            "wsl-ubuntu-sqlite-version",
        ] {
            assert!(actions.iter().any(|action| action.id == id), "falta {id}");
        }
        assert!(buscar(&actions, "wsl-ubuntu-sqlite-version")
            .command
            .contains("bash -lc 'sqlite3 --version'"));
    }

    #[test]
    fn wsl_arch_sin_ayudante_ofrece_bootstrap_aur_y_no_finge_instalarlo() {
        let context = InstallContext {
            wsl: Some(WslContext {
                available: true,
                installed: vec![distro("Arch", "pacman")],
                online: vec![],
            }),
            ..contexto("windows")
        };
        let actions = get_install_actions(&context, &t());
        let bootstrap = buscar(&actions, "wsl-arch-aur-helper");
        assert!(bootstrap.command.contains("aur.archlinux.org/paru-bin.git"));
        assert!(!actions.iter().any(|action| action.id == "wsl-arch-gforth"));
    }

    #[test]
    fn wsl_arch_con_paru_habilita_paquetes_aur_y_sus_acciones() {
        let mut arch = distro("Arch", "pacman");
        arch.tools = vec!["paru".to_string()];
        let context = InstallContext {
            wsl: Some(WslContext {
                available: true,
                installed: vec![arch],
                online: vec![],
            }),
            ..contexto("windows")
        };
        let actions = get_install_actions(&context, &t());
        let gforth = buscar(&actions, "wsl-arch-gforth");
        assert!(gforth.command.contains("paru -S --skipreview"));
        assert!(!actions
            .iter()
            .any(|action| action.id == "wsl-arch-aur-helper"));
    }

    #[test]
    fn los_scripts_de_wsl_llegan_intactos_a_bash() {
        // --exec: la login shell de la distro no expande nada antes de bash.
        assert_eq!(
            wsl_script("Ubuntu", "x=5; echo [$x]"),
            "wsl.exe -d 'Ubuntu' --exec bash -lc 'x=5; echo [$x]'"
        );
        // Las comillas dobles viajan en base64 y no por la línea de órdenes.
        let quoted = wsl_script("Ubuntu", "echo \"$HOME\"");
        assert!(quoted.starts_with("wsl.exe -d 'Ubuntu' --exec bash -lc 'bash <(echo "));
        assert!(quoted.ends_with(" | base64 -d)'"));
        assert!(!quoted.contains('"'));
        // Ninguna orden del catálogo de WSL pasa por la login shell con un
        // script: o es un gestor de paquetes directo o va con --exec.
        let mut ubuntu = distro("Ubuntu", "apt");
        ubuntu.tools = vec!["git".to_string()];
        let mut arch = distro("Arch", "pacman");
        arch.shells.push("zsh".to_string());
        let context = InstallContext {
            wsl: Some(WslContext {
                available: true,
                installed: vec![ubuntu, arch],
                online: vec![],
            }),
            ..contexto("windows")
        };
        for action in get_install_actions(&context, &t()).iter().filter(|action| {
            action.command.starts_with("wsl.exe") && action.command.contains("bash -lc")
        }) {
            assert!(action.command.contains("--exec bash -lc"), "{}", action.id);
            assert!(!action.command.contains('"'), "{}", action.id);
        }
    }

    #[test]
    fn ble_sh_se_instala_en_cada_distro_con_lo_que_le_falte_y_la_suma_fijada() {
        let mut ubuntu = distro("Ubuntu", "apt");
        let context = |ubuntu: InstalledDistro| InstallContext {
            wsl: Some(WslContext {
                available: true,
                installed: vec![ubuntu],
                online: vec![],
            }),
            ..contexto("windows")
        };
        let actions = get_install_actions(&context(ubuntu.clone()), &t());
        let install = buscar(&actions, "wsl-ubuntu-blesh");
        assert_eq!(install.group, WSL_GROUP);
        assert!(install
            .subgroup
            .as_deref()
            .is_some_and(|subgroup| subgroup.starts_with("Ubuntu · ")));
        assert_eq!(install.subgroup_item.as_deref(), Some(BLESH_SUBGROUP));
        assert!(install
            .command
            .starts_with("wsl.exe -d 'Ubuntu' --exec bash -lc 'need=; if !"));
        assert!(install.command.contains("tmp=$(mktemp -d)"));
        assert!(install.command.contains(BLESH_URL));
        assert!(install
            .command
            .contains(&format!("grep -q ^{BLESH_SHA256}")));
        assert!(install.command.contains("--install ~/.local/share;"));
        // Lo que le falte a la distro se instala antes, con su gestor, como
        // root o con sudo (13-11: en Debian, Fedora y openSUSE se detenía).
        assert!(install
            .command
            .contains("apt-get install -y curl tar xz-utils gawk procps"));
        assert!(install
            .command
            .contains("if test $(id -u) -eq 0; then S=; elif command -v sudo"));
        assert!(install.command.find("apt-get install") < install.command.find("tmp=$(mktemp -d)"));
        // El título de la tarjeta dice de qué distro es: comparten subgrupo.
        assert_eq!(
            install.short_label.as_deref(),
            Some("Instalar ble.sh (Ubuntu)")
        );
        assert!(install.description.is_some());
        assert!(!actions.iter().any(|a| a.id == "wsl-ubuntu-blesh-update"));

        // Con el marcador de la sonda: actualizar y desinstalar, no instalar.
        ubuntu.tools = vec![crate::terminal::shell_assist::BLESH.marker.to_string()];
        let actions = get_install_actions(&context(ubuntu), &t());
        assert!(!actions.iter().any(|a| a.id == "wsl-ubuntu-blesh"));
        assert!(buscar(&actions, "wsl-ubuntu-blesh-update")
            .command
            .contains(&format!("grep -q ^{BLESH_SHA256}")));
        assert!(buscar(&actions, "wsl-ubuntu-blesh-uninstall")
            .command
            .contains("rm -rf ~/.local/share/blesh"));
    }

    #[test]
    fn lo_previo_de_ble_sh_no_lleva_comillas_ni_parentesis_ni_tildes() {
        for manager in [
            Some("apt"),
            Some("dnf"),
            Some("zypper"),
            Some("pacman"),
            Some("apk"),
            None,
        ] {
            let script = blesh_prerequisites(manager);
            assert!(!script.contains('\'') && !script.contains('"') && !script.contains('\n'));
            // `echo` sin comillas: un paréntesis rompería la orden de sh.
            for message in script.split("echo ").skip(1) {
                let message = message.split(['>', ';']).next().unwrap_or_default();
                assert!(!message.contains('(') && !message.contains(')'), "{script}");
            }
            assert!(
                script.is_ascii(),
                "PowerShell 5.1 no garantiza pasar tildes a wsl.exe"
            );
            // La comprobación va antes y después de instalar.
            assert_eq!(
                script
                    .matches(&format!("for c in {BLESH_REQUIRED_COMMANDS}; do"))
                    .count(),
                2
            );
        }
        // Cada gestor, con los paquetes que faltan en sus distros de WSL.
        assert!(blesh_prerequisites(Some("zypper"))
            .contains("$S zypper --non-interactive install curl tar xz gawk procps"));
        assert!(blesh_prerequisites(Some("pacman")).contains("$S pacman -Syu --needed --noconfirm"));
        // Sin awk (Fedora 44 en WSL), `ble.sh --install` se queda en bucle:
        // se instala gawk antes.
        assert!(BLESH_REQUIRED_COMMANDS
            .split(' ')
            .any(|command| command == "awk"));
        assert!(blesh_prerequisites(Some("dnf"))
            .contains("$S dnf install -y curl tar xz gawk procps-ng"));
        // Sin gestor conocido, no se instala nada: se dice qué falta.
        let unknown = blesh_prerequisites(None);
        assert!(!unknown.contains("$S "));
        assert!(unknown.contains("con el gestor de paquetes de la distro >&2; exit 1;"));
    }

    /// Ejecuta de verdad lo previo en `sh` con un PATH vacío: sin root (sin
    /// `id`) ni `sudo`, debe detenerse diciendo qué instalar, con código 1.
    #[cfg(unix)]
    #[test]
    fn lo_previo_de_ble_sh_se_detiene_si_no_puede_instalar() {
        let output = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(format!("{}echo SIGUE", blesh_prerequisites(Some("apt"))))
            .env("PATH", "/nonexistent")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&output.stderr)
            .contains("no hay sudo ni doas: instala como root curl tar xz-utils gawk procps"));
        assert!(!String::from_utf8_lossy(&output.stdout).contains("SIGUE"));
    }

    #[test]
    fn el_script_de_ble_sh_no_lleva_comillas_y_cabe_en_una_linea() {
        let script = blesh_install_script();
        assert!(!script.contains('\'') && !script.contains('"') && !script.contains('\n'));
        assert!(script.contains(&format!("$tmp/{BLESH_DIR_IN_TARBALL}/ble.sh --install")));
        // Ubuntu sobre WSL 1: su tar no crea subcarpetas; Python sí.
        assert!(script.contains("2>/dev/null || python3 -m tarfile -e $tmp/ble.tar.xz $tmp;"));
        let linux = linux_blesh_actions();
        let install = linux.iter().find(|action| action.id == "blesh").unwrap();
        assert!(install.command.starts_with("bash -c 'tmp=$(mktemp -d)"));
        assert_eq!(install.check_cmd.as_deref(), Some("wterminal-blesh"));
        assert_eq!(install.group, SHELL_ADDONS_GROUP);
        for action in &linux[1..] {
            assert_eq!(action.requires_cmd.as_deref(), Some("wterminal-blesh"));
        }
    }

    #[test]
    fn los_plugins_de_zsh_solo_se_ofrecen_en_las_distros_con_zsh() {
        let ubuntu = distro("Ubuntu", "apt");
        let mut arch = distro("Arch", "pacman");
        arch.shells.push("zsh".to_string());
        arch.tools = vec![crate::terminal::shell_assist::ZSH_AUTOSUGGESTIONS
            .marker
            .to_string()];
        let context = InstallContext {
            wsl: Some(WslContext {
                available: true,
                installed: vec![ubuntu, arch],
                online: vec![],
            }),
            ..contexto("windows")
        };
        let actions = get_install_actions(&context, &t());
        assert!(!actions.iter().any(|a| a.id.starts_with("wsl-ubuntu-zsh-")));
        // Arch ya tiene las sugerencias (marcador de la sonda); falta el resaltado.
        assert!(!actions
            .iter()
            .any(|a| a.id == "wsl-arch-zsh-autosuggestions"));
        assert!(actions
            .iter()
            .any(|a| a.id == "wsl-arch-zsh-autosuggestions-uninstall"));
        assert!(buscar(&actions, "wsl-arch-zsh-syntax-highlighting")
            .command
            .contains("pacman -S --noconfirm zsh-syntax-highlighting"));
        // En Linux se detectan por el mismo marcador que en WSL.
        let linux = get_install_actions(&contexto("linux"), &t());
        assert_eq!(
            buscar(&linux, "pkg-zsh-autosuggestions")
                .check_cmd
                .as_deref(),
            Some("wterminal-zsh-autosuggestions")
        );
    }

    #[test]
    fn una_distro_que_no_respondio_a_la_sonda_no_genera_instalaciones_inventadas() {
        let mut ubuntu = distro("Ubuntu", "apt");
        ubuntu.probe_error = true;
        let context = InstallContext {
            wsl: Some(WslContext {
                available: true,
                installed: vec![ubuntu],
                online: vec![],
            }),
            ..contexto("windows")
        };
        let actions = get_install_actions(&context, &t());
        assert!(!actions.iter().any(|a| a.id.starts_with("wsl-ubuntu-")));

        // Shell comprobada pero inventario sin terminar: tampoco se inventan.
        let mut ubuntu = distro("Ubuntu", "apt");
        ubuntu.detailed = false;
        ubuntu.listing_error = true;
        let context = InstallContext {
            wsl: Some(WslContext {
                available: true,
                installed: vec![ubuntu],
                online: vec![],
            }),
            ..contexto("windows")
        };
        let actions = get_install_actions(&context, &t());
        assert!(!actions.iter().any(|a| a.id.starts_with("wsl-ubuntu-")));

        // Con la última detección buena (`previous_inventory`), el fallo de
        // esta sonda no borra las acciones de la distro.
        let mut ubuntu = distro("Ubuntu", "apt");
        ubuntu.detailed = false;
        ubuntu.probe_error = true;
        ubuntu.previous_inventory = true;
        let context = InstallContext {
            wsl: Some(WslContext {
                available: true,
                installed: vec![ubuntu],
                online: vec![],
            }),
            ..contexto("windows")
        };
        let actions = get_install_actions(&context, &t());
        assert!(actions.iter().any(|a| a.id.starts_with("wsl-ubuntu-")));
    }

    #[test]
    fn apt_refresca_indices_antes_de_instalar_y_solo_sigue_si_fue_bien() {
        // La orden del gestor va primero; detrás, el aviso de «sin Internet».
        let starts = |command: Option<String>, expected: &str| {
            let command = command.unwrap();
            assert!(
                command.starts_with(&format!("{expected} || {{ code=$?;")),
                "{command}"
            );
            assert!(command.ends_with("exit $code; }'"), "{command}");
            assert!(
                !command.contains('"'),
                "PowerShell 5.1 perdería las comillas dobles"
            );
        };
        starts(
            wsl_package_install("Ubuntu", "apt", "git"),
            "wsl.exe -d 'Ubuntu' -u root --exec sh -c 'apt update && apt install -y git",
        );
        // pacman no necesita ese refresco previo.
        starts(
            wsl_package_install("Arch", "pacman", "git"),
            "wsl.exe -d 'Arch' -u root --exec sh -c 'pacman -S --noconfirm git",
        );
        starts(
            wsl_package_install("Alpine", "apk", "git"),
            "wsl.exe -d 'Alpine' -u root --exec sh -c 'apk update && apk add git",
        );
        // 21-12: un gestor de la tabla que no se pensó para WSL sirve igual,
        // y uno de imagen (no existe dentro de WSL) no genera nada.
        starts(
            wsl_package_install("Void", "xbps", "git"),
            "wsl.exe -d 'Void' -u root --exec sh -c 'xbps-install -Sy git",
        );
        assert!(wsl_package_install("Rara", "rpm-ostree", "git").is_none());
        starts(
            wsl_package_update("Ubuntu", "apt"),
            "wsl.exe -d 'Ubuntu' -u root --exec sh -c 'apt update && apt upgrade -y",
        );
    }

    #[test]
    fn un_gestor_desconocido_dentro_de_wsl_no_genera_ningun_comando() {
        assert!(wsl_package_install("Rara", "portage", "git").is_none());
        assert!(wsl_package_update("Rara", "portage").is_none());
    }

    #[test]
    fn el_nombre_de_una_distro_con_comillas_no_rompe_el_comando_de_powershell() {
        assert_eq!(ps_single("O'Linux"), "'O''Linux'");
        assert_eq!(sh_single("O'Linux"), "'O'\\''Linux'");
    }

    #[test]
    fn safe_id_deja_un_identificador_legible_sin_guiones_sueltos() {
        assert_eq!(safe_id("Ubuntu-24.04 LTS"), "ubuntu-24-04-lts");
        assert_eq!(safe_id("  openSUSE  "), "opensuse");
        assert_eq!(safe_id("---"), "");
    }

    #[test]
    fn en_arch_con_asistente_del_aur_powershell_se_instala_desde_ahi() {
        let actions = power_shell_actions("pacman", false, Some("paru"), &t());
        // El id estable lo lleva la vía recomendada en este sistema, que es a
        // la que apunta la sugerencia de "comando no encontrado".
        assert_eq!(actions[0].id, "pkg-pwsh");
        assert_eq!(
            actions[0].command,
            "paru -S --skipreview --noprovides --noconfirm powershell-bin"
        );
        assert_eq!(
            buscar(&actions, "pkg-pwsh-uninstall").command,
            "sudo pacman -Rs --noconfirm powershell-bin"
        );
    }

    #[test]
    fn donde_microsoft_publica_repositorio_esa_es_la_via_recomendada() {
        // Antes, en una Ubuntu el panel mandaba instalar snapd: `apt install
        // powershell` no existe en los repos de la distro. Pero Microsoft sí
        // publica el suyo, que es lo que su propia documentación manda usar.
        for pm in ["apt", "dnf", "zypper"] {
            let actions = power_shell_actions(pm, false, None, &t());
            assert_eq!(actions[0].id, "pkg-pwsh", "{pm}");
            assert!(
                actions[0].command.contains("packages.microsoft.com"),
                "{pm}: la via recomendada no es el repositorio de Microsoft"
            );
            assert_eq!(actions[0].check_cmd.as_deref(), Some("pwsh"));
        }
    }

    #[test]
    fn la_url_del_repositorio_sale_de_os_release_y_no_lleva_la_distro_escrita() {
        // Con la version escrita a mano, el catalogo caduca con cada Ubuntu
        // nueva. `$ID` y `$VERSION_ID` los resuelve la propia maquina.
        let apt = power_shell_actions("apt", false, None, &t());
        assert!(apt[0].command.contains("/etc/os-release"));
        assert!(apt[0].command.contains("$ID"));
        assert!(apt[0].command.contains("$VERSION_ID"));
        // Fedora numera aparte: ahi la version la da rpm, no os-release.
        let dnf = power_shell_actions("dnf", false, None, &t());
        assert!(dnf[0].command.contains("rpm -E %fedora"));
    }

    #[test]
    fn con_repositorio_de_microsoft_powershell_se_mantiene_con_el_gestor_del_sistema() {
        // Una vez anadido el repositorio es un paquete mas: no hace falta snap
        // ni el AUR para actualizarlo o quitarlo.
        let actions = power_shell_actions("apt", false, None, &t());
        assert_eq!(
            buscar(&actions, "pkg-pwsh-update").command,
            "sudo apt install -y --only-upgrade powershell"
        );
        assert_eq!(
            buscar(&actions, "pkg-pwsh-uninstall").command,
            "sudo apt remove -y powershell"
        );
    }

    #[test]
    fn con_snap_powershell_sigue_ofreciendose_como_alternativa() {
        let actions = power_shell_actions("apt", true, None, &t());
        // El repositorio manda, pero Snap no desaparece: quien lo prefiera lo
        // tiene ahi.
        assert!(actions[0].command.contains("packages.microsoft.com"));
        assert!(actions
            .iter()
            .any(|a| a.command == "sudo snap install powershell --classic"));
    }

    #[test]
    fn en_arch_no_hay_repositorio_de_microsoft_y_se_sigue_cayendo_a_snapd() {
        // Microsoft no publica para Arch: alli la via es el AUR, y sin asistente
        // ni snap lo unico honesto es ofrecer el requisito.
        let actions = power_shell_actions("pacman", false, None, &t());
        assert_eq!(actions[0].id, "pkg-pwsh");
        assert!(actions[0].command.contains("snapd"));
        assert!(!actions.iter().any(|a| a.id == "pkg-pwsh-update"));
    }

    #[test]
    fn en_arch_sin_asistente_se_ofrece_tambien_instalar_paru() {
        let actions = power_shell_actions("pacman", false, None, &t());
        assert!(actions.iter().any(|a| a.id == "pkg-paru"));
        // El asistente del AUR se invoca sin sudo: makepkg se niega a correr
        // como root y paru pide la contraseña cuando la necesita.
        assert!(!buscar(&actions, "pkg-paru")
            .command
            .contains("sudo makepkg"));
    }

    #[test]
    fn arch_sin_aur_no_genera_paquetes_oficiales_inexistentes() {
        let actions = get_install_actions(
            &InstallContext {
                platform: "linux".to_string(),
                pkg_manager: Some("pacman".to_string()),
                ..contexto("linux")
            },
            &t(),
        );

        assert!(actions
            .iter()
            .any(|action| action.id == "pkg-paru-languages"));
        for id in ["pkg-gforth", "pkg-mongosh", "pkg-scala", "pkg-swift"] {
            assert!(
                !actions.iter().any(|action| action.id == id),
                "{id} no debe aparecer sin ayudante AUR"
            );
        }
        for package in ["gforth", "mongodb-mongosh", "scala", "swift"] {
            assert!(
                !actions.iter().any(|action| action
                    .command
                    .contains(&format!("pacman -S --noconfirm {package}"))),
                "pacman no debe recibir el paquete inexistente {package}"
            );
        }
        assert_eq!(
            buscar(&actions, "viewer-archive").command,
            "sudo pacman -S --noconfirm 7zip"
        );
        assert_eq!(
            buscar(&actions, "compat-dxvk").command,
            "sudo pacman -S --noconfirm dxvk-mingw-git"
        );
    }

    #[test]
    fn arch_con_paru_instala_los_cuatro_componentes_desde_el_aur() {
        let actions = get_install_actions(
            &InstallContext {
                platform: "linux".to_string(),
                pkg_manager: Some("pacman".to_string()),
                aur_helper: Some("paru".to_string()),
                ..contexto("linux")
            },
            &t(),
        );

        for (id, package) in [
            ("pkg-gforth", "gforth"),
            ("pkg-mongosh", "mongosh-bin"),
            ("pkg-scala", "scala3"),
            ("pkg-swift", "swift-bin"),
        ] {
            let install = buscar(&actions, id);
            assert_eq!(
                install.command,
                format!("paru -S --skipreview --noprovides --needed --noconfirm {package}")
            );
            assert_eq!(
                install.check_cmd.as_deref(),
                Some(match id {
                    "pkg-gforth" => "gforth",
                    "pkg-mongosh" => "mongosh",
                    "pkg-scala" => "scala3",
                    "pkg-swift" => "swift",
                    _ => unreachable!(),
                })
            );
            assert!(install.label.contains("AUR · paru"));
            assert_eq!(
                buscar(&actions, &format!("{id}-update")).command,
                install.command
            );
        }
        assert!(!actions
            .iter()
            .any(|action| action.id == "pkg-paru-languages"));
    }

    #[test]
    fn un_asistente_del_aur_fuera_de_arch_se_ignora() {
        // yay instalado en una Debian no significa nada: el AUR es de Arch.
        let actions = power_shell_actions("apt", false, Some("yay"), &t());
        assert!(!actions.iter().any(|a| a.id == "pkg-pwsh-aur"));
    }

    #[test]
    fn desinstalar_bash_no_lleva_respuesta_automatica_porque_medio_sistema_depende_de_el() {
        let actions = get_install_actions(
            &InstallContext {
                pkg_manager: Some("apt".to_string()),
                ..contexto("linux")
            },
            &t(),
        );
        assert_eq!(
            buscar(&actions, "pkg-bash-uninstall").command,
            "sudo apt remove bash"
        );
        // zsh no arrastra medio sistema: ahí sí se acepta por adelantado.
        assert_eq!(
            buscar(&actions, "pkg-zsh-uninstall").command,
            "sudo apt remove -y zsh"
        );
    }

    #[test]
    fn cada_distribucion_recibe_el_nombre_de_paquete_que_usa_su_gestor() {
        for (pm, java, docker) in [
            ("apt", "default-jdk", "docker.io"),
            ("dnf", "java-latest-openjdk-devel", "moby-engine"),
            ("pacman", "jdk-openjdk", "docker"),
            ("zypper", "java-openjdk-devel", "docker"),
            ("apk", "openjdk17-jdk", "docker"),
        ] {
            let actions = get_install_actions(
                &InstallContext {
                    pkg_manager: Some(pm.to_string()),
                    ..contexto("linux")
                },
                &t(),
            );
            assert!(
                buscar(&actions, "pkg-java").command.ends_with(java),
                "{pm}: se esperaba el paquete {java}"
            );
            assert!(
                buscar(&actions, "pkg-docker").command.contains(docker),
                "{pm}: se esperaba el paquete {docker}"
            );
        }
    }

    #[test]
    fn arch_usa_los_nombres_reales_de_los_paquetes() {
        let arch = get_install_actions(
            &InstallContext {
                pkg_manager: Some("pacman".to_string()),
                ..contexto("linux")
            },
            &t(),
        );
        assert_eq!(
            buscar(&arch, "pkg-gh").command,
            "sudo pacman -S --noconfirm github-cli"
        );
        assert_eq!(
            buscar(&arch, "pkg-ninja").command,
            "sudo pacman -S --noconfirm ninja"
        );
        assert_eq!(
            buscar(&arch, "pkg-clang-tidy").command,
            "sudo pacman -S --noconfirm clang"
        );
        assert_eq!(
            buscar(&arch, "pkg-redis-cli").command,
            "sudo pacman -S --noconfirm valkey"
        );
    }

    #[test]
    fn ubuntu_solo_ofrece_paquetes_que_apt_puede_instalar() {
        // Instalación real en Ubuntu 26.04 (WSL, 02-12): `guile` es virtual,
        // clang-tidy se llama así (no clang-tools-extra) y Deno, Bun, Dart,
        // sbt, Bazel, Julia, DuckDB y kubectl no están en sus repositorios.
        let apt = get_install_actions(
            &InstallContext {
                pkg_manager: Some("apt".to_string()),
                ..contexto("linux")
            },
            &t(),
        );
        assert!(buscar(&apt, "pkg-guile").command.ends_with(" guile-3.0"));
        // Debian y Ubuntu traen `clojure`, no `clj`: se detecta por `clojure`.
        let clojure = LINUX_TOOLS
            .iter()
            .find(|tool| tool.id == "pkg-clojure")
            .expect("pkg-clojure");
        assert_eq!(clojure.cmd, "clojure");
        assert!(clojure
            .verify
            .is_some_and(|verify| verify.contains("|| clojure -e")));
        assert!(buscar(&apt, "pkg-clang-tidy")
            .command
            .ends_with(" clang-tidy"));
        for id in [
            "pkg-deno",
            "pkg-bun",
            "pkg-dart",
            "pkg-sbt",
            "pkg-bazel",
            "pkg-julia",
            "pkg-duckdb",
            "pkg-kubectl",
        ] {
            assert!(
                !apt.iter().any(|action| action.id == id),
                "{id}: apt no lo tiene y no debe ofrecerse"
            );
        }
        // En los demás gestores siguen igual.
        let pacman = get_install_actions(
            &InstallContext {
                pkg_manager: Some("pacman".to_string()),
                ..contexto("linux")
            },
            &t(),
        );
        for (id, package) in [
            ("pkg-deno", "deno"),
            ("pkg-julia", "julia"),
            ("pkg-guile", "guile"),
            ("pkg-kubectl", "kubectl"),
        ] {
            assert!(
                buscar(&pacman, id)
                    .command
                    .ends_with(&format!(" {package}")),
                "{id}: pacman instala {package}"
            );
        }
    }

    #[test]
    fn instalar_docker_no_intenta_arrancar_el_servicio() {
        let actions = get_install_actions(
            &InstallContext {
                pkg_manager: Some("pacman".to_string()),
                ..contexto("linux")
            },
            &t(),
        );
        let docker = buscar(&actions, "pkg-docker");
        assert_eq!(docker.command, "sudo pacman -S --noconfirm docker");
        assert!(docker
            .hint
            .as_deref()
            .is_some_and(|hint| hint.contains("no arranca el daemon")));
    }

    #[test]
    fn un_gestor_de_paquetes_desconocido_cae_en_apt() {
        let actions = get_install_actions(
            &InstallContext {
                pkg_manager: Some("portage".to_string()),
                ..contexto("linux")
            },
            &t(),
        );
        assert_eq!(
            buscar(&actions, "pkg-git").command,
            "sudo apt install -y git"
        );
    }

    #[test]
    fn wine_en_debian_habilita_los_32_bits_antes_de_instalarse() {
        // La mayoria de .exe que alguien abre con Wine siguen siendo de 32 bits,
        // y sin la arquitectura i386 Wine los rechaza con un error que no dice
        // por que. Es la causa mas comun de "instale Wine y no funciona nada".
        let apt = get_install_actions(
            &InstallContext {
                pkg_manager: Some("apt".to_string()),
                ..contexto("linux")
            },
            &t(),
        );
        let wine = buscar(&apt, "pkg-wine");
        assert!(wine
            .command
            .starts_with("sudo dpkg --add-architecture i386"));
        assert!(wine.command.contains("wine32"));

        // En las demas familias el paquete de 32 bits viene resuelto.
        let pacman = get_install_actions(
            &InstallContext {
                pkg_manager: Some("pacman".to_string()),
                ..contexto("linux")
            },
            &t(),
        );
        assert_eq!(
            buscar(&pacman, "pkg-wine").command,
            "sudo pacman -S --noconfirm wine"
        );
    }

    #[test]
    fn winetricks_solo_se_ofrece_cuando_wine_ya_esta() {
        let actions = get_install_actions(&contexto("linux"), &t());
        let winetricks = buscar(&actions, "pkg-winetricks");
        assert_eq!(winetricks.requires_cmd.as_deref(), Some("wine"));
        assert_eq!(winetricks.check_cmd.as_deref(), Some("winetricks"));
    }

    #[test]
    fn sh_no_ofrece_instalarse_porque_no_es_un_paquete() {
        let actions = get_install_actions(&contexto("linux"), &t());
        let sh: Vec<&InstallAction> = actions
            .iter()
            .filter(|a| a.subgroup.as_deref() == Some("sh"))
            .collect();
        assert_eq!(sh.len(), 1);
        assert_eq!(sh[0].verb.as_deref(), Some("Versión"));
    }

    #[test]
    fn en_macos_el_ciclo_de_vida_pasa_entero_por_homebrew() {
        let actions = get_install_actions(&contexto("macos"), &t());
        assert_eq!(buscar(&actions, "brew-go").command, "brew install go");
        assert_eq!(
            buscar(&actions, "brew-go-update").command,
            "brew upgrade go"
        );
        assert_eq!(
            buscar(&actions, "brew-go-uninstall").command,
            "brew uninstall go"
        );
        // Sin remove_core, bash se desinstala como cualquier otro paquete.
        assert_eq!(
            buscar(&actions, "brew-bash-uninstall").command,
            "brew uninstall bash"
        );
    }

    #[test]
    fn los_visores_de_macos_conservan_el_prefijo_cask_del_paquete() {
        let actions = get_install_actions(&contexto("macos"), &t());
        assert_eq!(
            buscar(&actions, "viewer-code").command,
            "brew install --cask visual-studio-code"
        );
    }

    #[test]
    fn los_gestores_de_archivos_graficos_solo_aparecen_en_linux() {
        let linux = get_install_actions(&contexto("linux"), &t());
        assert!(linux.iter().any(|a| a.id == "viewer-files-dolphin"));
        for platform in ["windows", "macos"] {
            let actions = get_install_actions(&contexto(platform), &t());
            assert!(
                !actions.iter().any(|a| a.id.starts_with("viewer-files-")),
                "{platform} no necesita gestor de archivos: ya trae el suyo"
            );
        }
    }

    #[test]
    fn los_apartados_salen_en_el_orden_declarado_y_no_en_el_que_se_escribieron() {
        for platform in ["windows", "linux", "macos"] {
            let actions = get_install_actions(&contexto(platform), &t());
            let ranks: Vec<usize> = actions
                .iter()
                .map(|action| {
                    GROUP_ORDER
                        .iter()
                        .position(|group| *group == action.group)
                        .unwrap_or_else(|| {
                            panic!("{platform}: apartado '{}' no declarado", action.group)
                        })
                })
                .collect();
            assert!(
                ranks.windows(2).all(|par| par[0] <= par[1]),
                "{platform}: los apartados llegan desordenados"
            );
        }
    }

    #[test]
    fn dentro_de_un_apartado_se_respeta_el_orden_en_que_lo_escribio_el_catalogo() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let lenguajes: Vec<&str> = actions
            .iter()
            .filter(|a| {
                a.group == LANGUAGES_GROUP
                    && a.check_cmd.is_some()
                    // Las ayudas de un lenguaje ya instalado (pip, OTP de
                    // Erlang y pyreadline3 para el REPL de Python) van detrás
                    // de los lenguajes, en el orden en que se añaden.
                    && !matches!(a.id.as_str(), "pkg-python-pip" | "pkg-elixir-otp")
                    && !a.id.starts_with("tool-pyreadline3")
            })
            .map(|a| a.id.as_str())
            .collect();
        assert_eq!(lenguajes.first(), Some(&"winget-node"));
        // Kotlin va tras las herramientas de Chocolatey: ya no es una de ellas
        // (descarga oficial de JetBrains).
        assert_eq!(lenguajes.last(), Some(&"kotlin-install"));
    }

    #[test]
    fn el_catalogo_de_ecosistemas_cubre_las_familias_principales() {
        let esperados = [
            "Python · frameworks y librerías",
            "JavaScript / TypeScript · herramientas y frameworks",
            "Rust · frameworks y herramientas",
            "Go · frameworks y herramientas",
            "PHP · frameworks y herramientas",
            "Ruby · frameworks y herramientas",
            ".NET · herramientas y frameworks",
            "Elixir · frameworks y herramientas",
            "Dart / Flutter · herramientas y ecosistema",
            "Lua · frameworks y herramientas",
            "C / C++ · build y herramientas",
            "Haskell · herramientas y ecosistema",
            "PureScript / Elm · ecosistema funcional",
        ];

        for platform in ["windows", "linux", "macos"] {
            let actions = get_install_actions(&contexto(platform), &t());
            let subgroups: Vec<&str> = actions
                .iter()
                .filter(|action| action.group == FRAMEWORKS_GROUP)
                .filter_map(|action| action.subgroup.as_deref())
                .collect();
            for subgroup in esperados {
                assert!(
                    subgroups.contains(&subgroup),
                    "{platform}: falta el subgrupo de ecosistema '{subgroup}'"
                );
            }
            assert!(
                subgroups.len() >= 13,
                "{platform}: el catálogo de frameworks no tiene suficientes familias"
            );
        }
    }

    #[test]
    fn python_no_ofrece_frameworks_sin_declarar_la_capacidad_de_pip() {
        for platform in ["windows", "linux", "macos"] {
            let actions = get_install_actions(&contexto(platform), &t());
            assert_eq!(
                buscar(&actions, "framework-django").requires_cmd.as_deref(),
                Some(if platform == "windows" {
                    "module:python:pip"
                } else {
                    "module:python3:pip"
                })
            );
            let pip = buscar(&actions, "pkg-python-pip");
            assert_eq!(
                pip.check_cmd.as_deref(),
                Some(if platform == "windows" {
                    "module:python:pip"
                } else {
                    "module:python3:pip"
                })
            );
            assert_eq!(
                pip.requires_cmd.as_deref(),
                Some(if platform == "windows" {
                    "python"
                } else {
                    "python3"
                })
            );
        }
    }

    #[test]
    fn ninguna_orden_del_catalogo_de_windows_usa_comillas_simples_en_cmd() {
        // 28-11: `go install -tags 'postgres mysql sqlite3'` en una pestaña
        // cmd pasaba `'postgres` a Go. Las acciones que no van por PowerShell
        // se escriben tal cual en cmd, donde la comilla simple no agrupa.
        let actions = get_install_actions(&contexto("windows"), &t());
        let migrate = buscar(&actions, "framework-golang-migrate");
        assert!(migrate.command.contains("-tags postgres,mysql,sqlite3 "));
        // Dentro de comillas dobles la simple es un carácter más (el marcador
        // de pyreadline3); fuera de ellas, cmd no la entiende.
        let single_quote_outside_double = |command: &str| {
            let mut inside_double = false;
            command.chars().any(|character| {
                if character == '"' {
                    inside_double = !inside_double;
                }
                character == '\'' && !inside_double
            })
        };
        for action in actions
            .iter()
            .filter(|action| action.shell.as_deref() != Some("powershell"))
            .filter(|action| !action.command.contains("powershell"))
        {
            assert!(
                !single_quote_outside_double(&action.command),
                "{}: {}",
                action.id,
                action.command
            );
        }
    }

    /// 25-12: WinGet solo trae elan, y `lean` terminaba en error sin una versión
    /// elegida. Al quitarlo, sus versiones (3,6 GB cada una) quedaban atrás.
    #[test]
    fn lean_se_instala_con_una_version_y_se_quita_con_todas() {
        let mut actions = get_install_actions(&contexto("windows"), &t());
        let install = buscar(&actions, "winget-lean");
        assert!(install.command.contains("--id Lean.Elan"));
        assert!(install.command.ends_with(LEAN_TOOLCHAIN_SETUP));
        assert!(LEAN_TOOLCHAIN_SETUP.starts_with("if ($LASTEXITCODE -eq 0)"));
        assert!(LEAN_TOOLCHAIN_SETUP.contains("elan default stable"));
        assert!(LEAN_TOOLCHAIN_SETUP.contains("$env:ELAN_HOME"));
        let uninstall = buscar(&actions, "winget-lean-uninstall");
        let versions = uninstall.command.find("elan toolchain uninstall").unwrap();
        assert!(versions < uninstall.command.find("winget uninstall").unwrap());
        // Las demás se quitan solo con WinGet.
        actions.retain(|action| action.id != "winget-lean-uninstall");
        assert!(!actions
            .iter()
            .any(|action| action.command.contains("elan toolchain uninstall")));
    }

    /// 25-12: `sml '@SMLversion'` abría el REPL, y las órdenes siguientes de esa
    /// pestaña se escribían dentro de él.
    #[test]
    fn ver_la_version_de_standard_ml_no_deja_el_repl_abierto() {
        let actions = get_install_actions(&contexto("windows"), &t());
        assert_eq!(buscar(&actions, "winget-sml-version").command, "'' | sml");
    }

    #[test]
    fn lo_que_ejecuta_archivos_y_esta_en_winget_se_puede_instalar() {
        let actions = get_install_actions(&contexto("windows"), &t());
        for (program, id) in [
            ("xonsh", "winget-xonsh"),
            ("elvish", "winget-elvish"),
            ("sml", "winget-sml"),
            ("janet", "winget-janet"),
            ("raku", "winget-raku"),
            ("crystal", "winget-crystal"),
            ("lean", "winget-lean"),
            ("sclang", "winget-supercollider"),
        ] {
            assert!(installer_of(program, true).is_some(), "{program}");
            for suffix in ["", "-update", "-uninstall", "-version"] {
                let action = buscar(&actions, &format!("{id}{suffix}"));
                assert!(!action.command.is_empty(), "{id}{suffix}");
            }
            assert!(action_description(id).is_some(), "{id}");
        }
        // El instalador que anuncia el manifiesto de Gforth ya no existe (404).
        assert!(installer_of("gforth", true).is_none());
    }

    #[test]
    fn go_install_nombra_el_ejecutable_sin_el_sufijo_de_version() {
        assert_eq!(
            go_binary_name("github.com/goreleaser/goreleaser/v2"),
            Some("goreleaser")
        );
        assert_eq!(
            go_binary_name("github.com/golang-migrate/migrate/v4/cmd/migrate"),
            Some("migrate")
        );
        assert_eq!(go_binary_name("golang.org/x/tools/gopls"), Some("gopls"));
        assert_eq!(go_binary_name("example.com/v2"), Some("example.com"));
        assert_eq!(go_binary_name("github.com/a/vtool"), Some("vtool"));
        let actions = get_install_actions(&contexto("windows"), &t());
        assert_eq!(
            buscar(&actions, "framework-goreleaser")
                .check_cmd
                .as_deref(),
            Some("ecosystem:path|go|goreleaser")
        );
    }

    #[test]
    fn swift_deja_mimalloc_sin_redireccion_al_instalar() {
        // 28-11: `swift --version` salía con 0xC0000142 en Windows 11 24H2.
        let actions = get_install_actions(&contexto("windows"), &t());
        let swift = buscar(&actions, "winget-swift");
        assert!(swift.command.contains("Swift.Toolchain"));
        assert!(
            swift.command.ends_with(SWIFT_MIMALLOC_SETUP),
            "{}",
            swift.command
        );
        assert!(SWIFT_MIMALLOC_SETUP
            .contains("SetEnvironmentVariable('MIMALLOC_DISABLE_REDIRECT', '1', 'User')"));
    }

    #[test]
    fn cabal_trae_el_indice_de_hackage_antes_de_instalar() {
        // 28-11: «The package list for 'hackage.haskell.org' does not exist».
        let actions = get_install_actions(&contexto("windows"), &t());
        let hlint = buscar(&actions, "framework-cabal-hlint");
        // 29-11: en Windows, además, su carpeta de programas va al PATH (hlint
        // quedaba en C:\cabal\bin, fuera del PATH) y «Actualizar» puede pisar
        // el ejecutable ya instalado.
        assert_eq!(
            hlint.command,
            format!("cabal update && cabal install --overwrite-policy=always hlint{CABAL_INSTALLDIR_ON_PATH}")
        );
        assert_eq!(
            hlint.check_cmd.as_deref(),
            Some("ecosystem:cabal|cabal|hlint")
        );
        assert_eq!(hlint.requires_cmd.as_deref(), Some("cabal"));
        assert_eq!(
            buscar(&actions, "framework-cabal-hlint-update").command,
            hlint.command
        );
        assert!(CABAL_INSTALLDIR_ON_PATH.contains("cabal path --installdir"));
        // Por cmd: nada que cmd pueda expandir o cortar dentro de la orden.
        assert!(!CABAL_INSTALLDIR_ON_PATH.contains('%'));
        assert_eq!(CABAL_INSTALLDIR_ON_PATH.matches('"').count(), 2);
        let linux = get_install_actions(&contexto("linux"), &t());
        assert_eq!(
            buscar(&linux, "framework-cabal-hlint").command,
            "cabal update && cabal install --overwrite-policy=always hlint"
        );
    }

    #[cfg(windows)]
    #[test]
    fn la_carpeta_de_cabal_al_path_es_powershell_valido() {
        let script = CABAL_INSTALLDIR_ON_PATH
            .split_once("-Command \"")
            .unwrap()
            .1
            .trim_end_matches('"');
        let output = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &format!("$null = [ScriptBlock]::Create(@'\n{script}\n'@); 'ok'"),
            ])
            .output()
            .unwrap();
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("ok"),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn hls_en_windows_viene_ya_compilado_de_ghcup() {
        // 29-11: `cabal install haskell-language-server` fallaba con Cabal-7125
        // (rutas de más de 260 caracteres en sus datos de prueba).
        let windows = get_install_actions(&contexto("windows"), &t());
        let hls = buscar(&windows, "framework-cabal-hls");
        assert_eq!(hls.command, "ghcup install hls");
        assert_eq!(hls.check_cmd.as_deref(), Some(GHCUP_HLS_DETECT));
        assert_eq!(hls.requires_cmd.as_deref(), Some("ghcup"));
        let update = buscar(&windows, "framework-cabal-hls-update");
        assert_eq!(update.command, "ghcup install hls");
        assert_eq!(update.requires_cmd.as_deref(), Some(GHCUP_HLS_DETECT));
        // Se quita con GHCup, como se puso (15-12: «pon y quita»).
        let remove = buscar(&windows, "framework-cabal-hls-uninstall");
        assert_eq!(remove.command, GHCUP_HLS_REMOVE);
        assert_eq!(remove.shell.as_deref(), Some("powershell"));
        assert_eq!(remove.requires_cmd.as_deref(), Some(GHCUP_HLS_DETECT));
        let linux = get_install_actions(&contexto("linux"), &t());
        assert_eq!(
            buscar(&linux, "framework-cabal-hls").command,
            "cabal update && cabal install --overwrite-policy=always haskell-language-server"
        );
    }

    #[cfg(windows)]
    #[test]
    fn la_sonda_de_hls_es_powershell_valido() {
        let script = GHCUP_HLS_DETECT.strip_prefix("powershell:").unwrap();
        let output = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &format!("$null = [ScriptBlock]::Create(@'\n{script}\n'@); 'ok'"),
            ])
            .output()
            .unwrap();
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("ok"),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn las_herramientas_de_dotnet_van_sin_pines_con_el_sdk_10() {
        // 29-11: con el SDK 8, dotnet-ef 11, CSharpier 1.4, Paket 12 y ASP.NET
        // Code Generator 10 fallaban con «DotnetToolSettings.xml no se
        // encontró en el paquete»; con el SDK 10, las últimas valen todas.
        let actions = get_install_actions(&contexto("windows"), &t());
        for (id, package) in [
            ("framework-dotnet-ef", "dotnet-ef"),
            (
                "framework-aspnet-codegenerator",
                "dotnet-aspnet-codegenerator",
            ),
            ("framework-csharpier", "csharpier"),
            ("framework-nswag", "NSwag.ConsoleCore"),
            ("framework-paket", "paket"),
        ] {
            let install = buscar(&actions, id);
            assert_eq!(
                install.command,
                format!("dotnet tool install --global {package}")
            );
            assert_eq!(
                install.subgroup.as_deref(),
                Some(".NET · herramientas y frameworks")
            );
            assert_eq!(install.requires_cmd.as_deref(), Some("dotnet"));
            let probe = format!("ecosystem:dotnet|dotnet|{package}");
            assert_eq!(install.check_cmd.as_deref(), Some(probe.as_str()));
            assert_eq!(
                buscar(&actions, &format!("{id}-update")).command,
                format!("dotnet tool update --global {package}")
            );
            assert_eq!(
                buscar(&actions, &format!("{id}-uninstall")).command,
                format!("dotnet tool uninstall --global {package}")
            );
        }
        // En ningún sitio queda una versión fijada.
        assert!(!actions
            .iter()
            .any(|action| action.command.starts_with("dotnet tool")
                && action.command.contains("--version")));
    }

    #[test]
    fn mix_instala_sin_preguntar_y_su_sonda_ignora_las_opciones() {
        // 28-11: Phoenix se quedó esperando «Do you trust…? [Yn]».
        let actions = get_install_actions(&contexto("windows"), &t());
        for (id, package) in [
            ("framework-phoenix", "phx_new"),
            ("framework-credo", "credo"),
            ("framework-ex-doc", "ex_doc"),
            ("framework-nerves", "nerves_bootstrap"),
        ] {
            let action = buscar(&actions, id);
            assert!(
                action.command.ends_with(" --force"),
                "{id}: {}",
                action.command
            );
            assert_eq!(
                action.check_cmd.as_deref(),
                Some(format!("ecosystem:mix|mix|{package}").as_str()),
                "{id}"
            );
        }
    }

    #[test]
    fn el_sdk_de_dotnet_no_se_da_por_instalado_con_solo_los_runtimes() {
        // 28-11: con los runtimes de .NET y sin SDK, `winget-dotnet` salía
        // instalado y las herramientas de dotnet fallaban.
        let actions = get_install_actions(&contexto("windows"), &t());
        let dotnet = buscar(&actions, "winget-dotnet");
        assert_eq!(dotnet.check_cmd.as_deref(), Some(DOTNET_SDK_DETECT));
        assert!(DOTNET_SDK_DETECT.contains("--list-sdks"));
        // 29-11: el 10 o posterior, el que piden las herramientas del catálogo.
        assert!(dotnet.command.contains("Microsoft.DotNet.SDK.10"));
        assert!(DOTNET_SDK_DETECT.contains("-ge 10"));
        let linux = get_install_actions(&contexto("linux"), &t());
        assert!(buscar(&linux, "pkg-dotnet-sdk")
            .command
            .contains("dotnet-sdk-10.0"));
    }

    #[cfg(windows)]
    #[test]
    fn la_sonda_del_sdk_de_dotnet_es_powershell_valido() {
        let script = DOTNET_SDK_DETECT.strip_prefix("powershell:").unwrap();
        let output = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &format!("$null = [ScriptBlock]::Create(@'\n{script}\n'@); 'ok'"),
            ])
            .output()
            .unwrap();
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("ok"),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn diesel_en_windows_no_pide_las_bibliotecas_de_mysql_ni_postgres() {
        // 28-11: «Did not find a compatible version of libmysqlclient».
        let windows = get_install_actions(&contexto("windows"), &t());
        let diesel = buscar(&windows, "framework-diesel-cli");
        assert!(diesel.command.contains(
            "cargo install --verbose diesel_cli --no-default-features --features sqlite-bundled"
        ));
        assert!(diesel
            .hint
            .as_deref()
            .unwrap_or_default()
            .contains("PQ_LIB_DIR"));
        let linux = get_install_actions(&contexto("linux"), &t());
        assert!(!buscar(&linux, "framework-diesel-cli")
            .command
            .contains("--no-default-features"));
    }

    #[test]
    fn los_frameworks_declaran_su_sonda_y_ciclo_de_vida() {
        let actions = get_install_actions(&contexto("linux"), &t());
        let django = buscar(&actions, "framework-django");
        assert_eq!(
            django.check_cmd.as_deref(),
            Some("ecosystem:pip|python3|django")
        );
        assert_eq!(
            buscar(&actions, "framework-django-update")
                .requires_cmd
                .as_deref(),
            django.check_cmd.as_deref()
        );
        assert_eq!(
            buscar(&actions, "framework-django-uninstall")
                .requires_cmd
                .as_deref(),
            django.check_cmd.as_deref()
        );

        let vite = buscar(&actions, "framework-vite");
        assert_eq!(vite.check_cmd.as_deref(), Some("ecosystem:npm|npm|vite"));
        assert!(actions.iter().any(|action| {
            action.id == "framework-vite-update"
                && action.verb.as_deref() == Some("Actualizar")
                && action.requires_cmd.as_deref() == vite.check_cmd.as_deref()
        }));
    }

    #[test]
    fn los_frameworks_conservan_un_hijo_estable_dentro_de_su_ecosistema() {
        let actions = get_install_actions(&contexto("windows"), &t());
        for id in [
            "framework-django",
            "framework-django-update",
            "framework-paket",
        ] {
            let action = buscar(&actions, id);
            assert!(action.subgroup.is_some(), "{id} perdió el ecosistema padre");
            assert!(
                action.subgroup_item.is_some(),
                "{id} perdió su categoría hija"
            );
        }
        assert_eq!(
            buscar(&actions, "framework-django")
                .subgroup_item
                .as_deref(),
            Some("Django")
        );
        assert_eq!(
            buscar(&actions, "framework-paket").subgroup_item.as_deref(),
            Some("Paket")
        );
        assert_eq!(
            buscar(&actions, "framework-django-update")
                .subgroup_item
                .as_deref(),
            Some("Django")
        );
    }

    #[test]
    fn todas_las_acciones_de_frameworks_conservan_su_categoria_padre() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let frameworks: Vec<&InstallAction> = actions
            .iter()
            .filter(|action| action.group == FRAMEWORKS_GROUP)
            .collect();
        assert!(frameworks.len() >= 100, "faltan frameworks en el catálogo");
        assert!(frameworks.iter().all(|action| action.subgroup.is_some()));
        for subgroup in [
            "Python · frameworks y librerías",
            "JavaScript / TypeScript · herramientas y frameworks",
            ".NET · herramientas y frameworks",
            "Rust · frameworks y herramientas",
        ] {
            assert!(
                frameworks
                    .iter()
                    .any(|action| action.subgroup.as_deref() == Some(subgroup)),
                "falta el padre de frameworks '{subgroup}'"
            );
        }
    }

    #[test]
    fn pip_usa_el_paquete_de_la_distribucion_y_no_un_nombre_generico() {
        for (pm, expected) in [
            ("apt", "python3-pip"),
            ("dnf", "python3-pip"),
            ("pacman", "python-pip"),
            ("zypper", "python3-pip"),
            ("apk", "py3-pip"),
        ] {
            let actions = get_install_actions(
                &InstallContext {
                    pkg_manager: Some(pm.to_string()),
                    ..contexto("linux")
                },
                &t(),
            );
            assert!(
                buscar(&actions, "pkg-python-pip")
                    .command
                    .contains(expected),
                "{pm}: se esperaba el paquete {expected}"
            );
        }
    }

    #[test]
    fn cada_programa_que_se_ofrece_tiene_su_accion_en_el_catalogo() {
        let actions = get_install_actions(&contexto("windows"), &t());
        for (program, _, id) in WINDOWS_PROVIDED {
            // Cada programa, una vez y sin tapar a una herramienta de la tabla.
            assert_eq!(
                installer_of(program, true).map(|(_, id)| id),
                Some(*id),
                "{program}"
            );
            assert!(
                !WINDOWS_TOOLS.iter().any(|tool| tool.cmd == *program),
                "{program} ya está en WINDOWS_TOOLS"
            );
            buscar(&actions, id);
        }
        for tool in WINDOWS_TOOLS.iter().filter(|tool| !tool.cmd.is_empty()) {
            let program = tool.cmd.trim_end_matches(".exe");
            assert!(installer_of(program, true).is_some(), "{program}");
        }
        assert_eq!(installer_of("no-existe", true), None);
        assert_eq!(installer_of("julia", false), Some(("Julia", "pkg-julia")));
    }

    #[test]
    fn elixir_comprueba_public_key_antes_de_ofrecer_herramientas_hex() {
        for platform in ["windows", "linux", "macos"] {
            let actions = get_install_actions(&contexto(platform), &t());
            assert_eq!(
                buscar(&actions, "framework-credo").requires_cmd.as_deref(),
                Some("elixir:public_key")
            );
            assert_eq!(
                buscar(&actions, "pkg-elixir-otp").check_cmd.as_deref(),
                Some("elixir:public_key")
            );
            assert_eq!(
                buscar(&actions, "pkg-elixir-otp").requires_cmd.as_deref(),
                Some("elixir")
            );
        }
    }

    #[test]
    fn windows_y_linux_mantienen_la_misma_matriz_de_frameworks() {
        use std::collections::BTreeMap;

        let counts = |platform: &str| {
            get_install_actions(&contexto(platform), &t())
                .into_iter()
                .filter(|action| action.group == FRAMEWORKS_GROUP && action.verb.is_none())
                .fold(BTreeMap::<String, usize>::new(), |mut counts, action| {
                    *counts
                        .entry(action.subgroup.unwrap_or_default())
                        .or_default() += 1;
                    counts
                })
        };

        let windows = counts("windows");
        let linux = counts("linux");
        assert_eq!(windows, linux);
        assert_eq!(windows.values().sum::<usize>(), 227);
        assert_eq!(windows.len(), 13);
    }

    #[test]
    fn windows_y_linux_comparten_las_utilidades_de_desarrollo_portables() {
        let windows = get_install_actions(&contexto("windows"), &t());
        let linux = get_install_actions(&contexto("linux"), &t());
        for (windows_id, linux_id) in [
            ("winget-git-lfs", "pkg-git-lfs"),
            ("winget-gh", "pkg-gh"),
            ("winget-ripgrep", "pkg-ripgrep"),
            ("winget-fzf", "pkg-fzf"),
            ("winget-eza", "pkg-eza"),
            ("winget-just", "pkg-just"),
            ("winget-podman", "pkg-podman"),
        ] {
            let windows_action = buscar(&windows, windows_id);
            let linux_action = buscar(&linux, linux_id);
            assert_eq!(
                windows_action.description, linux_action.description,
                "{windows_id}/{linux_id}: finalidad cruzada distinta"
            );
        }
    }

    #[test]
    fn windows_mantiene_un_catalogo_amplio_sin_reducirse_a_lenguajes_basicos() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let installables = actions
            .iter()
            .filter(|action| action.check_cmd.is_some())
            .map(|action| action.id.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        assert!(
            installables.len() >= 300,
            "el catálogo Windows se redujo a {} instalaciones",
            installables.len()
        );
        for id in [
            "winget-autohotkey",
            "windows-msys2-toolchain",
            "windows-msys2-ocaml",
            "windows-ghcup",
            "choco-elixir",
            "winget-podman",
            "winget-terraform",
        ] {
            assert!(
                installables.contains(id),
                "falta la familia representativa {id}"
            );
        }
    }

    #[test]
    fn auditoria_lo_que_se_pone_se_puede_quitar() {
        let mut huecos = Vec::new();
        for platform in ["windows", "linux", "macos"] {
            let context = InstallContext {
                wsl: (platform == "windows").then(|| WslContext {
                    available: true,
                    installed: vec![distro("Ubuntu", "apt")],
                    online: vec![OnlineDistro {
                        name: "Debian".to_string(),
                        friendly_name: "Debian GNU/Linux".to_string(),
                    }],
                }),
                pkg_manager: (platform == "linux").then(|| "apt".to_string()),
                ..contexto(platform)
            };
            let actions = get_install_actions(&context, &t());
            if platform == "windows" {
                let quitar = buscar(&actions, "wsl-ubuntu-unregister");
                assert_eq!(quitar.command, "wsl.exe --unregister 'Ubuntu'");
                assert_eq!(quitar.verb.as_deref(), Some("Desinstalar"));
                let desactivar = buscar(&actions, "wsl-disable");
                assert!(desactivar
                    .command
                    .contains("Microsoft-Windows-Subsystem-Linux"));
                assert!(desactivar.admin);
                for id in [
                    "windows-hyperv-disable",
                    "windows-vmp-disable",
                    "windows-sandbox-disable",
                ] {
                    assert!(
                        buscar(&actions, id)
                            .command
                            .contains("Disable-WindowsOptionalFeature"),
                        "{id}"
                    );
                }
                assert!(buscar(&actions, "windows-ghcup-uninstall")
                    .command
                    .contains("& $path nuke"));
                let go = buscar(&actions, "framework-gopls-uninstall");
                assert_eq!(go.shell.as_deref(), Some("powershell"));
                assert!(go.command.contains("go env GOBIN") && go.command.contains("'gopls'"));
                assert_eq!(
                    buscar(&actions, "framework-phoenix-uninstall").command,
                    "mix archive.uninstall phx_new --force"
                );
                assert_eq!(
                    buscar(&actions, "framework-credo-uninstall").command,
                    "mix escript.uninstall credo --force"
                );
                assert!(buscar(&actions, "framework-cabal-hls-uninstall")
                    .command
                    .contains("rm hls"));
                assert!(buscar(&actions, "editor-zed-win-uninstall")
                    .command
                    .contains("ZedIndustries.Zed"));
            }
            if platform == "linux" {
                let go = buscar(&actions, "framework-gopls-uninstall");
                assert!(go.shell.is_none());
                assert!(go.command.starts_with("sh -c '") && go.command.contains("/gopls;"));
                let hls = buscar(&actions, "framework-cabal-hls-uninstall");
                assert!(hls.command.contains("/haskell-language-server*;"));
                assert_eq!(
                    buscar(&actions, "editor-helix-uninstall").command,
                    "sudo apt remove -y helix"
                );
            }
            for action in &actions {
                let pone = matches!(
                    action.verb.as_deref(),
                    None | Some("Instalar") | Some("Activar")
                ) && (action.check_cmd.is_some() || action.installed == Some(false));
                // Dentro de una distro, la sonda decide: lo que falta trae
                // «Instalar» y lo que está, «Desinstalar» (lo prueba
                // `wsl_tool_actions`); aquí la distro de prueba no tiene nada.
                let dentro_de_una_distro = action.id.starts_with("wsl-")
                    && action.installed == Some(false)
                    && action.subgroup.as_deref() != Some("Distribuciones disponibles");
                // Una distro instalada pasa a su propio apartado, con su
                // «Desinstalar» (`wsl --unregister`): se comprueba con Ubuntu.
                let distro_disponible = action.id.starts_with("wsl-distro-");
                // Preparar OTP instala la parte de Erlang que necesita Mix: se
                // va con Erlang/Elixir, no por separado (quitarla rompería Elixir).
                let dependencia = action.id == "pkg-elixir-otp";
                if !pone || dentro_de_una_distro || distro_disponible || dependencia {
                    continue;
                }
                let quita = actions.iter().any(|other| {
                    other.subgroup == action.subgroup
                        && other.group == action.group
                        && (action.subgroup_item.is_none()
                            || other.subgroup_item == action.subgroup_item)
                        && matches!(
                            other.verb.as_deref(),
                            Some("Desinstalar") | Some("Desactivar")
                        )
                });
                if !quita {
                    huecos.push(format!(
                        "{platform}: {} [{} › {}]",
                        action.id,
                        action.group,
                        action.subgroup.as_deref().unwrap_or("-")
                    ));
                }
            }
        }
        assert!(
            huecos.is_empty(),
            "{} sin quitar:\n{}",
            huecos.len(),
            huecos.join("\n")
        );
    }

    #[test]
    fn una_accion_sin_apartado_lo_deduce_de_cualquier_tramo_de_su_id() {
        // Con startsWith, "pkg-docker-update" caía en "Sistema y herramientas"
        // y Docker aparecía a la vez ahí y en su propio apartado.
        let deducido = |id: &str| default_group(InstallAction::new(id, "", "")).group;
        assert_eq!(deducido("pkg-docker-update"), DOCKER_GROUP);
        assert_eq!(deducido("pkg-adb-uninstall"), ADB_GROUP);
        assert_eq!(deducido("winget-ssh"), SSH_GROUP);
        assert_eq!(deducido("winget-upgrade"), UPDATES_GROUP);
        assert_eq!(deducido("git-pull-projects"), UPDATES_GROUP);
        assert_eq!(deducido("algo-suelto"), TOOLS_GROUP);
    }

    #[test]
    fn una_accion_con_apartado_propio_conserva_el_suyo_dentro_de_un_plegable() {
        // El apartado de docker-check es Docker aunque se meta en el bloque de
        // otro grupo: el spread del original iba después a propósito.
        let actions = in_subgroup("Otro", "Plegable", vec![docker_check_action()]);
        assert_eq!(actions[0].group, DOCKER_GROUP);
        assert_eq!(actions[0].subgroup.as_deref(), Some("Plegable"));
    }

    #[test]
    fn ninguna_accion_repite_identificador_en_la_misma_plataforma() {
        for platform in ["windows", "linux", "macos"] {
            let actions = get_install_actions(&contexto(platform), &t());
            let mut ids: Vec<&str> = actions.iter().map(|a| a.id.as_str()).collect();
            ids.sort_unstable();
            let total = ids.len();
            ids.dedup();
            assert_eq!(
                total,
                ids.len(),
                "{platform}: hay identificadores repetidos"
            );
        }
    }

    #[test]
    fn toda_accion_llega_con_id_etiqueta_comando_y_apartado() {
        for platform in ["windows", "linux", "macos"] {
            for action in get_install_actions(&contexto(platform), &t()) {
                assert!(!action.id.is_empty(), "{platform}: accion sin id");
                assert!(
                    !action.label.is_empty(),
                    "{platform}: {} sin etiqueta",
                    action.id
                );
                assert!(
                    !action.command.is_empty(),
                    "{platform}: {} sin comando",
                    action.id
                );
                assert!(
                    !action.group.is_empty(),
                    "{platform}: {} sin apartado",
                    action.id
                );
            }
        }
    }

    #[test]
    fn los_ids_a_los_que_apunta_la_sugerencia_de_comando_no_encontrado_siguen_existiendo() {
        // command_not_found y file_viewers referencian estos ids: cambiarlos
        // rompe la sugerencia sin que falle nada más.
        let windows = get_install_actions(&contexto("windows"), &t());
        for id in [
            "winget-git",
            "winget-git-lfs",
            "winget-gh",
            "winget-ripgrep",
            "winget-fzf",
            "winget-eza",
            "winget-just",
            "winget-podman",
            "winget-node",
            "adb-install",
            "viewer-code",
        ] {
            assert!(windows.iter().any(|a| a.id == id), "falta {id} en Windows");
        }
        let linux = get_install_actions(&contexto("linux"), &t());
        for id in [
            "pkg-git",
            "pkg-git-lfs",
            "pkg-gh",
            "pkg-ripgrep",
            "pkg-fzf",
            "pkg-eza",
            "pkg-just",
            "pkg-podman",
            "pkg-node",
            "pkg-pwsh",
            "pkg-wine",
            "viewer-image",
        ] {
            assert!(linux.iter().any(|a| a.id == id), "falta {id} en Linux");
        }
    }

    #[test]
    fn actualizar_los_repositorios_clonados_nunca_reescribe_historia() {
        let windows = git_pull_projects_action("C:\\Proyectos");
        let posix = git_pull_projects_posix_action("/home/yo/Proyectos");
        assert!(windows.command.contains("-Depth 2"));
        for action in [&windows, &posix] {
            assert!(action.command.contains("pull --ff-only"));
            assert!(!action.command.contains("--force"));
            assert!(!action.command.contains("reset"));
            assert_eq!(action.requires_cmd.as_deref(), Some("git"));
        }
    }

    #[test]
    fn el_catalogo_se_traduce_al_generarlo_sin_cambiar_ids_ni_comandos() {
        let espanol = get_install_actions(&contexto("windows"), &Translator::new("es"));
        let ingles = get_install_actions(&contexto("windows"), &Translator::new("en"));
        assert_eq!(espanol.len(), ingles.len());
        for (es, en) in espanol.iter().zip(ingles.iter()) {
            assert_eq!(es.id, en.id);
            assert_eq!(es.command, en.command);
            assert_eq!(es.group, en.group);
        }
        assert_eq!(buscar(&espanol, "winget-go").label, "Instalar Go (winget)");
        assert_eq!(buscar(&ingles, "winget-go").label, "Install Go (winget)");
    }

    /// Las palabras que están en los textos en español y en ninguno en inglés
    /// delatan lo que falta por traducir, como en el recorrido visual; aquí,
    /// con los catálogos de los tres sistemas.
    #[test]
    fn en_ingles_ninguna_accion_se_queda_con_palabras_en_espanol() {
        use std::collections::BTreeSet;
        let catalog =
            |text: &str| -> BTreeMap<String, String> { serde_json::from_str(text).unwrap() };
        let words = |text: &str| -> Vec<String> {
            text.to_lowercase()
                .split(|c: char| !c.is_alphabetic())
                .filter(|word| word.chars().count() >= 4)
                .map(str::to_string)
                .collect()
        };
        let es = catalog(include_str!("../../locales/es.json"));
        let en = catalog(include_str!("../../locales/en.json"));
        let english: BTreeSet<String> = (en.values().chain(ENGLISH_PHRASES.values()))
            .flat_map(|text| words(text))
            .collect();
        let spanish: BTreeSet<String> = (es.values().chain(ENGLISH_PHRASES.keys()))
            .flat_map(|text| words(text))
            .filter(|word| !english.contains(word))
            .collect();
        let mut left = BTreeSet::new();
        let full = InstalledDistro {
            tools: LINUX_TOOLS
                .iter()
                .map(|tool| tool.cmd.to_string())
                .collect(),
            ..distro("Ubuntu", "apt")
        };
        let with_wsl = |installed| InstallContext {
            wsl: Some(WslContext {
                available: true,
                installed: vec![installed],
                online: vec![],
            }),
            ..contexto("windows")
        };
        for context in [
            with_wsl(full),
            with_wsl(distro("Debian", "apt")),
            linux_con("apt"),
            contexto("macos"),
        ] {
            for action in get_install_actions(&context, &Translator::new("en")) {
                let action = action.translated("en");
                let texts = [
                    Some(action.label),
                    action.short_label,
                    action.verb,
                    action.subgroup,
                    action.subgroup_item,
                    action.subgroup_description,
                    action.hint,
                    action.description,
                    action.done,
                ];
                left.extend(texts.into_iter().flatten().filter(|text| {
                    text.contains(['á', 'é', 'í', 'ó', 'ú', 'ñ', '¿', '¡'])
                        || words(text).iter().any(|word| spanish.contains(word))
                }));
            }
        }
        assert!(left.is_empty(), "siguen en español: {left:#?}");
    }

    #[test]
    fn ninguna_etiqueta_traducida_deja_un_parametro_sin_resolver() {
        for language in ["es", "en"] {
            let t = Translator::new(language);
            for platform in ["windows", "linux", "macos"] {
                for action in get_install_actions(&contexto(platform), &t) {
                    for texto in [Some(&action.label), action.short_label.as_ref()]
                        .into_iter()
                        .flatten()
                    {
                        assert!(
                            !texto.contains('{'),
                            "{language}/{platform}: '{texto}' ({}) tiene un hueco sin rellenar",
                            action.id
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn la_traduccion_por_id_alcanza_a_las_acciones_escritas_a_mano() {
        // Las etiquetas que no salen de un patrón no las traduce el generador:
        // se traducen aquí, por el id estable de la acción.
        let actions = get_install_actions(&contexto("windows"), &Translator::new("en"));
        let adb = buscar(&actions, "adb-check").translated("en");
        assert_eq!(adb.label, "Show connected ADB devices");
        assert_eq!(adb.verb.as_deref(), Some("View"));
        assert_eq!(adb.group_key, Some("group.android".to_string()));
    }

    /// «Volver a la PSReadLine de Windows» decía «Elimina la herramienta del
    /// sistema»: la ayuda genérica tapaba la suya (26-12).
    /// Con la interfaz en inglés, «No está instalado» o «se salta» salían en
    /// español en la terminal: eran texto fijo dentro de la orden.
    #[test]
    fn lo_que_escriben_las_ordenes_tambien_se_traduce() {
        let quotes = |text: &str| -> String {
            text.chars()
                .filter(|c| {
                    matches!(
                        c,
                        '\'' | '"' | '`' | ';' | '|' | '&' | '$' | '{' | '}' | '%'
                    )
                })
                .collect()
        };
        for (spanish, english) in COMMAND_MESSAGES.iter() {
            assert_eq!(
                quotes(spanish),
                quotes(english),
                "cambia la orden: {spanish}"
            );
            assert_eq!(
                spanish.starts_with(' '),
                english.starts_with(' '),
                "{spanish}"
            );
            assert_eq!(spanish.ends_with(' '), english.ends_with(' '), "{spanish}");
        }
        let leftover = regex::Regex::new(
            r"(?i).{0,40}([áéíóúñ¿¡]|(^|[^\w./\\-])(el|los|las|con|para|del|se|que|esta|una|desde|cuando|codigo)([^\w./\\:-]|$)).{0,40}",
        )
        .unwrap();
        let mut missing = std::collections::BTreeSet::new();
        for platform in ["windows", "linux", "macos"] {
            for action in get_install_actions(&contexto(platform), &Translator::new("en")) {
                assert_eq!(
                    action.translated("es").command,
                    action.command,
                    "{}",
                    action.id
                );
                let command = action.translated("fr").command;
                if let Some(text) = leftover.find(&command) {
                    missing.insert(format!("{platform} {}: {}", action.id, text.as_str()));
                }
            }
        }
        assert!(
            missing.is_empty(),
            "sin traducir en commands-en.json: {missing:#?}"
        );
    }

    #[test]
    fn cada_ayuda_es_la_suya_y_esta_traducida() {
        let generic =
            |language: &str| crate::i18n::translate(language, "action.uninstall.hint", &[], "");
        let (generic_es, generic_en) = (generic("es"), generic("en"));
        let mut missing = std::collections::BTreeSet::new();
        for platform in ["windows", "linux", "macos"] {
            let spanish = get_install_actions(&contexto(platform), &Translator::new("es"));
            let english = get_install_actions(&contexto(platform), &Translator::new("en"));
            for (es, en) in spanish.iter().zip(&english) {
                let shown = (es.translated("es"), en.translated("en"));
                for (name, own, es, en) in [
                    ("hint", &es.hint, shown.0.hint, shown.1.hint),
                    (
                        "description",
                        &es.description,
                        shown.0.description,
                        shown.1.description,
                    ),
                    (
                        "label",
                        &Some(es.label.clone()),
                        Some(shown.0.label),
                        Some(shown.1.label),
                    ),
                    (
                        "shortLabel",
                        &es.short_label,
                        shown.0.short_label,
                        shown.1.short_label,
                    ),
                    ("subgroup", &es.subgroup, shown.0.subgroup, shown.1.subgroup),
                    (
                        "subgroupDescription",
                        &es.subgroup_description,
                        shown.0.subgroup_description,
                        shown.1.subgroup_description,
                    ),
                    (
                        "subgroupItem",
                        &es.subgroup_item,
                        shown.0.subgroup_item,
                        shown.1.subgroup_item,
                    ),
                ] {
                    let Some(own) = own.as_ref().filter(|own| **own != generic_es) else {
                        continue;
                    };
                    assert_ne!(
                        es.as_deref(),
                        Some(generic_es.as_str()),
                        "{platform}: {own}"
                    );
                    let en = en.unwrap_or_default();
                    // Palabras que solo salen si algo se ha quedado a medias.
                    let leftover = en.split([' ', '(', ')', '.', ',']).any(|word| {
                        [
                            "de", "la", "el", "los", "las", "con", "para", "y", "del", "versión",
                            "código", "descarga",
                        ]
                        .contains(&word.to_lowercase().as_str())
                    });
                    if leftover || en == generic_en {
                        missing.insert(format!("{name} | {own} => {en}"));
                    }
                }
            }
        }
        assert!(
            missing.is_empty(),
            "{} textos sin traducir:\n{}",
            missing.len(),
            missing.into_iter().collect::<Vec<_>>().join("\n")
        );
    }

    #[test]
    fn las_cabeceras_plegables_de_wsl_no_se_quedan_en_espanol() {
        for (raw, expected) in [
            ("WSL (plataforma)", "WSL (platform)"),
            ("Distribuciones disponibles", "Available distributions"),
        ] {
            let action = InstallAction::new("wsl-test", "Acción", "comando")
                .group(WSL_GROUP)
                .subgroup(raw)
                .translated("en");
            assert_eq!(action.subgroup.as_deref(), Some(expected));
        }
    }

    #[test]
    fn las_etiquetas_y_ayudas_dinamicas_del_panel_se_traducen() {
        let french = Translator::new("fr");
        let context = InstallContext {
            wsl: Some(WslContext {
                available: true,
                installed: vec![distro("Ubuntu", "apt")],
                online: vec![OnlineDistro {
                    name: "Debian".to_string(),
                    friendly_name: "Debian GNU/Linux".to_string(),
                }],
            }),
            ..contexto("windows")
        };
        let actions = get_install_actions(&context, &french);

        let online = buscar(&actions, "wsl-distro-debian");
        assert_eq!(online.label, "Installer Debian GNU/Linux");
        assert!(online
            .hint
            .as_deref()
            .is_some_and(|hint| hint.starts_with("Nom WSL : Debian.")));

        let inside = buscar(&actions, "wsl-ubuntu-node");
        assert_eq!(inside.label, "Installer Node.js et npm dans Ubuntu");
        assert_eq!(
            inside.hint.as_deref(),
            Some("Installé uniquement dans Ubuntu.")
        );

        let adb = buscar(&actions, "adb-authorize").translated("fr");
        assert!(adb
            .hint
            .as_deref()
            .is_some_and(|hint| hint.starts_with("Pour un appareil")));

        let docker = buscar(&actions, "winget-docker").translated("fr");
        assert!(docker
            .hint
            .as_deref()
            .is_some_and(|hint| hint.starts_with("Nécessite WSL2")));
    }

    #[test]
    fn una_etiqueta_sin_traducir_se_queda_en_espanol_en_vez_de_en_su_clave() {
        let accion = InstallAction::new("id-que-no-existe", "Etiqueta propia", "comando")
            .group(DOCKER_GROUP)
            .verb("Catapultar");
        let traducida = accion.translated("en");
        assert_eq!(traducida.label, "Etiqueta propia");
        // Un verbo fuera del vocabulario cerrado tampoco se inventa.
        assert_eq!(traducida.verb.as_deref(), Some("Catapultar"));
    }

    #[test]
    fn traducir_no_toca_el_id_ni_el_comando_ni_las_condiciones() {
        let original = buscar(
            &get_install_actions(&contexto("linux"), &Translator::new("es")),
            "pkg-docker",
        )
        .clone();
        let traducida = original.translated("en");
        assert_eq!(traducida.id, original.id);
        assert_eq!(traducida.command, original.command);
        assert_eq!(traducida.check_cmd, original.check_cmd);
        assert_eq!(traducida.shell, original.shell);
    }

    #[test]
    fn una_etiqueta_traducida_con_huecos_sin_datos_se_descarta_a_favor_de_la_generada() {
        // "action.pkg-docker.label" es "Install Docker ({source})": traducirla
        // aquí, sin el gestor de paquetes, dejaría "{source}" a la vista.
        let actions = get_install_actions(
            &InstallContext {
                pkg_manager: Some("pacman".to_string()),
                ..contexto("linux")
            },
            &Translator::new("en"),
        );
        let docker = buscar(&actions, "pkg-docker").translated("en");
        assert_eq!(docker.label, "Install Docker (pacman)");
        assert!(!docker.label.contains('{'));
    }

    #[test]
    fn reconocer_un_hueco_no_confunde_una_llave_suelta_de_powershell() {
        assert!(tiene_hueco("Instalar Docker ({source})"));
        assert!(tiene_hueco("{count} distros"));
        // Los scripts del catálogo llevan bloques de PowerShell con llaves.
        assert!(!tiene_hueco("if ($x) { Write-Host 'hola' }"));
        assert!(!tiene_hueco("sin llaves"));
        assert!(!tiene_hueco("{}"));
    }

    #[test]
    fn pyreadline3_solo_en_windows_y_sin_tocar_python_3_13_o_posterior() {
        let actions = get_install_actions(&contexto("windows"), &t());
        let install = buscar(&actions, "tool-pyreadline3");
        // pip se salta el paquete en 3.13 o posterior y `--user` lo deja en la
        // carpeta de esa versión de Python.
        assert_eq!(install.command, PYREADLINE3_INSTALL);
        assert!(install
            .command
            .contains("\"pyreadline3; python_version < '3.13'\""));
        assert!(install.command.contains(" --user "));
        assert_eq!(install.group, LANGUAGES_GROUP);
        assert_eq!(install.subgroup.as_deref(), Some("Python"));
        assert_eq!(
            install.check_cmd.as_deref(),
            Some("ecosystem:pip|python|pyreadline3")
        );
        assert_eq!(install.requires_cmd.as_deref(), Some("module:python:pip"));
        let hint = install.hint.as_deref().unwrap_or_default();
        // Recomendado solo hasta 3.12 y con su coste dicho.
        assert!(hint.contains("3.12 o anterior") && hint.contains("Coste en WTerminal"));
        let update = buscar(&actions, "tool-pyreadline3-update");
        assert!(update.command.contains("--upgrade"));
        assert!(update.command.contains("python_version < '3.13'"));
        let remove = buscar(&actions, "tool-pyreadline3-uninstall");
        assert_eq!(remove.command, "python -m pip uninstall -y pyreadline3");
        // En Linux y macOS Python ya usa GNU readline: no se ofrece.
        for platform in ["linux", "macos"] {
            assert!(get_install_actions(&contexto(platform), &t())
                .iter()
                .all(|action| !action.id.starts_with("tool-pyreadline3")));
        }
    }

    #[test]
    fn cada_componente_del_catalogo_explica_para_que_sirve() {
        for platform in ["linux", "windows", "macos"] {
            let actions = get_install_actions(&contexto(platform), &t());
            let missing = actions
                .iter()
                .filter(|action| action.subgroup.is_some() && action.description.is_none())
                .map(|action| action.id.as_str())
                .collect::<Vec<_>>();
            assert!(
                missing.is_empty(),
                "{platform}: acciones agrupadas sin descripción semántica: {}",
                missing.join(", ")
            );
        }
    }

    #[test]
    fn las_descripciones_no_hablan_del_instalador() {
        for platform in ["linux", "windows", "macos"] {
            for action in get_install_actions(&contexto(platform), &t()) {
                let Some(description) = action.description.as_deref() else {
                    continue;
                };
                let lower = description.to_lowercase();
                for forbidden in [
                    "winget",
                    "chocolatey",
                    "pacman",
                    "repositorio de paquetes",
                    "paquete de la comunidad",
                    "descarga oficial",
                ] {
                    assert!(
                        !lower.contains(forbidden),
                        "{} usa una descripción de procedencia: {description}",
                        action.id
                    );
                }
                assert!(
                    (24..=180).contains(&description.chars().count()),
                    "{} tiene una descripción poco útil o demasiado larga: {description}",
                    action.id
                );
            }
        }
    }
}
