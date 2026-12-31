//! Temas instalables: cambian la interfaz entera (colores, colocación y CSS).
//!
//! Un tema es un solo archivo `.wterminal-theme` (JSON). Es declarativo como
//! los plugins: no lleva código, y aquí se valida entero antes de guardarlo.
//! El CSS lo acota además la ventana (`src/lib/skin.ts`), que no deja tapar los
//! avisos de permiso.

use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const EXTENSION: &str = "wterminal-theme";
const MAX_SKINS: usize = 64;
const MAX_BYTES: u64 = 262_144;

/// Los de ejemplo, que también sirven de plantilla.
const BUILTIN: [&str; 10] = [
    include_str!("../../resources/themes/esencial.wterminal-theme"),
    include_str!("../../resources/themes/compacto.wterminal-theme"),
    include_str!("../../resources/themes/pestanas-laterales.wterminal-theme"),
    include_str!("../../resources/themes/panoramico.wterminal-theme"),
    include_str!("../../resources/themes/muelle.wterminal-theme"),
    include_str!("../../resources/themes/puesto-de-mando.wterminal-theme"),
    include_str!("../../resources/themes/editor.wterminal-theme"),
    include_str!("../../resources/themes/copiloto.wterminal-theme"),
    include_str!("../../resources/themes/letra-grande.wterminal-theme"),
    include_str!("../../resources/themes/consola-retro.wterminal-theme"),
];

/// Los ajustes de color que un tema puede dar; los mismos de Ajustes › Personalización.
const COLOR_KEYS: [&str; 17] = [
    "accentColor",
    "accentSoftColor",
    "uiBackgroundColor",
    "uiSurfaceColor",
    "uiSurfaceAltColor",
    "uiBorderColor",
    "uiTextColor",
    "uiMutedColor",
    "uiDangerColor",
    "uiWarningColor",
    "uiSuccessColor",
    "uiFavoriteColor",
    "uiOnlineColor",
    "terminalBackground",
    "terminalForeground",
    "terminalCursorColor",
    "terminalSelectionColor",
];

/// Los botones de cada barra, las piezas con ficha, los límites y los iconos.
/// Es el mismo archivo que usa la ventana (`src/lib/skin-parts.ts`).
static VOCABULARY: Lazy<Vocabulary> = Lazy::new(|| {
    serde_json::from_str(include_str!("../../resources/theme-parts.json"))
        .expect("theme-parts.json es válido")
});

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Vocabulary {
    bars: BTreeMap<String, SkinBar>,
    context_menus: Vec<String>,
    not_in_menus: Vec<String>,
    shells: Vec<String>,
    areas: Vec<String>,
    numbers: BTreeMap<String, [f64; 2]>,
    icons: BTreeMap<String, String>,
}

macro_rules! closed_values {
    ($name:ident: $default:ident $(, $other:ident)*) => {
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $name { #[default] $default $(, $other)* }
    };
}
closed_values!(Edge: Top, Bottom, Left, Right);
closed_values!(Side: Left, Right);
closed_values!(Buttons: Auto, Icon, Both);

fn chat_side() -> Side {
    Side::Right
}

/// Dónde va cada parte de la ventana. Lo que no se diga queda como de fábrica.
#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SkinLayout {
    #[serde(default)]
    pub toolbar: Edge,
    #[serde(default)]
    pub tabs: Edge,
    #[serde(default)]
    pub explorer: Side,
    #[serde(default = "chat_side")]
    pub chat: Side,
    #[serde(default)]
    pub buttons: Buttons,
}

impl Default for SkinLayout {
    fn default() -> Self {
        serde_json::from_str("{}").expect("todos los campos tienen valor de fábrica")
    }
}

/// Qué va en cada lado de una barra: sus botones o `menu:<id>`.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SkinBar {
    #[serde(default)]
    pub start: Vec<String>,
    #[serde(default)]
    pub center: Vec<String>,
    #[serde(default)]
    pub end: Vec<String>,
}

impl SkinBar {
    fn items(&self) -> impl Iterator<Item = &String> {
        self.start.iter().chain(&self.center).chain(&self.end)
    }
}

/// Varios botones de una barra recogidos en uno que los despliega.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SkinMenu {
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub items: Vec<String>,
}

/// Cómo se ve una pieza: las propiedades las comprueba `check_part`.
type SkinPart = BTreeMap<String, serde_json::Value>;

/// Un recolor del tema, con nombre: otros colores para la misma ventana. Es
/// opcional y se elige aparte; lo que no diga sale de los colores del tema.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SkinStyle {
    pub id: String,
    pub name: String,
    pub colors: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ansi: Vec<String>,
}

/// Los colores de la terminal en las pestañas de una clase de shell. Lo que no
/// diga es como en todas.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SkinShell {
    #[serde(default)]
    pub colors: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ansi: Vec<String>,
}

/// El estilo que usa los colores del usuario en vez de los del tema. Lo ofrece
/// la aplicación en todos, así que ninguno puede llamarse así.
const USER_STYLE: &str = "user";
const MAX_STYLES: usize = 24;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Skin {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub colors: BTreeMap<String, String>,
    #[serde(default)]
    pub ansi: Vec<String>,
    #[serde(default)]
    pub styles: Vec<SkinStyle>,
    #[serde(default)]
    pub layout: SkinLayout,
    #[serde(default)]
    pub bars: BTreeMap<String, SkinBar>,
    #[serde(default)]
    pub menus: BTreeMap<String, SkinMenu>,
    #[serde(default)]
    pub parts: BTreeMap<String, SkinPart>,
    #[serde(default)]
    pub shells: BTreeMap<String, SkinShell>,
    #[serde(default)]
    pub css: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkinEntry {
    pub builtin: bool,
    #[serde(flatten)]
    pub skin: Skin,
}

fn is_color(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Uno de la lista, o el trazado de un SVG de 16 × 16 (solo su geometría).
fn is_icon(value: &str) -> bool {
    VOCABULARY.icons.contains_key(value)
        || (value.len() <= 4000
            && value.starts_with(['M', 'm'])
            && value
                .bytes()
                .all(|byte| b"MmLlHhVvCcSsQqTtAaZzEe0123456789 .,+-".contains(&byte)))
}

fn is_label(value: &str) -> bool {
    !value.trim().is_empty() && value.chars().count() <= 40 && !value.chars().any(char::is_control)
}

/// Una pieza con ficha: una zona, un botón de una barra, un menú del tema, o la
/// pestaña y la terminal de una clase de shell (`tab@cmd`).
fn is_part(skin: &Skin, part: &str) -> bool {
    is_window_part(part)
        || part
            .strip_prefix("menu:")
            .is_some_and(|id| skin.menus.contains_key(id))
}

/// Las piezas que están con cualquier tema: todas menos los menús de uno.
fn is_window_part(part: &str) -> bool {
    VOCABULARY.areas.iter().any(|area| area == part)
        || VOCABULARY
            .bars
            .values()
            .any(|bar| bar.items().any(|control| control == part))
        || part
            .split_once('@')
            .is_some_and(|(area, shell)| matches!(area, "tab" | "terminal") && is_shell(shell))
}

fn is_shell(shell: &str) -> bool {
    VOCABULARY.shells.iter().any(|known| known == shell)
}

/// Las propiedades de una pieza que son un color.
const PART_COLORS: [&str; 12] = [
    "color",
    "background",
    "gradient",
    "borderColor",
    "iconColor",
    "shadowColor",
    "hoverColor",
    "hoverBackground",
    "hoverBorderColor",
    "activeColor",
    "activeBackground",
    "activeBorderColor",
];

fn is_part_color(value: &serde_json::Value) -> bool {
    value.as_str().is_some_and(|color| {
        color == "transparent" || is_color(color) || COLOR_KEYS.contains(&color)
    })
}

/// Los colores que el estilo del usuario da a cada pieza (`themeParts`): los
/// mismos que puede dar un tema, sin nada de su forma. Lo que no vale se quita.
pub type PartColors = BTreeMap<String, BTreeMap<String, String>>;

pub fn sanitize_part_colors(value: Option<&serde_json::Value>) -> PartColors {
    let Some(parts) = value.and_then(serde_json::Value::as_object) else {
        return PartColors::new();
    };
    parts
        .iter()
        .filter(|(part, _)| is_window_part(part))
        .filter_map(|(part, colors)| {
            let colors: BTreeMap<String, String> = colors
                .as_object()?
                .iter()
                .filter(|(key, color)| PART_COLORS.contains(&key.as_str()) && is_part_color(color))
                .filter_map(|(key, color)| Some((key.clone(), color.as_str()?.to_string())))
                .collect();
            (!colors.is_empty()).then(|| (part.clone(), colors))
        })
        .collect()
}

/// Los colores de la terminal que el estilo del usuario da a cada clase de
/// shell (`themeShells`).
pub fn sanitize_shell_colors(value: Option<&serde_json::Value>) -> BTreeMap<String, SkinShell> {
    let Some(shells) = value.and_then(serde_json::Value::as_object) else {
        return BTreeMap::new();
    };
    shells
        .iter()
        .filter(|(shell, _)| is_shell(shell))
        .filter_map(|(shell, own)| {
            let mut own: SkinShell = serde_json::from_value(own.clone()).ok()?;
            own.colors.retain(|key, color| {
                key.starts_with("terminal") && COLOR_KEYS.contains(&key.as_str()) && is_color(color)
            });
            if own.ansi.len() != 16 || !own.ansi.iter().all(|color| is_color(color)) {
                own.ansi.clear();
            }
            (!own.colors.is_empty() || !own.ansi.is_empty()).then(|| (shell.clone(), own))
        })
        .collect()
}

fn check_part(part: &str, style: &SkinPart) -> Result<(), String> {
    for (key, value) in style {
        let one_of = |values: &[&str]| value.as_str().is_some_and(|text| values.contains(&text));
        let expected = match key.as_str() {
            "content" if !one_of(&["icon", "text", "both"]) => "icon, text o both",
            "textAlign" if !one_of(&["left", "center", "right"]) => "left, center o right",
            "borderStyle" if !one_of(&["solid", "dashed", "dotted", "double"]) => {
                "solid, dashed, dotted o double"
            }
            "iconSide" if !one_of(&["left", "right", "top", "bottom"]) => {
                "left, right, top o bottom"
            }
            "bold" | "italic" | "uppercase" | "hidden" if !value.is_boolean() => "true o false",
            "icon" if !value.as_str().is_some_and(is_icon) => {
                "un icono de la lista o el trazado de un SVG"
            }
            "label" if !value.as_str().is_some_and(is_label) => "de 1 a 40 caracteres",
            "font"
                if !value.as_str().is_some_and(|font| {
                    is_label(font)
                        && font
                            .chars()
                            .all(|c| c.is_alphanumeric() || " -_.".contains(c))
                }) =>
            {
                "el nombre de una fuente"
            }
            color if PART_COLORS.contains(&color) => {
                if is_part_color(value) {
                    continue;
                }
                "#rrggbb, transparent o el nombre de un color del tema"
            }
            "content" | "textAlign" | "bold" | "italic" | "uppercase" | "hidden" | "icon"
            | "label" | "font" | "borderStyle" | "iconSide" => continue,
            number => {
                let Some([min, max]) = VOCABULARY.numbers.get(number) else {
                    return Err(format!("parts.{part}.{key}: propiedad desconocida"));
                };
                if value
                    .as_f64()
                    .is_some_and(|size| (*min..=*max).contains(&size))
                {
                    continue;
                }
                return Err(format!("parts.{part}.{key}: un número de {min} a {max}"));
            }
        };
        return Err(format!("parts.{part}.{key}: tiene que ser {expected}"));
    }
    Ok(())
}

/// Cada botón se queda en su barra y sale una sola vez, suelto o en un menú.
fn check_bars(skin: &Skin) -> Result<(), String> {
    let mut used_menus = std::collections::BTreeSet::new();
    for (name, bar) in &skin.bars {
        let Some(own) = VOCABULARY.bars.get(name) else {
            return Err(format!("bars.{name}: no es una barra de WTerminal"));
        };
        let mut seen = std::collections::BTreeSet::new();
        for item in bar.items() {
            let grouped = match item.strip_prefix("menu:") {
                None => std::slice::from_ref(item),
                Some(id) => {
                    if VOCABULARY.context_menus.contains(name) {
                        return Err(format!("bars.{name}: un menú no lleva otros dentro"));
                    }
                    let Some(menu) = skin.menus.get(id) else {
                        return Err(format!("bars.{name}: el menú «{id}» no está en menus"));
                    };
                    if !used_menus.insert(id) {
                        return Err(format!("bars.{name}: el menú «{id}» ya está en una barra"));
                    }
                    if let Some(fixed) = menu
                        .items
                        .iter()
                        .find(|item| VOCABULARY.not_in_menus.contains(item))
                    {
                        return Err(format!("menus.{id}: «{fixed}» no puede ir en un menú"));
                    }
                    &menu.items
                }
            };
            for control in grouped {
                if !own.items().any(|known| known == control) {
                    return Err(format!("bars.{name}: «{control}» no es de esa barra"));
                }
                if !seen.insert(control) {
                    return Err(format!("bars.{name}: «{control}» está dos veces"));
                }
            }
        }
    }
    for (id, menu) in &skin.menus {
        if !super::plugins::valid_id(id) || !is_label(&menu.label) || menu.items.is_empty() {
            return Err(format!(
                "menus.{id}: necesita un id válido, label de 1 a 40 caracteres e items"
            ));
        }
        if menu.icon.as_deref().is_some_and(|icon| !is_icon(icon)) {
            return Err(format!(
                "menus.{id}.icon: un icono de la lista o el trazado de un SVG"
            ));
        }
        if !used_menus.contains(id.as_str()) {
            return Err(format!("menus.{id}: no está en ninguna barra"));
        }
    }
    Ok(())
}

fn check_colors(
    field: &str,
    colors: &BTreeMap<String, String>,
    ansi: &[String],
) -> Result<(), String> {
    for (key, value) in colors {
        if !COLOR_KEYS.contains(&key.as_str()) {
            return Err(format!("{field}colors.{key}: no es un color de WTerminal"));
        }
        if !is_color(value) {
            return Err(format!("{field}colors.{key}: tiene que ser #rrggbb"));
        }
    }
    if !(ansi.is_empty() || ansi.len() == 16) || !ansi.iter().all(|color| is_color(color)) {
        return Err(format!("{field}ansi: 16 colores #rrggbb, o ninguno"));
    }
    Ok(())
}

fn check_styles(styles: &[SkinStyle]) -> Result<(), String> {
    if styles.len() > MAX_STYLES {
        return Err(format!("styles: como mucho {MAX_STYLES}"));
    }
    for (index, style) in styles.iter().enumerate() {
        let field = format!("styles.{}", style.id);
        if !super::plugins::valid_id(&style.id) || style.id == USER_STYLE || !is_label(&style.name)
        {
            return Err(format!(
                "{field}: necesita un id válido (que no sea «{USER_STYLE}») y name de 1 a 40 caracteres"
            ));
        }
        if styles[..index].iter().any(|other| other.id == style.id) {
            return Err(format!("{field}: está dos veces"));
        }
        if !style.colors.contains_key("accentColor") {
            return Err(format!("{field}.colors.accentColor: hace falta el acento"));
        }
        check_colors(&format!("{field}."), &style.colors, &style.ansi)?;
    }
    Ok(())
}

/// El acento con el que se imprime el banner: el del tema instalable y su
/// estilo, si hay, y aclarado con el alto contraste. Es la misma cadena que
/// pinta la ventana (`skinPreferences` y `highContrastPreferences`).
pub fn banner_accent(preferences: &super::preferences::Preferences) -> String {
    let skin = (!preferences.skin_id.is_empty() && preferences.skin_style != USER_STYLE)
        .then(|| {
            list()
                .into_iter()
                .find(|entry| entry.skin.id == preferences.skin_id)
        })
        .flatten();
    let accent = skin
        .and_then(|entry| style_accent(&entry.skin, &preferences.skin_style))
        .unwrap_or_else(|| preferences.fastfetch_color.clone());
    if preferences.theme_high_contrast {
        readable_on_black(&accent)
    } else {
        accent
    }
}

fn style_accent(skin: &Skin, style: &str) -> Option<String> {
    let colors = skin
        .styles
        .iter()
        .find(|candidate| candidate.id == style)
        .map_or(&skin.colors, |style| &style.colors);
    colors.get("accentColor").cloned()
}

/// El color, aclarado hacia el blanco hasta 7:1 sobre negro (`withContrast`
/// en `theme.ts`).
fn readable_on_black(color: &str) -> String {
    if !is_color(color) {
        return color.to_string();
    }
    let channel = |at: usize| f64::from(u8::from_str_radix(&color[at..at + 2], 16).unwrap_or(255));
    let original = [channel(1), channel(3), channel(5)];
    let linear = |value: f64| {
        let value = value / 255.0;
        if value <= 0.03928 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    let mut current = original;
    for step in 1..=20 {
        let light =
            0.2126 * linear(current[0]) + 0.7152 * linear(current[1]) + 0.0722 * linear(current[2]);
        if (light + 0.05) / 0.05 >= 7.0 {
            break;
        }
        let weight = f64::from(step) / 20.0;
        current = original.map(|value| (value + (255.0 - value) * weight).round());
    }
    let [red, green, blue] = current.map(|value| value as u8);
    format!("#{red:02x}{green:02x}{blue:02x}")
}

/// Lee y valida un tema. Los errores los lee quien lo escribe: dicen qué campo.
pub fn parse(text: &str) -> Result<Skin, String> {
    let skin: Skin = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|error| format!("El tema no se puede leer: {error}"))?;
    if skin.schema_version != 1 {
        return Err("schemaVersion: esta versión de WTerminal solo conoce la 1".into());
    }
    if !super::plugins::valid_id(&skin.id) {
        return Err("id: de 2 a 64 letras minúsculas, números o guiones".into());
    }
    if skin.name.trim().is_empty()
        || skin.name.chars().count() > 60
        || skin.version.len() > 40
        || skin.author.chars().count() > 80
        || skin.description.chars().count() > 400
    {
        return Err("name, version, author o description: vacío o demasiado largo".into());
    }
    check_colors("", &skin.colors, &skin.ansi)?;
    check_styles(&skin.styles)?;
    check_bars(&skin)?;
    for (part, style) in &skin.parts {
        if !is_part(&skin, part) {
            return Err(format!("parts.{part}: no es una pieza de WTerminal"));
        }
        check_part(part, style)?;
    }
    for (shell, own) in &skin.shells {
        if !is_shell(shell) {
            return Err(format!("shells.{shell}: no es una clase de terminal"));
        }
        if let Some(key) = own.colors.keys().find(|key| !key.starts_with("terminal")) {
            return Err(format!(
                "shells.{shell}.colors.{key}: solo los de la terminal"
            ));
        }
        check_colors(&format!("shells.{shell}."), &own.colors, &own.ansi)?;
    }
    // La CSP ya impide que el CSS salga a la red; decirlo al instalar evita un
    // tema que se ve a medias sin explicación.
    let css: String = skin.css.to_ascii_lowercase().split_whitespace().collect();
    if css.contains("@import") {
        return Err("css: no se admite @import; todo va en el archivo".into());
    }
    if css.split("url(").skip(1).any(|rest| {
        !rest
            .trim_start_matches(['"', '\''])
            .starts_with("data:image/")
    }) {
        return Err("css: url() solo admite imágenes incrustadas (data:image/…)".into());
    }
    Ok(skin)
}

fn skins_dir() -> PathBuf {
    crate::paths::user_data_dir().join("themes")
}

fn file_of(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.{EXTENSION}"))
}

fn backup_of(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.{EXTENSION}.bak"))
}

fn read(path: &Path) -> Result<String, String> {
    let metadata = std::fs::metadata(path).map_err(|error| error.to_string())?;
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return Err("El tema no es un archivo o pasa de 256 KB".into());
    }
    std::fs::read_to_string(path).map_err(|error| error.to_string())
}

fn list_in(dir: &Path) -> Vec<SkinEntry> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == EXTENSION))
        .take(MAX_SKINS)
        .collect();
    paths.sort();
    let builtin = BUILTIN.iter().filter_map(|text| parse(text).ok());
    let installed =
        paths
            .iter()
            .filter_map(|path| match read(path).and_then(|text| parse(&text)) {
                Ok(skin) => Some(skin),
                Err(error) => {
                    crate::log_warn!(
                        "Tema instalado que no se puede leer",
                        serde_json::json!({ "path": path, "error": error })
                    );
                    None
                }
            });
    builtin
        .map(|skin| SkinEntry {
            builtin: true,
            skin,
        })
        .chain(installed.map(|skin| SkinEntry {
            builtin: false,
            skin,
        }))
        .collect()
}

/// Guarda un tema ya validado. Reinstalar el mismo id lo actualiza: es como se
/// prueba uno mientras se escribe.
fn store(dir: &Path, text: &str) -> Result<Skin, String> {
    let skin = parse(text)?;
    let entries = list_in(dir);
    if entries
        .iter()
        .any(|entry| entry.builtin && entry.skin.id == skin.id)
    {
        return Err("Ese id es de un tema de fábrica: cámbialo en el archivo".into());
    }
    let destination = file_of(dir, &skin.id);
    if !destination.exists() && entries.iter().filter(|entry| !entry.builtin).count() >= MAX_SKINS {
        return Err("Ya hay 64 temas instalados".into());
    }
    std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    // Por un temporal, para no dejar medio tema si falla el disco.
    let temporary = destination.with_extension("tmp");
    std::fs::write(&temporary, text).map_err(|error| error.to_string())?;
    // Un perfil trae también sus temas: el que se pisa puede ser el retocado.
    if destination.exists() {
        std::fs::copy(&destination, backup_of(dir, &skin.id)).map_err(|error| error.to_string())?;
    }
    std::fs::rename(&temporary, &destination).map_err(|error| error.to_string())?;
    Ok(skin)
}

fn remove_in(dir: &Path, id: &str) -> Result<(), String> {
    if !super::plugins::valid_id(id) {
        return Err("Identificador de tema no válido".into());
    }
    // No se borra: quien lo escribió puede no tener otra copia.
    std::fs::rename(file_of(dir, id), backup_of(dir, id)).map_err(|error| error.to_string())
}

/// Los de ejemplo y los instalados. Van con las preferencias, para que la
/// ventana salga ya con su tema, sin un primer dibujo con el de siempre.
pub fn list() -> Vec<SkinEntry> {
    list_in(&skins_dir())
}

/// Los instalados, para un perfil; los de ejemplo ya están en todas partes.
pub fn export_bundle() -> Vec<Skin> {
    list()
        .into_iter()
        .filter(|entry| !entry.builtin)
        .map(|entry| entry.skin)
        .collect()
}

pub fn import_bundle(bundle: &[serde_json::Value]) -> Result<(), String> {
    if bundle.len() > MAX_SKINS {
        return Err("El perfil trae demasiados temas".into());
    }
    let texts: Vec<String> = bundle.iter().map(|value| value.to_string()).collect();
    // Todos o ninguno: se validan antes de guardar el primero.
    for text in &texts {
        parse(text)?;
    }
    for text in &texts {
        store(&skins_dir(), text)?;
    }
    Ok(())
}

/// Instala el archivo elegido y devuelve su id con la lista nueva.
#[tauri::command(async)]
pub fn skins_install(path: String) -> Result<(String, Vec<SkinEntry>), String> {
    let skin = store(&skins_dir(), &read(Path::new(&path))?)?;
    Ok((skin.id, list()))
}

/// Guarda el tema que se hace en el editor de Ajustes. `replace`: es uno que ya
/// se estaba retocando; sin él, un id repetido no pisa el de otro.
#[tauri::command(async)]
pub fn skins_save(
    skin: serde_json::Value,
    replace: bool,
) -> Result<(String, Vec<SkinEntry>), String> {
    let saved = save_in(&skins_dir(), &skin, replace)?;
    Ok((saved.id, list()))
}

fn save_in(dir: &Path, skin: &serde_json::Value, replace: bool) -> Result<Skin, String> {
    let text = serde_json::to_string_pretty(skin).map_err(|error| error.to_string())? + "\n";
    if text.len() as u64 > MAX_BYTES {
        return Err("El tema pasa de 256 KB".into());
    }
    if !replace && file_of(dir, &parse(&text)?.id).exists() {
        return Err("Ya hay un tema con ese id".into());
    }
    store(dir, &text)
}

#[tauri::command(async)]
pub fn skins_remove(id: String) -> Result<Vec<SkinEntry>, String> {
    remove_in(&skins_dir(), &id)?;
    Ok(list())
}

/// El archivo de un tema, para usarlo de plantilla o compartirlo. Devuelve la
/// ruta elegida en el diálogo del sistema, o nada si se cancela.
#[tauri::command(async)]
pub fn skins_export(app: tauri::AppHandle, id: String) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let entry = list()
        .into_iter()
        .find(|entry| entry.skin.id == id)
        .ok_or("Tema desconocido")?;
    let chosen = crate::commands_panels::e2e_save_output_path().or_else(|| {
        app.dialog()
            .file()
            .set_file_name(format!("{id}.{EXTENSION}"))
            .add_filter("WTerminal", &[EXTENSION])
            .blocking_save_file()
            .map(|path| path.to_string())
    });
    let Some(path) = chosen else {
        return Ok(None);
    };
    let text = serde_json::to_string_pretty(&entry.skin).map_err(|error| error.to_string())?;
    std::fs::write(&path, text + "\n").map_err(|error| error.to_string())?;
    Ok(Some(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(extra: &str) -> String {
        format!(r#"{{"schemaVersion":1,"id":"mio","name":"Mío","version":"1"{extra}}}"#)
    }

    #[test]
    fn los_de_ejemplo_son_validos_y_distintos() {
        let entries = list_in(Path::new("no-existe"));
        assert_eq!(entries.len(), BUILTIN.len());
        let ids: std::collections::BTreeSet<_> = entries.iter().map(|e| &e.skin.id).collect();
        assert_eq!(ids.len(), BUILTIN.len());
    }

    /// Cambian la distribución. Los colores los pone el estilo del usuario: uno
    /// fijo no lo seguiría.
    #[test]
    fn los_de_fabrica_traen_colores_y_sus_piezas_los_nombran() {
        for entry in list_in(Path::new("no-existe")) {
            let skin = entry.skin;
            assert!(
                !skin.colors.is_empty() && !skin.ansi.is_empty() && skin.styles.len() >= 2,
                "{}: sin colores o sin combinaciones",
                skin.id
            );
            assert!(
                !skin.bars.is_empty() && !skin.parts.is_empty(),
                "{}: sin barras o piezas",
                skin.id
            );
            // Un color fijo en una pieza no seguiría a la combinación elegida.
            for (part, style) in &skin.parts {
                for value in style.values().filter_map(|value| value.as_str()) {
                    assert!(!is_color(value), "{}: {part} lleva {value} fijo", skin.id);
                }
            }
            assert!(
                !skin.css.is_empty() && !skin.css.contains('#'),
                "{}",
                skin.id
            );
        }
    }

    /// Las plantillas de la guía se copian tal cual: tienen que instalarse.
    #[test]
    fn las_plantillas_de_la_guia_son_validas() {
        let guide = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../documentacion/uso/configuracion/temas-instalables.md"),
        )
        .expect("la guía de temas");
        let templates: Vec<Skin> = guide
            .split("```json")
            .skip(1)
            .map(|rest| rest.split("```").next().unwrap_or_default())
            .map(|text| parse(text).unwrap_or_else(|error| panic!("{error}\n{text}")))
            .collect();
        assert_eq!(templates.len(), 3);
        let full = templates.last().expect("la completa");
        assert!(
            !full.colors.is_empty()
                && !full.ansi.is_empty()
                && !full.styles.is_empty()
                && !full.bars.is_empty()
                && !full.menus.is_empty()
                && !full.parts.is_empty()
                && !full.shells.is_empty()
                && !full.css.is_empty(),
            "la plantilla completa enseña todos los apartados"
        );
    }

    #[test]
    fn los_estilos_son_opcionales_y_se_validan() {
        assert!(parse(&with("")).unwrap().styles.is_empty());
        let styles = |list: &str| with(&format!(r#","styles":[{list}]"#));
        let good = r##"{"id":"ambar","name":"Ámbar","colors":{"accentColor":"#ffb000"}}"##;
        assert_eq!(parse(&styles(good)).unwrap().styles[0].id, "ambar");
        for (list, field) in [
            (format!("{good},{good}"), "dos veces"),
            (good.replace("ambar", "user"), "styles.user"),
            (good.replace("ambar", "../a"), "styles.../a"),
            (good.replace("Ámbar", ""), "name"),
            (
                good.replace("#ffb000", "red"),
                "styles.ambar.colors.accentColor",
            ),
            (
                good.replace("accentColor", "uiTextColor"),
                "hace falta el acento",
            ),
            (good.replace("accentColor", "fondo"), "hace falta el acento"),
            (
                good.replace("}}", r##"},"ansi":["#000000"]}"##),
                "styles.ambar.ansi",
            ),
            (good.replace("}}", r#"},"css":"a{}"}"#), "css"),
        ] {
            let error = parse(&styles(&list)).expect_err(&list);
            assert!(error.contains(field), "{list}: {error}");
        }
        let many: Vec<String> = (0..=MAX_STYLES)
            .map(|index| good.replace("ambar", &format!("e{index}")))
            .collect();
        assert!(parse(&styles(&many.join(","))).unwrap_err().contains("24"));
    }

    #[test]
    fn el_banner_lleva_el_acento_del_tema_su_estilo_y_el_alto_contraste() {
        let skin = parse(&with(r##","colors":{"accentColor":"#111111"},"styles":[{"id":"ambar","name":"Ámbar","colors":{"accentColor":"#ffb000"}}]"##)).unwrap();
        assert_eq!(style_accent(&skin, "").unwrap(), "#111111");
        assert_eq!(style_accent(&skin, "ambar").unwrap(), "#ffb000");
        assert_eq!(style_accent(&skin, "borrado").unwrap(), "#111111");
        let mut preferences = crate::preferences::Preferences {
            fastfetch_color: "#123456".into(),
            ..Default::default()
        };
        assert_eq!(banner_accent(&preferences), "#123456");
        preferences.skin_id = "consola-retro".into();
        let own = parse(include_str!(
            "../../resources/themes/consola-retro.wterminal-theme"
        ))
        .unwrap();
        assert_eq!(banner_accent(&preferences), own.colors["accentColor"]);
        preferences.skin_style = own.styles[0].id.clone();
        assert_eq!(
            banner_accent(&preferences),
            own.styles[0].colors["accentColor"]
        );
        preferences.skin_style = USER_STYLE.into();
        assert_eq!(banner_accent(&preferences), "#123456");
        preferences.theme_high_contrast = true;
        assert_ne!(banner_accent(&preferences), "#123456");
        assert_eq!(readable_on_black("#ffffff"), "#ffffff");
        assert_eq!(readable_on_black("raro"), "raro");
    }

    #[test]
    fn un_tema_minimo_deja_todo_como_de_fabrica() {
        let layout = serde_json::to_value(parse(&with("")).unwrap().layout).unwrap();
        assert_eq!(
            layout,
            serde_json::json!({"toolbar":"top","tabs":"top","explorer":"left","chat":"right","buttons":"auto"})
        );
    }

    #[test]
    fn lo_que_no_vale_se_rechaza_diciendo_el_campo() {
        for (extra, field) in [
            (r##","colors":{"fondo":"#000000"}"##, "colors.fondo"),
            (r#","colors":{"accentColor":"red"}"#, "colors.accentColor"),
            (r##","ansi":["#000000"]"##, "ansi"),
            (r#","layout":{"tabs":"diagonal"}"#, "diagonal"),
            (r#","layout":{"barra":"top"}"#, "barra"),
            (r#","script":"alert(1)""#, "script"),
            (r#","css":"@import 'x.css';""#, "@import"),
            (
                r#","css":"a{background:url(https://example.com/z.png)}""#,
                "url()",
            ),
            (
                r#","css":"a{background:URL( \"//example.com/z.png\")}""#,
                "url()",
            ),
        ] {
            let error = parse(&with(extra)).expect_err(extra);
            assert!(error.contains(field), "{extra}: {error}");
        }
        assert!(parse(&with(
            r#","css":"a{background:url(data:image/png;base64,AA)}""#
        ))
        .is_ok());
        assert!(parse(&with("").replace("\"mio\"", "\"../mio\"")).is_err());
        assert!(parse(&with("").replace(":1,", ":2,")).is_err());
    }

    #[test]
    fn los_botones_no_salen_de_su_barra_ni_se_repiten() {
        for (extra, field) in [
            (r#","bars":{"techo":{}}"#, "bars.techo"),
            (r#","bars":{"tabs":{"start":["projects"]}}"#, "projects"),
            (
                r#","bars":{"toolbar":{"start":["settings"],"end":["settings"]}}"#,
                "dos veces",
            ),
            (r#","bars":{"toolbar":{"medio":[]}}"#, "medio"),
            (r#","bars":{"toolbar":{"start":["menu:mas"]}}"#, "mas"),
            (
                r#","menus":{"mas":{"label":"Más","items":["library"]}}"#,
                "ninguna barra",
            ),
            (
                r#","menus":{"mas":{"label":"Más","items":["language"]}},"bars":{"toolbar":{"end":["menu:mas"]}}"#,
                "language",
            ),
            (
                r#","menus":{"mas":{"label":"","items":["library"]}},"bars":{"toolbar":{"end":["menu:mas"]}}"#,
                "label",
            ),
            (
                r#","menus":{"mas":{"label":"Más","items":["library"]}},"bars":{"toolbar":{"end":["library","menu:mas"]}}"#,
                "dos veces",
            ),
            (
                r#","menus":{"mas":{"label":"Más","icon":"<svg>","items":["library"]}},"bars":{"toolbar":{"end":["menu:mas"]}}"#,
                "menus.mas.icon",
            ),
            (r#","layout":{"toolbar":"centro"}"#, "centro"),
        ] {
            let error = parse(&with(extra)).expect_err(extra);
            assert!(error.contains(field), "{extra}: {error}");
        }
        let grouped = r#","menus":{"mas":{"label":"Más","icon":"menu","items":["library","dependencies"]}},"bars":{"toolbar":{"start":["settings"],"end":["menu:mas"]}},"parts":{"menu:mas":{"size":30}},"layout":{"toolbar":"left"}"#;
        parse(&with(grouped)).unwrap();
    }

    #[test]
    fn cada_propiedad_de_una_ficha_tiene_su_tipo_y_su_limite() {
        let part = |name: &str, style: &str| with(&format!(r#","parts":{{"{name}":{{{style}}}}}"#));
        for style in [
            r#""content":"icono""#,
            r#""textAlign":"justify""#,
            r#""borderStyle":"groove""#,
            r#""iconSide":"center""#,
            r#""gradient":"linear-gradient(red, blue)""#,
            r#""shadowColor":"rgb(0,0,0)""#,
            r#""bold":1"#,
            r#""hidden":"si""#,
            r#""icon":"no-existe""#,
            r#""icon":"M0 0\"/><script>""#,
            r#""label":"""#,
            r#""font":"Arial\"; color: red""#,
            r#""color":"red""#,
            r#""background":"url(x)""#,
            r#""background":"fastfetch""#,
            r#""rareza":1"#,
        ] {
            let error = parse(&part("settings", style)).expect_err(style);
            let key = style.split('"').nth(1).unwrap();
            assert!(error.contains(&format!("parts.settings.{key}")), "{error}");
        }
        for (key, [min, max]) in &VOCABULARY.numbers {
            for good in [min, max] {
                parse(&part("toolbar", &format!(r#""{key}":{good}"#))).unwrap();
            }
            for bad in [
                format!("{}", min - 1.0),
                format!("{}", max + 1.0),
                "\"9\"".into(),
            ] {
                assert!(
                    parse(&part("toolbar", &format!(r#""{key}":{bad}"#))).is_err(),
                    "{key}"
                );
            }
        }
        parse(&part("projects", r##""content":"both","icon":"M1 1L2 2","label":"Código","font":"JetBrains Mono","color":"#ffffff","background":"transparent","hoverColor":"accentColor","bold":true,"gradient":"uiSurfaceColor","iconColor":"#112233","shadowColor":"accentColor","hoverBorderColor":"accentColor","activeBorderColor":"transparent","borderStyle":"double","iconSide":"top""##)).unwrap();
        assert!(parse(&part("cabecera", ""))
            .unwrap_err()
            .contains("cabecera"));
        for name in &VOCABULARY.areas {
            parse(&part(name, r#""radius":4"#)).unwrap();
        }
    }

    /// Los menús del botón derecho se ordenan como una barra, y una clase de
    /// terminal lleva sus colores y las fichas de su pestaña y su casilla.
    #[test]
    fn los_menus_y_cada_clase_de_terminal_se_validan() {
        for good in [
            r##","shells":{"cmd":{"colors":{"terminalBackground":"#101010"}},"repl":{}}"##,
            r#","parts":{"tab@cmd":{"bold":true},"terminal@repl":{"radius":4}}"#,
            r#","bars":{"terminal-menu":{"start":["menu-paste"],"center":["menu-copy"]}},"parts":{"menu-paste":{"icon":"star","label":"Aquí"}}"#,
        ] {
            let skin = parse(&with(good)).expect(good);
            let text = serde_json::to_string(&skin).unwrap();
            assert_eq!(serde_json::to_string(&parse(&text).unwrap()).unwrap(), text);
        }
        for (extra, field) in [
            (r#","shells":{"dos":{}}"#, "shells.dos"),
            (
                r##","shells":{"cmd":{"colors":{"accentColor":"#101010"}}}"##,
                "shells.cmd.colors.accentColor",
            ),
            (
                r#","shells":{"cmd":{"colors":{"terminalBackground":"negro"}}}"#,
                "shells.cmd.colors.terminalBackground",
            ),
            (
                r##","shells":{"cmd":{"ansi":["#000000"]}}"##,
                "shells.cmd.ansi",
            ),
            (r#","shells":{"cmd":{"fuente":1}}"#, "fuente"),
            (r#","parts":{"tab@dos":{"bold":true}}"#, "tab@dos"),
            (r#","parts":{"panel@cmd":{"bold":true}}"#, "panel@cmd"),
            (
                r#","bars":{"tab-menu":{"start":["menu-copy"]}}"#,
                "menu-copy",
            ),
            (
                r#","menus":{"mas":{"label":"Más","items":["menu-copy"]}},"bars":{"terminal-menu":{"end":["menu:mas"]}}"#,
                "un menú no lleva otros",
            ),
        ] {
            let error = parse(&with(extra)).expect_err(extra);
            assert!(error.contains(field), "{extra}: {error}");
        }
    }

    #[test]
    fn el_vocabulario_no_se_contradice() {
        let mut all: Vec<&String> = VOCABULARY.bars.values().flat_map(SkinBar::items).collect();
        let total = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), total, "un botón es de una sola barra");
        assert!(VOCABULARY.not_in_menus.iter().all(|id| all.contains(&id)));
        let context = &VOCABULARY.context_menus;
        assert!(context.iter().all(|id| VOCABULARY.bars.contains_key(id)));
        assert!(VOCABULARY.icons.values().all(|path| is_icon(path)));
    }

    #[test]
    fn guardar_desde_el_editor_no_pisa_otro_sin_decirlo() {
        let root = tempfile::tempdir().unwrap();
        let skin: serde_json::Value = serde_json::from_str(&with("")).unwrap();
        save_in(root.path(), &skin, false).unwrap();
        assert!(save_in(root.path(), &skin, false).is_err());
        save_in(root.path(), &skin, true).unwrap();
        assert!(backup_of(root.path(), "mio").is_file());
        let huge = serde_json::json!({"css": "a".repeat(MAX_BYTES as usize)});
        assert!(save_in(root.path(), &huge, true)
            .unwrap_err()
            .contains("256 KB"));
    }

    #[test]
    fn instalar_actualizar_y_quitar() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("themes");
        store(&dir, &with("")).unwrap();
        store(&dir, &with("").replace("Mío", "Otro")).unwrap();
        let mine: Vec<_> = list_in(&dir).into_iter().filter(|e| !e.builtin).collect();
        assert_eq!((mine.len(), mine[0].skin.name.as_str()), (1, "Otro"));
        let replaced = read(&backup_of(&dir, "mio")).unwrap();
        assert!(replaced.contains("Mío"), "el que se pisa queda al lado");

        let builtin = parse(BUILTIN[0]).unwrap().id;
        let taken = with("").replace("\"mio\"", &format!("\"{builtin}\""));
        assert!(store(&dir, &taken).is_err());
        assert!(remove_in(&dir, "../otro").is_err());
        remove_in(&dir, "mio").unwrap();
        assert!(list_in(&dir).iter().all(|entry| entry.builtin));
        assert!(
            dir.join("mio.wterminal-theme.bak").is_file(),
            "se conserva una copia"
        );
    }

    #[test]
    fn un_tema_exportado_se_vuelve_a_instalar_igual() {
        for entry in list_in(Path::new("no-existe")) {
            let text = serde_json::to_string(&entry.skin).unwrap();
            assert_eq!(serde_json::to_string(&parse(&text).unwrap()).unwrap(), text);
        }
    }

    #[test]
    fn un_archivo_enorme_o_que_no_es_archivo_no_se_lee() {
        let root = tempfile::tempdir().unwrap();
        assert!(read(root.path()).is_err());
        let big = root.path().join("grande.wterminal-theme");
        std::fs::write(&big, vec![b' '; MAX_BYTES as usize + 1]).unwrap();
        assert!(read(&big).is_err());
    }

    #[test]
    fn los_colores_admitidos_son_ajustes_que_existen() {
        let all = serde_json::to_value(crate::preferences::Preferences::default()).unwrap();
        for key in COLOR_KEYS {
            assert!(all[key].is_string(), "{key}");
        }
    }
}
