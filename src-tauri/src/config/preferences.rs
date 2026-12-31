//! Preferencias editables desde la UI.
//!
//! Port de `electron/main/preferences.js`. Igual que allí, este módulo no
//! depende de Tauri: la validación se puede probar en cualquier plataforma y
//! en CI sin arrancar la ventana.

use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

const DEFAULT_SETTINGS: &str = include_str!("../../default_settings.toml");

/// El texto de `default_settings.toml`, con sus comentarios: la guía de los
/// agentes de IA explica cada ajuste con ellos (`agent_guide`).
pub fn default_settings_text() -> &'static str {
    DEFAULT_SETTINGS
}

#[derive(Debug, Clone, Serialize)]
pub struct Palette {
    pub background: &'static str,
    pub surface: &'static str,
    #[serde(rename = "surfaceAlt")]
    pub surface_alt: &'static str,
    pub border: &'static str,
    pub text: &'static str,
    pub muted: &'static str,
    pub accent: &'static str,
    #[serde(rename = "accentSoft")]
    pub accent_soft: &'static str,
    #[serde(rename = "terminalBackground")]
    pub terminal_background: &'static str,
    #[serde(rename = "terminalForeground")]
    pub terminal_foreground: &'static str,
    pub selection: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct ThemePreset {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub palette: Palette,
}

macro_rules! theme {
    ($id:literal, $label:literal, $description:literal,
     $background:literal, $surface:literal, $surface_alt:literal, $border:literal,
     $text:literal, $muted:literal, $accent:literal, $accent_soft:literal,
     $terminal_background:literal, $terminal_foreground:literal, $selection:literal) => {
        ThemePreset {
            id: $id,
            label: $label,
            description: $description,
            palette: Palette {
                background: $background,
                surface: $surface,
                surface_alt: $surface_alt,
                border: $border,
                text: $text,
                muted: $muted,
                accent: $accent,
                accent_soft: $accent_soft,
                terminal_background: $terminal_background,
                terminal_foreground: $terminal_foreground,
                selection: $selection,
            },
        }
    };
}

// Todo el catálogo es oscuro a propósito. Un tema claro obliga a revisar cada
// color que la interfaz da por hecho (bordes de xterm, sombras de los paneles,
// el degradado de las tarjetas de tema) y sin eso se ve roto.
// Una línea por tema, con las columnas alineadas: así se comparan de un
// vistazo y se ve enseguida si a uno le falta un color.
#[rustfmt::skip]
/// Familias de color del catálogo, en el orden en que se muestran. Cada tema
/// pertenece a una y cada familia tiene al menos dos variantes (un tono más
/// técnico y otro más suave); el total es múltiplo de cinco para que la
/// cuadrícula de Ajustes quede completa.
pub const THEME_FAMILIES: &[(&str, &[&str])] = &[
    ("neutral", &["silver", "slate"]),
    ("blue", &["winslim", "ocean", "nordic"]),
    ("teal", &["teal", "mint"]),
    ("green", &["forest", "matrix"]),
    ("yellow", &["amber", "gold"]),
    ("red", &["crimson", "ruby"]),
    ("violet", &["violet", "plum"]),
];

pub static THEME_PRESETS: Lazy<Vec<ThemePreset>> = Lazy::new(|| {
    vec![
        theme!(
            "silver",
            "Negro y plata",
            "Negro profundo, grises metálicos y contraste neutro.",
            "#080808",
            "#191919",
            "#111111",
            "#3b3d40",
            "#d7d7d7",
            "#a2a4a7",
            "#b8bec6",
            "#34383d",
            "#080808",
            "#d7d7d7",
            "#4b5056"
        ),
        theme!(
            "slate",
            "Pizarra",
            "Gris azulado neutro, sin tinte dominante.",
            "#101418",
            "#1c2228",
            "#151a1f",
            "#39424c",
            "#dbe1e8",
            "#a3adb8",
            "#7aa2c4",
            "#2b3a48",
            "#0e1216",
            "#dbe1e8",
            "#3c4a58"
        ),
        theme!(
            "winslim",
            "Cian técnico",
            "Azul cian de Windows sobre superficies frías y oscuras.",
            "#071016",
            "#10202a",
            "#0b1820",
            "#24414f",
            "#d4e4ec",
            "#95acb8",
            "#0078d4",
            "#0d3553",
            "#060e13",
            "#d4e4ec",
            "#264f78"
        ),
        theme!(
            "ocean",
            "Océano",
            "Azules profundos con contraste frío.",
            "#081018",
            "#111d29",
            "#0c1721",
            "#284055",
            "#d7e7f4",
            "#94a9bb",
            "#2f9bff",
            "#123a5d",
            "#071019",
            "#d7e7f4",
            "#214d70"
        ),
        theme!(
            "nordic",
            "Nórdico",
            "Azul grisáceo de baja saturación, poco cansado.",
            "#2e3440",
            "#3b4252",
            "#343b48",
            "#4c566a",
            "#e5e9f0",
            "#b5becd",
            "#88c0d0",
            "#3c5766",
            "#2b303b",
            "#e5e9f0",
            "#4c566a"
        ),
        theme!(
            "teal",
            "Turquesa",
            "Verde azulado frío, alto contraste sin ser duro.",
            "#08120f",
            "#12211d",
            "#0d1815",
            "#2a4640",
            "#d3ebe4",
            "#92afa7",
            "#2fbfa0",
            "#124038",
            "#06100d",
            "#d3ebe4",
            "#1d564b"
        ),
        theme!(
            "mint",
            "Menta",
            "Verde agua luminoso, fresco y de baja fatiga.",
            "#0a1310",
            "#15231e",
            "#0f1a16",
            "#2c4a40",
            "#d8f0e8",
            "#91b1a6",
            "#5be3b0",
            "#174a3a",
            "#08110e",
            "#d8f0e8",
            "#1f5a47"
        ),
        theme!(
            "forest",
            "Bosque",
            "Verdes sobrios para sesiones largas.",
            "#0b120e",
            "#17221b",
            "#111a14",
            "#304237",
            "#d7e5da",
            "#9cafa1",
            "#45b96b",
            "#173d24",
            "#09110c",
            "#d7e5da",
            "#245334"
        ),
        theme!(
            "matrix",
            "Fósforo verde",
            "Verde sobre negro, como las terminales de fósforo.",
            "#000000",
            "#0c150c",
            "#080f08",
            "#1f3a1f",
            "#9df79d",
            "#6caf6c",
            "#3ddc45",
            "#123d16",
            "#000000",
            "#8ef78e",
            "#1f5424"
        ),
        theme!(
            "amber",
            "Ámbar",
            "Cálido, inspirado en terminales clásicas.",
            "#120f0a",
            "#241e15",
            "#1a160f",
            "#4a3b27",
            "#eee2cd",
            "#b6a78f",
            "#d99732",
            "#4d3514",
            "#100d08",
            "#f0dfbe",
            "#5b421d"
        ),
        theme!(
            "gold",
            "Amarillo",
            "Amarillo dorado sobre carbón cálido, vivo sin deslumbrar.",
            "#12100a",
            "#232012",
            "#1a170d",
            "#4a4326",
            "#f1ead0",
            "#b3aa86",
            "#e6c229",
            "#4a3f0f",
            "#100e08",
            "#f1ead0",
            "#5c4f16"
        ),
        theme!(
            "crimson",
            "Carmesí",
            "Rojo intenso sobre grafito, para destacar el foco.",
            "#120b0c",
            "#241618",
            "#1a1011",
            "#4a2b2f",
            "#f0dcdd",
            "#ba9ea2",
            "#e05561",
            "#4d1b22",
            "#100a0b",
            "#f0dcdd",
            "#5b2830"
        ),
        theme!(
            "ruby",
            "Rubí",
            "Rojo rosado sobre negro cálido, más suave que el carmesí.",
            "#130a0e",
            "#26151b",
            "#1b0f14",
            "#4d2833",
            "#f2dbe2",
            "#bd9ca6",
            "#f0507a",
            "#4f1a2b",
            "#11090c",
            "#f2dbe2",
            "#5e2638"
        ),
        theme!(
            "violet",
            "Violeta",
            "Contraste moderno con acento púrpura.",
            "#0f0c16",
            "#211a2d",
            "#171220",
            "#403451",
            "#e5dcf0",
            "#b0a2c1",
            "#9a6ee8",
            "#352451",
            "#0e0b14",
            "#e5dcf0",
            "#493568"
        ),
        theme!(
            "plum",
            "Ciruela",
            "Magenta apagado sobre un fondo muy oscuro.",
            "#120d13",
            "#231827",
            "#1a121d",
            "#463149",
            "#ecdcee",
            "#b69fb9",
            "#c774d4",
            "#472151",
            "#100b11",
            "#ecdcee",
            "#54305c"
        ),
    ]
});

/// El tema cuya base neutra (fondo negro, superficies grises) comparten todos
/// los demás mientras no se pida recolorear toda la interfaz.
///
/// 20-12, Romen: «el tema cian técnico, aun con la opción de recolorear toda
/// la interfaz, no la recolorea». Era a la vez la base gris de todos y un
/// tema más, así que recolorear con él no cambiaba nada. La base pasa a
/// «Negro y plata», que ya es neutro, y «Cian técnico» tiene paleta propia.
pub const NEUTRAL_THEME_ID: &str = "silver";

/// El antiguo tema «Alto contraste» (amarillo sobre negro). 20-12, Romen:
/// «quitar el tema de alto contraste amarillo» y hacer del alto contraste una
/// casilla que vale para cualquier tema (`theme_high_contrast`). Quien lo
/// tenía elegido pasa a la base neutra con la casilla encendida.
const LEGACY_CONTRAST_THEME_ID: &str = "contrast";

/// La paleta que aplica un tema de fábrica. Sin `recolor_all` solo cambian el
/// acento, su versión suave y la selección sobre la base de «Negro y plata»;
/// con `recolor_all` (apagado de fábrica desde el 27-12) lo recolorea todo.
pub fn effective_palette(theme: &ThemePreset, recolor_all: bool) -> Palette {
    if recolor_all || theme.id == NEUTRAL_THEME_ID {
        return theme.palette.clone();
    }
    let base = &theme_by_id(NEUTRAL_THEME_ID).palette;
    Palette {
        accent: theme.palette.accent,
        accent_soft: theme.palette.accent_soft,
        selection: theme.palette.selection,
        ..base.clone()
    }
}

/// Lo que guarda elegir un tema de fábrica, igual que `themePreferencePatch`
/// (`theme.ts`): el instalador lo aplica antes de que haya ventana.
pub fn theme_patch(id: &str, recolor_all: bool) -> Map<String, Value> {
    let theme = theme_by_id(id);
    let palette = effective_palette(theme, recolor_all);
    [
        ("themeId", theme.id),
        ("accentColor", palette.accent),
        ("accentSoftColor", palette.accent_soft),
        ("fastfetchColor", palette.accent),
        ("terminalBackground", palette.terminal_background),
        ("terminalCursorColor", palette.accent),
        ("terminalForeground", palette.terminal_foreground),
        ("terminalSelectionColor", palette.selection),
        ("uiBackgroundColor", palette.background),
        ("uiBorderColor", palette.border),
        ("uiMutedColor", palette.muted),
        ("uiSurfaceAltColor", palette.surface_alt),
        ("uiSurfaceColor", palette.surface),
        ("uiTextColor", palette.text),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_string(), Value::from(value)))
    .collect()
}

/// Un tema guardado por el usuario: los mismos colores que un tema de fábrica
/// y, si se definió, su paleta ANSI de 16 colores. Viaja con las preferencias,
/// así que también sale en «Exportar perfil».
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomTheme {
    pub id: String,
    pub label: String,
    pub palette: CustomPalette,
    #[serde(default)]
    pub ansi: Vec<String>,
    /// Cursor, información del sistema y estados, por el nombre de su
    /// preferencia ([`THEME_EXTRA_COLORS`]). Vacío en los temas de antes.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub colors: std::collections::BTreeMap<String, String>,
    /// Los colores de cada pieza y los de cada clase de terminal.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub parts: super::skins::PartColors,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub shells: std::collections::BTreeMap<String, super::skins::SkinShell>,
}

/// Los colores que un tema propio guarda además de los 11 de su paleta; la
/// misma lista que `THEME_EXTRA_COLORS` de theme.ts.
const THEME_EXTRA_COLORS: [&str; 7] = [
    "fastfetchColor",
    "terminalCursorColor",
    "uiDangerColor",
    "uiWarningColor",
    "uiSuccessColor",
    "uiFavoriteColor",
    "uiOnlineColor",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomPalette {
    pub background: String,
    pub surface: String,
    pub surface_alt: String,
    pub border: String,
    pub text: String,
    pub muted: String,
    pub accent: String,
    pub accent_soft: String,
    pub terminal_background: String,
    pub terminal_foreground: String,
    pub selection: String,
}

const MAX_CUSTOM_THEMES: usize = 24;

#[derive(Debug, Clone, Serialize)]
pub struct FontFamily {
    pub id: &'static str,
    pub label: &'static str,
    pub css: String,
}

/// Respaldo común de todas las fuentes, antes del `monospace` genérico: los
/// iconos Nerd Font que pintan fastfetch, starship u oh-my-posh (la fuente de
/// símbolos que incluye la app y la oficial si está instalada) y los emoji y
/// símbolos del sistema. Sin él, esos glifos salen como cuadros vacíos.
pub const SYMBOL_FALLBACKS: &str = "'WTerminal Symbols', 'Symbols Nerd Font Mono', \
    'Segoe UI Symbol', 'Segoe UI Emoji', 'Noto Color Emoji', 'Apple Color Emoji'";

fn font_stack(primary: &str) -> String {
    if primary.is_empty() {
        format!("{SYMBOL_FALLBACKS}, monospace")
    } else {
        format!("{primary}, {SYMBOL_FALLBACKS}, monospace")
    }
}

/// Cada familia prueba primero su variante Nerd Font (mismas métricas, con
/// iconos) por si está instalada.
#[rustfmt::skip]
pub static FONT_FAMILIES: Lazy<Vec<FontFamily>> = Lazy::new(|| {
    [
        ("system-mono", "Cascadia / Consolas", "'Cascadia Code NF', 'Cascadia Mono NF', 'Cascadia Code', Consolas, 'Courier New'"),
        ("jetbrains", "JetBrains Mono", "'JetBrainsMono Nerd Font Mono', 'JetBrainsMono NFM', 'JetBrains Mono', 'Cascadia Code', Consolas"),
        ("fira", "Fira Code", "'FiraCode Nerd Font Mono', 'FiraCode NFM', 'Fira Code', 'Cascadia Code', Consolas"),
        ("hack", "Hack", "'Hack Nerd Font Mono', 'Hack NFM', 'Hack', 'Fira Code', 'Cascadia Code', Consolas"),
        ("source-code-pro", "Source Code Pro", "'SauceCodePro Nerd Font Mono', 'Source Code Pro', 'Fira Code', 'Cascadia Code', Consolas"),
        ("ibm-plex-mono", "IBM Plex Mono", "'BlexMono Nerd Font Mono', 'IBM Plex Mono', 'Fira Code', 'Cascadia Code', Consolas"),
        ("iosevka", "Iosevka", "'Iosevka Nerd Font Mono', 'Iosevka', 'JetBrains Mono', 'Cascadia Code', Consolas"),
        ("victor-mono", "Victor Mono", "'VictorMono Nerd Font Mono', 'Victor Mono', 'JetBrains Mono', 'Cascadia Code', Consolas"),
        ("ubuntu-mono", "Ubuntu Mono", "'UbuntuMono Nerd Font Mono', 'Ubuntu Mono', 'Cascadia Code', Consolas"),
        ("inconsolata", "Inconsolata", "'Inconsolata Nerd Font Mono', 'Inconsolata', 'Cascadia Code', Consolas"),
        ("monaspace", "Monaspace Neon", "'MonaspiceNe Nerd Font Mono', 'Monaspace Neon', 'JetBrains Mono', 'Cascadia Code', Consolas"),
        ("meslo", "Meslo (Nerd Font)", "'MesloLGS NF', 'MesloLGS Nerd Font Mono', 'Meslo LG S', 'Cascadia Code', Consolas"),
        ("monospace", "Monoespaciada del sistema", ""),
    ]
    .into_iter()
    .map(|(id, label, primary)| FontFamily { id, label, css: font_stack(primary) })
    .collect()
});

const CURSOR_STYLES: [&str; 5] = ["block", "underline", "bar", "beam", "underline-thick"];
const FONT_WEIGHTS: [&str; 5] = ["light", "normal", "medium", "semibold", "bold"];
const UI_DENSITIES: [&str; 2] = ["compact", "comfortable"];
/// Las opciones del menú del clic derecho de la terminal, en su orden; la
/// misma lista que `src/lib/terminal-menu.ts` (20-12).
pub const TERMINAL_MENU_ITEMS: [&str; 11] = [
    "copy",
    "cut",
    "delete",
    "paste",
    "selectAll",
    "search",
    "clear",
    "saveOutput",
    "copyLastOutput",
    "settings",
    "openDirectory",
];
const TERMINAL_RIGHT_CLICK: [&str; 3] = ["menu", "paste", "copyPaste"];
const SCREEN_READER: [&str; 3] = ["auto", "on", "off"];
const TERMINAL_CONTRAST: [&str; 3] = ["off", "aa", "aaa"];
const UI_FONT_FAMILIES: [&str; 2] = ["terminal", "system"];

/// `terminalMenuHidden`: solo opciones conocidas, sin repetir y en el orden
/// del menú. Vacío vale (todas a la vista).
/// Las claves de todas las preferencias (las de `defaults`).
fn preference_keys(defaults: &Preferences) -> Vec<String> {
    match serde_json::to_value(defaults) {
        Ok(Value::Object(map)) => map.keys().cloned().collect(),
        _ => Vec::new(),
    }
}

fn menu_items_text(value: Option<&Value>, fallback: &str) -> String {
    let Some(text) = value.and_then(Value::as_str) else {
        return fallback.to_string();
    };
    let wanted: Vec<&str> = text.split(',').map(str::trim).collect();
    TERMINAL_MENU_ITEMS
        .iter()
        .filter(|item| wanted.contains(item))
        .copied()
        .collect::<Vec<_>>()
        .join(",")
}
const GITHUB_SESSION_MODES: [&str; 3] = ["always", "onExhausted", "never"];
const WEBVIEW2_MISSING_MODES: [&str; 3] = ["ask", "download", "never"];

/// Las preferencias tal y como viajan al renderer y se guardan en disco. Los
/// nombres son los mismos que en la versión Electron, así que un
/// `settings.json` existente se lee sin conversión.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    /// `auto` = el idioma del sistema. Ver `resolve_language` en i18n.
    pub language: String,
    pub scripts_here_depth: i64,
    pub auto_start_docker: bool,
    pub exclusive_accordion_groups: bool,
    pub auto_open_first_group: bool,
    pub show_system_banner: bool,
    /// Si `clear`/`cls` debe volver a imprimir el fastfetch de la pestaña.
    pub clear_reprint_banner: bool,
    /// El banner en las consolas que Windows traspasa a WTerminal (cmd,
    /// PowerShell, bash, WSL…): lo escribe el servidor de traspaso antes que la
    /// shell (`platform/handoff_banner.rs`).
    pub handoff_banner: bool,
    /// Identificadores del banner que no se muestran, separados por comas.
    /// Vacío representa el perfil completo cuando se solicita explícitamente;
    /// los valores de fábrica usan el preset esencial definido en TOML.
    pub banner_hidden_items: String,
    /// Imagen a la izquierda del banner (el logo de la app si no se elige
    /// otra). El backend deja el margen y el frontend la pinta encima.
    pub banner_image: bool,
    /// Columnas que ocupa la imagen, sin contar las dos de separación.
    pub banner_image_columns: i64,
    /// Imagen propia (ruta absoluta); vacío = el logo de la app.
    pub banner_image_path: String,
    pub show_dependencies_panel: bool,
    pub show_projects_panel: bool,
    pub show_scripts_panel: bool,
    /// Integración experimental de LTools. No se descubre ni se ofrece para
    /// instalar mientras permanece desactivada.
    pub ltools_enabled: bool,
    pub show_explorer_panel: bool,
    pub show_tab_bar: bool,
    pub show_environment_selector: bool,
    pub show_refresh_button: bool,
    pub show_language_button: bool,
    pub terminal_only_mode: bool,
    pub show_terminal_only_guide: bool,
    /// La guía de primeros pasos sale sola al arrancar hasta terminarla o
    /// pulsar «No volver a mostrar» (21-11).
    pub show_first_steps: bool,
    pub start_maximized: bool,
    /// Windows: al arrancar sin permisos de administrador, relanzarse con UAC.
    /// No toca la compatibilidad del ejecutable; si se cancela el aviso, la
    /// app sigue abierta sin elevar.
    pub start_as_admin: bool,
    /// Ofrecer instalar gsudo cuando hay NSudo y WTerminal no es
    /// administrador (14-11). Encendido; «No volver a ofrecer» lo apaga.
    pub offer_gsudo: bool,
    pub manual_aliases_text: String,
    pub favorite_repl_ids: String,
    pub hidden_environment_ids: String,
    pub shortcut_command_palette: String,
    pub shortcut_new_tab: String,
    pub shortcut_next_tab: String,
    pub shortcut_previous_tab: String,
    pub shortcut_cycle_panes: String,
    pub shortcut_toggle_explorer: String,
    pub shortcut_toggle_terminal_only: String,
    pub shortcut_pane_left: String,
    pub shortcut_pane_right: String,
    pub shortcut_pane_up: String,
    pub shortcut_pane_down: String,
    pub shortcut_open_settings: String,
    pub shortcut_open_projects: String,
    pub shortcut_open_scripts: String,
    pub shortcut_open_dependencies: String,
    pub shortcut_close_panel: String,
    pub shortcut_refresh_environments: String,
    pub shortcut_explorer_follow: String,
    pub shortcut_explorer_cd: String,
    pub shortcut_clear_terminal: String,
    pub shortcut_search_terminal: String,
    pub shortcut_search_history: String,
    pub shortcut_previous_command: String,
    pub shortcut_next_command: String,
    pub shortcut_open_system_explorer: String,
    pub shortcut_ui_scale_up: String,
    pub shortcut_ui_scale_down: String,
    pub shortcut_ui_scale_reset: String,
    /// Atajos sin tecla de fábrica (12-11): los asigna el usuario en Ajustes.
    pub shortcut_close_tab: String,
    pub shortcut_rename_tab: String,
    pub shortcut_copy_last_output: String,
    pub shortcut_save_terminal_output: String,
    pub shortcut_terminal_font_up: String,
    pub shortcut_terminal_font_down: String,
    pub shortcut_terminal_font_reset: String,
    pub shortcut_toggle_agent_chat: String,
    pub shortcut_reopen_tab: String,
    /// Ir a la pestaña N: el atajo de la 1; con 2…9 y 0, las siguientes.
    pub shortcut_go_to_tab: String,
    pub theme_id: String,
    pub accent_color: String,
    pub ui_background_color: String,
    pub ui_surface_color: String,
    pub ui_surface_alt_color: String,
    pub ui_border_color: String,
    pub ui_text_color: String,
    pub ui_muted_color: String,
    pub terminal_selection_color: String,
    pub fastfetch_color: String,
    pub terminal_cursor_color: String,
    pub terminal_background: String,
    pub terminal_foreground: String,
    /// El fondo de lo activo (pestaña, botón o tema elegidos): el acento
    /// suave del tema, editable como los demás (04-12: el amarillo de «Alto
    /// contraste» no se podía quitar).
    pub accent_soft_color: String,
    /// Colores de estado de toda la interfaz (04-12, todo personalizable):
    /// error, aviso, correcto, favoritos y «disponible».
    pub ui_danger_color: String,
    pub ui_warning_color: String,
    pub ui_success_color: String,
    pub ui_favorite_color: String,
    pub ui_online_color: String,
    /// Aplicar el tema a toda la interfaz (fondos, superficies y texto) y no
    /// solo al acento. Apagado de fábrica desde el 27-12 (Romen: «ponerla en
    /// false, que no venga activada por default»).
    pub theme_recolor_all: bool,
    /// Alto contraste para cualquier tema, de fábrica o propio (20-12). No
    /// toca los colores guardados ni los que enseña Ajustes: se aplica al
    /// pintar (`theme.ts` › `highContrastPreferences`) y allí manda.
    pub theme_high_contrast: bool,
    /// El tema instalable en uso (`config/skins.rs`), que manda sobre los
    /// colores al pintar. Vacío: ninguno; si falta su archivo, tampoco.
    pub skin_id: String,
    /// Su estilo (recolor). Vacío: el original; `user`: los colores del usuario.
    pub skin_style: String,
    /// Temas guardados por el usuario. `themeId` puede apuntar a uno de ellos.
    pub custom_themes: Vec<CustomTheme>,
    /// Los colores de cada pieza de la ventana; lo que no esté usa los generales.
    pub theme_parts: super::skins::PartColors,
    /// Los colores de la terminal en las pestañas de cada clase de shell.
    pub theme_shells: std::collections::BTreeMap<String, super::skins::SkinShell>,
    /// Los 16 colores ANSI de la terminal (negro… blanco brillante). Vacío =
    /// la paleta de xterm.
    pub terminal_ansi_colors: Vec<String>,
    /// Una fuente instalada escrita a mano. Va delante de la familia elegida,
    /// que queda como respaldo si no existe.
    pub terminal_font_custom: String,
    pub terminal_font_family: String,
    pub terminal_font_size: i64,
    pub terminal_line_height: f64,
    pub terminal_letter_spacing: f64,
    pub terminal_cursor_style: String,
    pub terminal_font_weight: String,
    pub terminal_padding: i64,
    pub terminal_scrollback: i64,
    pub terminal_cursor_blink: bool,
    /// Que cmd, PowerShell y bash marquen con OSC 133 dónde empieza y acaba
    /// cada orden. Cambia su prompt, así que vale para las pestañas nuevas.
    pub terminal_command_marks: bool,
    /// Enlaces clicables en la salida: URL http/https, `file:` y OSC 8 se
    /// abren con Ctrl+clic tras validarlos en `terminal::links`.
    pub terminal_links: bool,
    /// Pedir confirmación, con el destino a la vista, antes de abrir uno.
    pub terminal_links_confirm: bool,
    /// Pestañas ocupadas (26-11): una orden que tarda pone su nombre en la
    /// pestaña mientras corre (el puesto a mano manda).
    pub busy_tab_rename: bool,
    /// Y un color por tipo de orden, regla propia o turno.
    pub busy_tab_color: bool,
    pub busy_tab_seconds: i64,
    /// Lo mismo con el modo de bajo consumo, que va más lento.
    pub busy_tab_seconds_low_power: i64,
    /// «tipo=color» separados por comas (logs, server, build, install, network).
    pub busy_tab_colors: String,
    /// Reglas propias: «principio de la orden=color» separadas por `;`.
    pub busy_tab_rules: String,
    /// Programas que duran pero se usan: solo cambian el nombre.
    pub busy_tab_exclude: String,
    /// Avisar al terminar una orden larga.
    pub command_done_notice: bool,
    pub command_done_seconds: i64,
    pub command_done_seconds_low_power: i64,
    /// Segundos que se ve el aviso de otra pestaña. 0: hasta cerrarlo.
    pub command_done_notice_seconds: i64,
    /// Segundos que dura en la pestaña la marca de «terminado».
    pub busy_done_mark_seconds: i64,
    /// Órdenes que recuerda el buscador del historial. 0: ninguna.
    pub command_history_max: i64,
    /// Chats abiertos a la vez y archivos por pregunta en el chat de IA.
    pub agent_chat_max_open: i64,
    pub agent_chat_max_attachments: i64,
    /// Si termina otra pestaña, avisarlo en la que se ve, con botón para ir.
    pub command_done_other_tab: bool,
    /// Al entrar en una pestaña ocupada, verla con las demás en marcha.
    pub busy_tab_group: bool,
    /// Sacar de esa vista la que termina (salvo la que se mira).
    pub busy_tab_ungroup: bool,
    pub busy_tab_ungroup_seconds: i64,
    /// Windows: el REPL de Python usa el ancho visible y no la reserva de
    /// 1024 columnas. Con `pyreadline3` repinta toda la ventana a cada tecla
    /// y con la reserva el eco iba a 2-3 letras por segundo.
    pub python_repl_visible_width: bool,
    /// Las órdenes que escriben las acciones (instalar, actualizar…) salen de
    /// una vez en vez de verse escribir poco a poco. La shell (Clink,
    /// PSReadLine, ble.sh) repinta la línea a cada tecla; con esto la pestaña
    /// retiene esa salida hasta el Intro y la pinta junta. De fábrica, no.
    pub action_commands_at_once: bool,
    /// Dejar a la vista la línea tecleada de las acciones (22-11).
    pub keep_action_command_line: bool,
    /// Poner los valores recomendados a los programas (22-11).
    pub apply_program_defaults: bool,
    /// Cuando una IA (Grok, Codex…) acaba al abrirse pidiendo su clave de
    /// API, la pestaña ofrece meterla (`environments::ai_keys`).
    pub ai_key_offer: bool,
    /// El chat lateral con los agentes de IA (`environments::agent_chat`).
    pub agent_chat: bool,
    /// Al fallar una orden, la pestaña ofrece preguntar al agente con su
    /// contexto (nunca pregunta sola). De fábrica, encendido (13-11).
    pub agent_chat_advisor: bool,
    /// La pregunta del aviso de ayuda va siempre al chat de ayuda (24-11);
    /// con esto, además, se manda sola. De fábrica, apagado: se deja escrita
    /// y la manda el usuario (Romen).
    pub agent_chat_advisor_send: bool,
    /// El botón «Chat» de la barra superior, que abre y cierra el chat de
    /// agentes. Sin él, el chat se abre con `:chat`, la paleta o su atajo.
    pub show_agent_chat_button: bool,
    /// El chat manda con cada pregunta lo hablado antes en esa conversación
    /// (las últimas vueltas), para que el agente lo recuerde (13-11).
    pub agent_chat_remember: bool,
    /// Los chats se guardan en el historial (`agent_chat_history`): cerrar
    /// una pestaña de chat ya no la pierde (23-11, Romen: «si cierro la
    /// pestaña, aunque sea un segundo, se borra»). Encendido de fábrica.
    pub agent_chat_history: bool,
    /// Al abrir el chat vuelven las pestañas que estaban abiertas, con su
    /// conversación (23-11). Encendido de fábrica; pide el historial.
    pub agent_chat_restore: bool,
    /// Claude Code y Codex retoman su propia sesión (24-11): cada pregunta
    /// manda solo lo nuevo en vez de la conversación entera, y el agente
    /// recuerda también lo que leyó o hizo. Encendido de fábrica; pide
    /// «recordar la conversación».
    pub agent_chat_native_sessions: bool,
    /// Tras la primera respuesta, el agente pone un título corto al chat (24-11). Gasta una pregunta más de su cuenta: apagado de fábrica.
    pub agent_chat_auto_title: bool,
    /// Marca discreta «sesión retomada» en las respuestas que retoman la sesión propia del agente (24-11).
    pub agent_chat_show_resumed: bool,
    /// El chat de ayuda va fijado arriba del historial (24-11). Se puede desfijar desde el panel o con `:chat unpin help`.
    pub agent_chat_pin_help: bool,
    /// Al borrar un chat del historial, borrar también su sesión de Claude Code o Codex (24-11). De fábrica se deja: es suya.
    pub agent_chat_forget_native: bool,
    /// Borrar solos los chats que lleven `agent_chat_cleanup_days` días sin usarse, salvo los abiertos y los fijados (24-11). Apagado de fábrica.
    pub agent_chat_cleanup: bool,
    /// Limpiar solo, cada `regenerable_auto_clean_days` días, los archivos que se pueden volver a generar (24-11). Apagado de fábrica.
    pub regenerable_auto_clean: bool,
    /// La limpieza automática incluye las cachés de la carpeta propia.
    pub regenerable_clean_caches: bool,
    /// La limpieza automática incluye las descargas del panel (instaladores y archivos que bajan las acciones).
    pub regenerable_clean_downloads: bool,
    /// La limpieza automática incluye la caché de detección.
    pub regenerable_clean_detection: bool,
    /// La limpieza automática incluye la copia rotada del registro.
    pub regenerable_clean_logs: bool,
    /// Días sin usarse tras los que `agent_chat_cleanup` borra un chat.
    pub agent_chat_cleanup_days: i64,
    /// El chat de ayuda empieza otro al pasar estos días desde que se creó (0: nunca, de fábrica).
    pub agent_chat_help_max_days: i64,
    /// El chat de ayuda empieza otro al pasar estos mensajes (0: nunca, de fábrica).
    pub agent_chat_help_max_messages: i64,
    /// Cada cuántos días hace `regenerable_auto_clean` su limpieza.
    pub regenerable_auto_clean_days: i64,
    /// Los agentes del chat pueden editar la carpeta de la pestaña (Codex con
    /// `workspace-write`, Qwen con `auto-edit`, Claude Code con
    /// `acceptEdits`). De fábrica, apagado: solo leen (13-11, Romen). Desde
    /// el 14-11 deja elegir en el chat los modos que editan.
    pub agent_chat_can_edit: bool,
    /// Deja elegir «Acceso completo» en el chat (14-11): el agente hace todo
    /// sin preguntar, órdenes incluidas. Apagado; pide también
    /// `agent_chat_can_edit`.
    pub agent_chat_allow_bypass: bool,
    /// Con cada pregunta del chat va, oculta, la guía corta de WTerminal para
    /// el agente (`environments::agent_guide`): que proponga las funciones de
    /// WTerminal antes que órdenes del sistema (14-11). Encendido.
    pub agent_chat_guide: bool,
    /// Al abrir la pestaña de una IA, su guía de WTerminal (14-11): Claude
    /// Code y Codex como instrucciones de arranque; Gemini y Qwen como primer
    /// mensaje. Encendido.
    pub agent_tab_guide: bool,
    /// El idioma de la guía para las IA: `en` (de fábrica), `es` o `auto`
    /// (13-12). La respuesta va siempre en el idioma del usuario.
    pub agent_guide_language: String,
    /// Las IA que WTerminal lanza pueden manejarlo con `wterminal --ctl`
    /// (14-11); lo que cambie el equipo o los ajustes pide permiso. Encendido.
    pub agent_control: bool,
    /// Cuántas líneas avanza una muesca de la rueda. xterm usa 1 de fábrica,
    /// que en un historial largo obliga a girar sin parar.
    pub terminal_scroll_sensitivity: i64,
    /// Copiar al seleccionar, como en las terminales de Linux: al soltar el
    /// ratón, lo seleccionado va al portapapeles. Encendido de fábrica desde el
    /// 22-11 (Romen: «seleccionar ya copia»); se apaga en Ajustes › Terminal.
    pub copy_on_select: bool,
    /// Las opciones del menú del clic derecho de la terminal que NO salen,
    /// separadas por comas (20-12, Romen: «hacer el menú contextual modular,
    /// elegir qué aparece»). Las de [`TERMINAL_MENU_ITEMS`]; una opción nueva
    /// sale sola.
    pub terminal_menu_hidden: String,
    /// Qué hace el clic derecho en la terminal: `menu`, `paste` (como las
    /// consolas de Windows) o `copyPaste` (copiar si hay selección y si no
    /// pegar, como Windows Terminal). Con Mayús, siempre el menú (20-12).
    pub terminal_right_click: String,
    /// Preguntar antes de pegar varias líneas.
    pub paste_warning: bool,
    /// También cuando la shell las recibe juntas y espera al Intro (pegado
    /// protegido).
    pub paste_warning_held: bool,
    /// Preguntar antes de cerrar una pestaña o la ventana con órdenes en marcha.
    pub close_warning: bool,
    /// Volver a abrir las pestañas de la última vez (`terminal/saved_tabs.rs`).
    pub restore_tabs: bool,
    /// Lo que lee un lector de pantalla: `auto` (si Windows dice que hay uno),
    /// `on` u `off`.
    pub screen_reader: String,
    /// Contraste mínimo del texto de la terminal con su fondo: `off`, `aa`
    /// (4,5:1) o `aaa` (7:1), los de WCAG.
    pub terminal_contrast: String,
    /// Usar los colores de Windows cuando su tema de contraste está puesto.
    pub system_contrast: bool,
    /// La letra de la interfaz (paneles, barra, pestañas): `terminal`, la
    /// misma que la terminal, como siempre; o `system`, la del sistema
    /// (Segoe UI en Windows) (20-12).
    pub ui_font_family: String,
    pub ui_density: String,
    /// Tamaño de la interfaz (barra, pestañas, paneles, explorador y avisos)
    /// en tanto por ciento, de 80 a 200. No afecta a las casillas de terminal.
    pub ui_scale: i64,
    /// Sugerir importar el repositorio de GitHub de la carpeta de una pestaña
    /// cuando no está en Proyectos.
    pub suggest_repository_import: bool,
    /// Otros programas (el Explorador, el sistema, `wterminal open`) pueden
    /// abrir pestañas en la ventana abierta por su tubería de control
    /// (`app/external_open.rs`, 11-12). Apagado, cada petición abre su propia
    /// ventana. Encendido.
    pub external_control: bool,
    /// Dónde cae lo que se abre desde fuera sin decir ventana: `tab` (pestaña
    /// nueva en la ventana abierta) o `window` (ventana nueva).
    pub external_open_target: String,
    /// La orden del verbo «Abrir con WTerminal» de los scripts, con `{file}`
    /// (`nvim {file}`, `edit {file}`). Vacía: solo la pestaña en su carpeta.
    pub association_editor: String,
    /// Cómo ejecuta «Ejecutar en WTerminal» las extensiones que WTerminal no
    /// sabe ejecutar o que se quieren de otra forma: una línea por extensión,
    /// `ext=orden {file}`.
    pub script_run_commands: String,
    /// Modo de bajo consumo: la precarga de Dependencias y la comprobación de
    /// actualizaciones se aplazan y las sondas van de una en una.
    pub low_power_mode: bool,
    /// Las sondas de detección con prioridad baja (26-11).
    pub probe_low_priority: bool,
    /// Sondas a la vez; 0 es automático (`process::probe_parallel_limit`).
    pub probe_max_parallel: i64,
    /// Sugerir el modo de bajo consumo si el equipo va justo.
    pub low_power_suggest: bool,
    /// «Actualizar todo» reinstala lo que WinGet no sabe actualizar de otra
    /// forma (la versión nueva usa otro tipo de instalador).
    pub update_reinstall: bool,
    /// Ofrecer instalar la herramienta que pide una orden que no existe
    /// (`command_not_found`). Su «No volver a mostrar» lo apaga (17-11).
    pub suggest_missing_tools: bool,
    /// Repetir la detección de una herramienta y de los entornos al terminar
    /// su instalación lanzada desde la app (20-12, `appState` ›
    /// `noteCommandFinished`).
    pub auto_detect_after_install: bool,
    /// Al abrir una pestaña de WSL, avisar si algo impide virtualizar
    /// (`virtualization::wsl_issue`, 21-12). Su «No volver a mostrar» lo apaga.
    pub check_wsl_virtualization: bool,
    /// Sugerir guardar un perfil portable si hay ajustes propios y ninguno en
    /// su carpeta (`app::profiles`, 17-11).
    pub offer_portable_profile: bool,
    /// Al cambiar ajustes habiendo ya un perfil portable, ofrecer guardarlos
    /// en él o en uno nuevo (21-11).
    pub offer_profile_update: bool,
    /// Mantener un perfil automático con los ajustes de cada momento, sin
    /// preguntar (16-12; `app::commands::schedule_auto_profile`).
    pub profile_auto_save: bool,
    /// Qué partes guarda un perfil (20-12; `app::profile_parts`).
    pub profile_parts: String,
    /// De los ajustes, qué claves guarda un perfil; vacío = todas (20-12).
    pub profile_settings_keys: String,
    /// Cuándo usar la sesión de `gh` para las consultas de Explorar GitHub:
    /// `always`, `onExhausted` (al agotar las 60 públicas por hora) o `never`.
    pub github_session_mode: String,
    /// Privacidad y red: buscar versión nueva de WTerminal (GitHub) al
    /// arrancar.
    pub check_updates_on_startup: bool,
    /// Privacidad y red: pedir al gestor de paquetes (winget, apt…) la lista
    /// de actualizaciones de programas al arrancar.
    pub check_package_updates_on_startup: bool,
    /// Los orígenes de los que no avisa el aviso de actualizaciones de
    /// programas (ids separados por comas: `choco,pip`), ni se les pregunta
    /// al arrancar (23-12). Vacío: avisa de todos.
    pub package_update_muted_sources: String,
    /// Orígenes que «Actualizar todo» se salta (23-12). Vacío: ninguno.
    pub package_update_all_skip: String,
    /// Horas que «Ahora no» calla el aviso de programas y el de proyectos si
    /// no cambia lo pendiente. 0: vuelve a salir al abrir WTerminal.
    pub package_update_reminder_hours: i64,
    /// Con menos GB libres que esto, «Actualizar todo» pide confirmación.
    /// 0: nunca.
    pub low_disk_warn_gb: i64,
    /// Privacidad y red: al arrancar, mirar si los proyectos de GitHub
    /// seguidos (releases descargadas y repositorios clonados) tienen versión
    /// nueva (21-12).
    pub check_project_updates_on_startup: bool,
    /// Si falta WebView2 (Windows): `ask`, `download` (de Microsoft, sin
    /// preguntar) o `never` (solo avisar).
    pub webview2_missing: String,
    pub default_environment_id: String,
    /// Guarda las cachés de lenguajes y gestores de paquetes (npm, pip, Go…)
    /// que se descargan desde WTerminal en una carpeta propia. Ver
    /// `config::toolchain_store`.
    pub toolchain_store_enabled: bool,
    /// Categorías de la carpeta propia además de las cachés (ver
    /// `config::toolchain_store::Category`). Herramientas e historial van
    /// apagados de fábrica: cambian dónde se instalan cosas nuevas.
    pub toolchain_store_downloads: bool,
    pub toolchain_store_ai_models: bool,
    pub toolchain_store_tools: bool,
    pub toolchain_store_repl_history: bool,
    /// Toolchains completas (rustup, cargo, GOPATH, Gradle, .NET, Android):
    /// solo instalaciones nuevas, apagado de fábrica.
    pub toolchain_store_toolchains: bool,
    /// Programas de WinGet y Chocolatey: las acciones «Instalar» los ponen en
    /// `<carpeta propia>\programas\<id>` (`--location` de WinGet; Chocolatey
    /// en `programas\chocolatey`). Activo de fábrica: solo afecta a lo que se
    /// instale desde entonces.
    pub toolchain_store_programs: bool,
    /// Proyectos de GitHub en `<carpeta propia>\proyectos` si no se eligió
    /// otra carpeta de Proyectos. Apagado de fábrica: los que ya están en
    /// Documentos dejarían de verse en la lista.
    pub toolchain_store_projects: bool,
    /// Configuración de los REPL (IPython, Jupyter) en `configuracion/`:
    /// solo si aún no existía en su sitio de siempre.
    pub toolchain_store_config: bool,
    /// Plugins de las shells (caché de starship) en `plugins/`.
    pub toolchain_store_plugins: bool,
    /// Carpeta propia de cada categoría, `categoría=carpeta` por línea
    /// (`config::toolchain_store::parse_category_dirs`). Las que no salen
    /// van en `<carpeta propia>\<subcarpeta>`.
    pub toolchain_store_category_dirs: String,
    /// Entradas apagadas una a una (ids de `toolchain_store::CACHES`,
    /// separados por comas) aunque su categoría siga activa.
    pub toolchain_store_disabled: String,
    /// Sugerencias del historial en gris y colores para órdenes y argumentos
    /// en la línea de órdenes de cada shell, con las herramientas propias de
    /// cada una (Clink en cmd, PSReadLine en PowerShell, ble.sh o los plugins
    /// de zsh). Solo actúa si esa herramienta está instalada. Ver
    /// `terminal::shell_assist`.
    pub shell_assist: bool,
    /// Ofrecer instalar el ayudante de la shell (Clink, PSReadLine, ble.sh…)
    /// cuando a la pestaña activa le falta (14-11). Encendido.
    pub offer_shell_assist: bool,
    /// Lo mismo, shell por shell: con `shell_assist` activo, cada una se
    /// puede desactivar sin tocar las demás.
    pub shell_assist_cmd: bool,
    pub shell_assist_powershell: bool,
    pub shell_assist_bash: bool,
    pub shell_assist_zsh: bool,
    /// Aspecto de las sugerencias y del coloreado, común a todas las shells
    /// (ver `terminal::shell_assist::AssistStyle`). Un color vacío deja el de
    /// la herramienta de cada shell.
    pub shell_assist_suggestion_color: String,
    pub shell_assist_suggestion_italic: bool,
    pub shell_assist_syntax: bool,
    pub shell_assist_command_color: String,
    pub shell_assist_argument_color: String,
    pub shell_assist_error_color: String,
    /// PowerShell: predicciones en lista bajo la línea.
    pub shell_assist_list_view: bool,
    /// Carpeta de esas cachés. Vacía o relativa = la de fábrica
    /// (`%LOCALAPPDATA%\WTerminal\entornos`).
    pub toolchain_store_dir: String,
    /// Gestor de archivos con el que abrir carpetas. Vacío = el que decida el
    /// sistema. Solo se rellena cuando el usuario elige uno a mano porque el
    /// sistema no supo abrirla.
    pub file_manager_id: String,
    /// Últimas dimensiones medidas de la terminal. No se editan desde Ajustes:
    /// las guarda la aplicación para que la primera sesión de la próxima
    /// ejecución nazca ya con el tamaño de la ventana, en vez de escribir su
    /// banner y su prompt a 80x24 y tener que reflujarlo todo al medir.
    pub viewport_cols: i64,
    pub viewport_rows: i64,
    /// Entorno preferido para ejecutar scripts shell (bash, sh, zsh...). Vacío =
    /// automático: prefiere WSL sobre Git Bash. Solo afecta a Windows, donde
    /// Git Bash sería la opción por defecto; así una distro WSL lo adelanta.
    pub default_script_environment_id: String,
}

impl Default for Preferences {
    fn default() -> Self {
        default_preferences()
    }
}

fn default_preferences() -> Preferences {
    let preferences: Preferences = toml::from_str(DEFAULT_SETTINGS)
        .expect("src-tauri/default_settings.toml debe contener todas las preferencias válidas");
    // Los atajos, en su forma guardada (`canonical_shortcut`): el TOML los
    // escribe como se leen («Ctrl+Shift+P») y sanear los de fábrica los
    // cambiaba, así que guardar Ajustes sin tocar nada «cambiaba» todos los
    // atajos (suite `nuevas`, build 91).
    let Ok(Value::Object(mut fields)) = serde_json::to_value(&preferences) else {
        return preferences;
    };
    for (key, value) in fields.iter_mut() {
        if !key.starts_with("shortcut") {
            continue;
        }
        if let Some(canonical) = value.as_str().and_then(canonical_shortcut) {
            *value = Value::String(canonical);
        }
    }
    serde_json::from_value(Value::Object(fields)).unwrap_or(preferences)
}

// ---- Validadores ----
// Réplicas exactas de los de preferences.js. Cada uno acepta el `Value` crudo
// que venga del renderer o del disco, sin dar por hecho su tipo.

/// Los identificadores válidos los define el catálogo de visores; aquí basta
/// con que sea un nombre corto y sin sorpresas, porque quien lo usa lo busca en
/// su tabla antes de ejecutar nada.
fn safe_identifier(value: Option<&Value>) -> String {
    let Some(text) = value.and_then(Value::as_str) else {
        return String::new();
    };
    let trimmed: String = text.trim().chars().take(40).collect();
    if trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        trimmed
    } else {
        String::new()
    }
}

fn safe_environment_id(value: Option<&Value>) -> String {
    let Some(text) = value.and_then(Value::as_str) else {
        return String::new();
    };
    let trimmed: String = text.trim().chars().take(200).collect();
    if trimmed.chars().any(|c| c.is_control() || c == '\u{7f}') {
        String::new()
    } else {
        trimmed
    }
}

/// Una cadena vacía (o solo espacios) es «sin asignar» y se conserva: es lo
/// que guarda el botón «×» de Ajustes, y sin esto un atajo con valor de
/// fábrica volvía a aparecer al guardar. Una clave ausente, que no sea texto o
/// que no forme un atajo válido sí recibe `fallback`.
///
/// El de fábrica sale con la misma forma que uno guardado (`ctrl+shift+p`):
/// `default_settings.toml` los escribe como se leen («Ctrl+Shift+P») y, al
/// guardar cualquier cosa desde Ajustes, todos los atajos «cambiaban» sin
/// tocarlos; `settings_get` no devolvía lo mismo antes y después (suite
/// `nuevas`, build 91).
fn safe_shortcut(value: Option<&Value>, fallback: &str) -> String {
    let fallback = || canonical_shortcut(fallback).unwrap_or_default();
    let Some(text) = value.and_then(Value::as_str) else {
        return fallback();
    };
    if text.trim().is_empty() {
        return String::new();
    }
    canonical_shortcut(text).unwrap_or_else(fallback)
}

/// Un atajo en su forma guardada (modificadores en orden y todo en
/// minúsculas), o `None` si no es un atajo válido.
fn canonical_shortcut(text: &str) -> Option<String> {
    let parts: Vec<&str> = text.split('+').map(str::trim).collect();
    if parts.len() < 2 || parts.len() > 4 || parts.iter().any(|part| part.is_empty()) {
        return None;
    }
    let key = parts[parts.len() - 1];
    let modifiers = &parts[..parts.len() - 1];
    let valid_modifier = |part: &&str| {
        matches!(
            part.to_ascii_lowercase().as_str(),
            "ctrl" | "alt" | "shift" | "meta"
        )
    };
    let modifiers_are_unique = modifiers.iter().enumerate().all(|(index, part)| {
        valid_modifier(part)
            && !modifiers[..index]
                .iter()
                .any(|previous| previous.eq_ignore_ascii_case(part))
    });
    let lower_key = key.to_ascii_lowercase();
    let valid_key = key.len() == 1 && key.chars().all(|c| c.is_ascii_alphanumeric())
        || matches!(
            lower_key.as_str(),
            "tab"
                | "backslash"
                | "enter"
                | "space"
                | "escape"
                | "arrowleft"
                | "arrowright"
                | "arrowup"
                | "arrowdown"
                | "home"
                | "end"
                | "pageup"
                | "pagedown"
                | "insert"
                | "minus"
                | "equal"
                | "bracketleft"
                | "bracketright"
                | "semicolon"
                | "quote"
                | "backquote"
                | "comma"
                | "period"
                | "slash"
                | "f1"
                | "f2"
                | "f3"
                | "f4"
                | "f5"
                | "f6"
                | "f7"
                | "f8"
                | "f9"
                | "f10"
                | "f11"
                | "f12"
        );
    if modifiers_are_unique && valid_key && text.len() <= 64 {
        let mut canonical: Vec<String> = ["ctrl", "alt", "shift", "meta"]
            .iter()
            .filter(|modifier| {
                modifiers
                    .iter()
                    .any(|part| part.eq_ignore_ascii_case(modifier))
            })
            .map(|modifier| (*modifier).to_string())
            .collect();
        let canonical_key = match lower_key.as_str() {
            "esc" => "escape",
            "return" => "enter",
            "del" => "delete",
            "left" => "arrowleft",
            "right" => "arrowright",
            "up" => "arrowup",
            "down" => "arrowdown",
            other => other,
        };
        canonical.push(canonical_key.to_string());
        Some(canonical.join("+"))
    } else {
        None
    }
}

fn sanitize_id_list(text: &str, limit: usize) -> String {
    let mut seen = std::collections::HashSet::new();
    text.split(',')
        .map(str::trim)
        .filter(|id| {
            !id.is_empty()
                && id.len() <= 100
                && id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '-' | '_'))
                && seen.insert((*id).to_string())
        })
        .take(limit)
        .collect::<Vec<_>>()
        .join(",")
}

/// Acepta tanto números como cadenas numéricas, igual que `Number(value)`.
fn as_number(value: Option<&Value>) -> Option<f64> {
    match value {
        Some(Value::Number(number)) => number.as_f64().filter(|n| n.is_finite()),
        Some(Value::String(text)) => text.trim().parse::<f64>().ok().filter(|n| n.is_finite()),
        Some(Value::Bool(flag)) => Some(if *flag { 1.0 } else { 0.0 }),
        _ => None,
    }
}

fn integer_in_range(value: Option<&Value>, minimum: i64, maximum: i64, fallback: i64) -> i64 {
    let Some(parsed) = as_number(value) else {
        return fallback;
    };
    // JS redondea con Math.round: los .5 suben, también en negativo.
    let rounded = (parsed + 0.5).floor() as i64;
    rounded.clamp(minimum, maximum)
}

fn number_in_range(
    value: Option<&Value>,
    minimum: f64,
    maximum: f64,
    fallback: f64,
    decimals: u32,
) -> f64 {
    let Some(parsed) = as_number(value) else {
        return fallback;
    };
    let limited = parsed.clamp(minimum, maximum);
    let factor = 10f64.powi(decimals as i32);
    (limited * factor + 0.5).floor() / factor
}

fn one_of(value: Option<&Value>, allowed: &[&str], fallback: &str) -> String {
    match value.and_then(Value::as_str) {
        Some(text) if allowed.contains(&text) => text.to_string(),
        _ => fallback.to_string(),
    }
}

/// Los colores de estado de fábrica (los de `app.css`), iguales en todos los
/// temas: los temas no los definen y el usuario los cambia en Apariencia.
pub const STATUS_DANGER: &str = "#e06c75";
pub const STATUS_WARNING: &str = "#e5c07b";
pub const STATUS_SUCCESS: &str = "#4ec9b0";
pub const STATUS_FAVORITE: &str = "#f2c94c";
pub const STATUS_ONLINE: &str = "#54d6b0";

fn safe_hex_color(value: Option<&Value>, fallback: &str) -> String {
    match value.and_then(Value::as_str) {
        Some(text)
            if text.len() == 7
                && text.starts_with('#')
                && text[1..].chars().all(|c| c.is_ascii_hexdigit()) =>
        {
            text.to_lowercase()
        }
        _ => fallback.to_string(),
    }
}

/// Respeta el valor de fábrica declarado en TOML cuando no hay booleano
/// explícito. Antes algunos interruptores tenían su valor codificado en el
/// validador, con lo que cambiar `default_settings.toml` no surtía efecto.
/// Un texto de una línea escrito por el usuario (listas y reglas): sin
/// caracteres de control y con su tope. Si no llega texto, el de fábrica; uno
/// vacío vale (el usuario quiere la lista vacía).
/// Ids de orígenes separados por comas: solo letras, cifras y guiones, sin
/// repetir, como mucho 32 (23-12, `packageUpdateMutedSources`).
fn source_id_list(value: Option<&Value>) -> String {
    let Some(text) = value.and_then(Value::as_str) else {
        return String::new();
    };
    let mut ids: Vec<String> = Vec::new();
    for id in text.split([',', '\n', ';']) {
        let id = id.trim().to_ascii_lowercase();
        if id.is_empty()
            || id.len() > 32
            || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            || ids.contains(&id)
        {
            continue;
        }
        ids.push(id);
        if ids.len() == 32 {
            break;
        }
    }
    ids.join(",")
}

fn line_text(value: Option<&Value>, limit: usize, fallback: &str) -> String {
    match value.and_then(Value::as_str) {
        Some(text) => text
            .chars()
            .filter(|character| !character.is_control())
            .take(limit)
            .collect::<String>()
            .trim()
            .to_string(),
        None => fallback.to_string(),
    }
}

/// Un id de tema o de estilo; lo que no lo sea queda vacío.
fn id_or_empty(value: Option<&Value>) -> String {
    value
        .and_then(Value::as_str)
        .filter(|id| super::plugins::valid_id(id))
        .unwrap_or_default()
        .to_string()
}

fn bool_or_default(value: Option<&Value>, fallback: bool) -> bool {
    value.and_then(Value::as_bool).unwrap_or(fallback)
}

/// Dónde cae lo que se abre desde fuera (`externalOpenTarget`).
const EXTERNAL_OPEN_TARGETS: [&str; 2] = ["tab", "window"];
/// Los idiomas de la guía para las IA (`agentGuideLanguage`).
const AGENT_GUIDE_LANGUAGES: [&str; 3] = ["en", "es", "auto"];

/// `scriptRunCommands`: solo las líneas `ext=orden` que se entienden
/// (`open_contract::parse_run_overrides`), como mucho 32, cada una sin
/// caracteres de control y con su tope. Vacío vale.
fn run_commands_text(value: Option<&Value>, fallback: &str) -> String {
    let Some(text) = value.and_then(Value::as_str) else {
        return fallback.to_string();
    };
    crate::app::open_contract::parse_run_overrides(text)
        .into_iter()
        .take(32)
        .map(|(ext, template)| {
            let template: String = template
                .chars()
                .filter(|character| !character.is_control())
                .take(400)
                .collect();
            format!("{ext}={}", template.trim())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `categoría=carpeta` por línea, solo con categorías conocidas y carpetas
/// absolutas válidas (las mismas reglas que [`safe_absolute_dir`]). Una
/// categoría repetida se queda con la primera. Tampoco vale una raíz de
/// disco (`E:\`) ni una carpeta que coincide con la de otra categoría, está
/// dentro de ella o la contiene: sus subcarpetas se pisarían (la caché de npm
/// y npm global acabarían en la misma `npm`) y «Vaciar cachés» borraría lo de
/// la otra. Se queda la primera.
fn safe_category_dirs(value: Option<&Value>) -> String {
    let Some(text) = value.and_then(Value::as_str) else {
        return String::new();
    };
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut taken: Vec<String> = Vec::new();
    text.lines()
        .take(32)
        .filter_map(|line| {
            let (id, dir) = line.split_once('=')?;
            let category = crate::toolchain_store::Category::from_id(id.trim())?;
            if seen.contains(category.id()) {
                return None;
            }
            let dir = safe_absolute_dir(Some(&Value::String(dir.trim().to_string())));
            if dir.is_empty() || std::path::Path::new(&dir).parent().is_none() {
                return None;
            }
            let key = dir_key(&dir);
            if taken
                .iter()
                .any(|other| dir_within(&key, other) || dir_within(other, &key))
            {
                return None;
            }
            seen.insert(category.id());
            taken.push(key);
            Some(format!("{}={dir}", category.id()))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Clave para comparar carpetas: barras normales, sin la del final y, en
/// Windows, sin mayúsculas.
fn dir_key(dir: &str) -> String {
    let text = dir.replace('\\', "/");
    let text = text.trim_end_matches('/');
    if cfg!(windows) {
        text.to_lowercase()
    } else {
        text.to_string()
    }
}

/// `inner` es `outer` o está dentro de ella (claves de [`dir_key`]).
fn dir_within(inner: &str, outer: &str) -> bool {
    inner == outer || inner.starts_with(&format!("{outer}/"))
}

/// Carpeta absoluta elegida por el usuario. Cualquier otra cosa (relativa,
/// con caracteres de control o desmesurada) vuelve a la de fábrica: vacía.
fn safe_absolute_dir(value: Option<&Value>) -> String {
    let Some(text) = value.and_then(Value::as_str).map(str::trim) else {
        return String::new();
    };
    if text.len() > 260
        || text.chars().any(char::is_control)
        || !std::path::Path::new(text).is_absolute()
    {
        return String::new();
    }
    text.to_string()
}

const BANNER_ITEMS: [&str; 11] = [
    "system",
    "host",
    "kernel",
    "environment",
    "motherboard",
    "cpu",
    "gpu",
    "memory",
    "storage",
    "uptime",
    "datetime",
];

fn sanitize_banner_hidden_items(value: Option<&Value>, fallback: &str) -> String {
    let Some(text) = value.and_then(Value::as_str) else {
        return fallback.to_string();
    };
    // En el orden del banner, sin repetidos ni desconocidos: es un conjunto, y
    // en el orden de los clics ocultar y volver a mostrar «Equipo» lo dejaba
    // al final y el ajuste ya no era el de antes (build 92, nuevas).
    let hidden: Vec<&str> = text.split(',').map(str::trim).collect();
    BANNER_ITEMS
        .iter()
        .copied()
        .filter(|item| hidden.contains(item))
        .collect::<Vec<_>>()
        .join(",")
}

pub fn theme_by_id(id: &str) -> &'static ThemePreset {
    THEME_PRESETS
        .iter()
        .find(|theme| theme.id == id)
        .unwrap_or(&THEME_PRESETS[0])
}

/// Exactamente 16 colores `#rrggbb`, o nada (la paleta de xterm).
fn sanitize_ansi_colors(value: Option<&Value>) -> Vec<String> {
    let Some(items) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    let colors: Vec<String> = items
        .iter()
        .map(|item| safe_hex_color(Some(item), ""))
        .collect();
    if colors.len() == 16 && colors.iter().all(|color| !color.is_empty()) {
        colors
    } else {
        Vec::new()
    }
}

/// Nombre de una fuente instalada: letras, números, espacios y `-_.`, sin
/// comillas ni comas (no se puede colar otra declaración CSS).
fn sanitize_font_name(value: Option<&Value>) -> String {
    let Some(text) = value.and_then(Value::as_str) else {
        return String::new();
    };
    let trimmed: String = text.trim().chars().take(64).collect();
    if trimmed
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
    {
        trimmed.split_whitespace().collect::<Vec<_>>().join(" ")
    } else {
        String::new()
    }
}

/// Temas del usuario: como mucho 24, con nombre visible, identificador
/// `custom-…` único y todos los colores válidos (los que falten salen de la
/// base neutra).
fn sanitize_custom_themes(value: Option<&Value>) -> Vec<CustomTheme> {
    let Some(items) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    let base = &theme_by_id(NEUTRAL_THEME_ID).palette;
    let mut seen = std::collections::HashSet::new();
    let mut themes = Vec::new();
    for item in items {
        if themes.len() >= MAX_CUSTOM_THEMES {
            break;
        }
        let Some(object) = item.as_object() else {
            continue;
        };
        let label: String = object
            .get("label")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(40)
            .collect();
        if label.is_empty() {
            continue;
        }
        let requested = object.get("id").and_then(Value::as_str).unwrap_or_default();
        let valid_id = requested.len() <= 48
            && requested.strip_prefix("custom-").is_some_and(|rest| {
                !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            });
        let mut id = if valid_id {
            requested.to_string()
        } else {
            format!("custom-{}", themes.len() + 1)
        };
        let mut suffix = 2;
        while !seen.insert(id.clone()) {
            id = format!("custom-{}-{suffix}", themes.len() + 1);
            suffix += 1;
        }
        let empty = Map::new();
        let palette = object
            .get("palette")
            .and_then(Value::as_object)
            .unwrap_or(&empty);
        let color = |key: &str, fallback: &str| safe_hex_color(palette.get(key), fallback);
        themes.push(CustomTheme {
            id,
            label,
            palette: CustomPalette {
                background: color("background", base.background),
                surface: color("surface", base.surface),
                surface_alt: color("surfaceAlt", base.surface_alt),
                border: color("border", base.border),
                text: color("text", base.text),
                muted: color("muted", base.muted),
                accent: color("accent", base.accent),
                accent_soft: color("accentSoft", base.accent_soft),
                terminal_background: color("terminalBackground", base.terminal_background),
                terminal_foreground: color("terminalForeground", base.terminal_foreground),
                selection: color("selection", base.selection),
            },
            ansi: sanitize_ansi_colors(object.get("ansi")),
            colors: THEME_EXTRA_COLORS
                .iter()
                .filter_map(|key| {
                    let color = safe_hex_color(object.get("colors")?.get(key), "");
                    (!color.is_empty()).then_some((key.to_string(), color))
                })
                .collect(),
            parts: super::skins::sanitize_part_colors(object.get("parts")),
            shells: super::skins::sanitize_shell_colors(object.get("shells")),
        });
    }
    themes
}

/// Convierte cualquier entrada — el JSON del disco, lo que mande el renderer,
/// nada en absoluto — en unas preferencias completas y dentro de rango.
pub fn sanitize_preferences(raw: &Value) -> Preferences {
    let defaults = Preferences::default();
    sanitize_preferences_with_defaults(raw, &defaults)
}

fn sanitize_preferences_with_defaults(raw: &Value, defaults: &Preferences) -> Preferences {
    let empty = Map::new();
    let source = raw.as_object().unwrap_or(&empty);
    let get = |key: &str| source.get(key);
    let custom_themes = sanitize_custom_themes(get("customThemes"));
    let theme_recolor_all = bool_or_default(get("themeRecolorAll"), defaults.theme_recolor_all);
    let mut theme_ids: Vec<&str> = THEME_PRESETS.iter().map(|theme| theme.id).collect();
    theme_ids.extend(custom_themes.iter().map(|theme| theme.id.as_str()));
    // El tema «Alto contraste» ya no existe (20-12): quien lo tenía conserva
    // el alto contraste con la casilla, sobre la base neutra.
    let legacy_contrast = get("themeId").and_then(Value::as_str) == Some(LEGACY_CONTRAST_THEME_ID);
    let migrated_theme_id = legacy_contrast.then(|| Value::String(NEUTRAL_THEME_ID.to_string()));
    let theme_id = one_of(
        migrated_theme_id.as_ref().or(get("themeId")),
        &theme_ids,
        &defaults.theme_id,
    );
    let theme_high_contrast = if legacy_contrast && get("themeHighContrast").is_none() {
        true
    } else {
        bool_or_default(get("themeHighContrast"), defaults.theme_high_contrast)
    };
    // Los colores que falten salen del tema elegido: del guardado por el
    // usuario tal cual, y de uno de fábrica según el modo (neutro o completo).
    let palette = match custom_themes.iter().find(|theme| theme.id == theme_id) {
        Some(custom) => custom.palette.clone(),
        None => {
            let preset = effective_palette(theme_by_id(&theme_id), theme_recolor_all);
            CustomPalette {
                background: preset.background.to_string(),
                surface: preset.surface.to_string(),
                surface_alt: preset.surface_alt.to_string(),
                border: preset.border.to_string(),
                text: preset.text.to_string(),
                muted: preset.muted.to_string(),
                accent: preset.accent.to_string(),
                accent_soft: preset.accent_soft.to_string(),
                terminal_background: preset.terminal_background.to_string(),
                terminal_foreground: preset.terminal_foreground.to_string(),
                selection: preset.selection.to_string(),
            }
        }
    };
    let font_ids: Vec<&str> = FONT_FAMILIES.iter().map(|font| font.id).collect();
    let language_ids: Vec<&str> = crate::i18n::LANGUAGES.iter().map(|lang| lang.id).collect();
    // Las primeras versiones usaban Alt+flechas. Esos cuatro valores exactos
    // interceptan la edición de línea en muchas shells y, al estar guardados,
    // impedían que los nuevos valores por defecto llegasen a perfiles
    // existentes. Solo migramos el conjunto heredado completo para conservar
    // cualquier asignación personalizada o parcial del usuario; un atajo
    // desasignado (`""`) nunca coincide con el conjunto y se respeta.
    let legacy_pane_shortcuts = [
        ("shortcutPaneLeft", "alt+arrowleft"),
        ("shortcutPaneRight", "alt+arrowright"),
        ("shortcutPaneUp", "alt+arrowup"),
        ("shortcutPaneDown", "alt+arrowdown"),
    ]
    .iter()
    .all(|(key, legacy)| safe_shortcut(get(key), "") == *legacy);
    // Una versión intermedia cambió la navegación a Ctrl+Alt+H/J/K/L. Si el
    // perfil conserva exactamente ese conjunto generado por la aplicación, se
    // devuelve al atajo original Ctrl+W/A/S/D sin pisar configuraciones
    // personalizadas o parciales.
    let mnemonic_pane_shortcuts = [
        ("shortcutPaneLeft", "ctrl+alt+h"),
        ("shortcutPaneRight", "ctrl+alt+l"),
        ("shortcutPaneUp", "ctrl+alt+k"),
        ("shortcutPaneDown", "ctrl+alt+j"),
    ]
    .iter()
    .all(|(key, mnemonic)| safe_shortcut(get(key), "") == *mnemonic);
    // 22-11 (Romen): la fábrica pasa de Ctrl izquierdo + W/A/S/D, que se comía
    // Ctrl+A/D/W/S de las shells, a Ctrl+Alt + flechas, y solo con la pantalla
    // partida. Quien conserve el conjunto completo de fábrica anterior pasa
    // al nuevo; uno personal o parcial se respeta.
    let wasd_pane_shortcuts = [
        ("shortcutPaneLeft", "ctrl+a"),
        ("shortcutPaneRight", "ctrl+d"),
        ("shortcutPaneUp", "ctrl+w"),
        ("shortcutPaneDown", "ctrl+s"),
    ]
    .iter()
    .all(|(key, wasd)| safe_shortcut(get(key), "").to_ascii_lowercase() == *wasd);
    let legacy_pane_shortcuts = legacy_pane_shortcuts || wasd_pane_shortcuts;
    let shortcut_pane_left = if legacy_pane_shortcuts || mnemonic_pane_shortcuts {
        canonical_shortcut(&defaults.shortcut_pane_left).unwrap_or_default()
    } else {
        safe_shortcut(get("shortcutPaneLeft"), &defaults.shortcut_pane_left)
    };
    let shortcut_pane_right = if legacy_pane_shortcuts || mnemonic_pane_shortcuts {
        canonical_shortcut(&defaults.shortcut_pane_right).unwrap_or_default()
    } else {
        safe_shortcut(get("shortcutPaneRight"), &defaults.shortcut_pane_right)
    };
    let shortcut_pane_up = if legacy_pane_shortcuts || mnemonic_pane_shortcuts {
        canonical_shortcut(&defaults.shortcut_pane_up).unwrap_or_default()
    } else {
        safe_shortcut(get("shortcutPaneUp"), &defaults.shortcut_pane_up)
    };
    let shortcut_pane_down = if legacy_pane_shortcuts || mnemonic_pane_shortcuts {
        canonical_shortcut(&defaults.shortcut_pane_down).unwrap_or_default()
    } else {
        safe_shortcut(get("shortcutPaneDown"), &defaults.shortcut_pane_down)
    };

    Preferences {
        language: one_of(get("language"), &language_ids, &defaults.language),
        scripts_here_depth: integer_in_range(
            get("scriptsHereDepth"),
            0,
            10,
            defaults.scripts_here_depth,
        ),
        auto_start_docker: bool_or_default(get("autoStartDocker"), defaults.auto_start_docker),
        exclusive_accordion_groups: bool_or_default(
            get("exclusiveAccordionGroups"),
            defaults.exclusive_accordion_groups,
        ),
        auto_open_first_group: bool_or_default(
            get("autoOpenFirstGroup"),
            defaults.auto_open_first_group,
        ),
        show_system_banner: bool_or_default(get("showSystemBanner"), defaults.show_system_banner),
        clear_reprint_banner: bool_or_default(
            get("clearReprintBanner"),
            defaults.clear_reprint_banner,
        ),
        handoff_banner: bool_or_default(get("handoffBanner"), defaults.handoff_banner),
        banner_hidden_items: sanitize_banner_hidden_items(
            get("bannerHiddenItems"),
            &defaults.banner_hidden_items,
        ),
        banner_image: bool_or_default(get("bannerImage"), defaults.banner_image),
        banner_image_columns: integer_in_range(
            get("bannerImageColumns"),
            8,
            40,
            defaults.banner_image_columns,
        ),
        // Las mismas reglas que una carpeta: absoluta, corta y sin controles.
        banner_image_path: safe_absolute_dir(get("bannerImagePath")),
        show_dependencies_panel: bool_or_default(
            get("showDependenciesPanel"),
            defaults.show_dependencies_panel,
        ),
        show_projects_panel: bool_or_default(
            get("showProjectsPanel"),
            defaults.show_projects_panel,
        ),
        show_scripts_panel: bool_or_default(get("showScriptsPanel"), defaults.show_scripts_panel),
        ltools_enabled: bool_or_default(get("ltoolsEnabled"), defaults.ltools_enabled),
        show_explorer_panel: bool_or_default(
            get("showExplorerPanel"),
            defaults.show_explorer_panel,
        ),
        show_tab_bar: bool_or_default(get("showTabBar"), defaults.show_tab_bar),
        show_environment_selector: bool_or_default(
            get("showEnvironmentSelector"),
            defaults.show_environment_selector,
        ),
        show_refresh_button: bool_or_default(
            get("showRefreshButton"),
            defaults.show_refresh_button,
        ),
        show_language_button: bool_or_default(
            get("showLanguageButton"),
            defaults.show_language_button,
        ),
        terminal_only_mode: bool_or_default(get("terminalOnlyMode"), defaults.terminal_only_mode),
        show_terminal_only_guide: bool_or_default(
            get("showTerminalOnlyGuide"),
            defaults.show_terminal_only_guide,
        ),
        show_first_steps: bool_or_default(get("showFirstSteps"), defaults.show_first_steps),
        start_maximized: bool_or_default(get("startMaximized"), defaults.start_maximized),
        start_as_admin: bool_or_default(get("startAsAdmin"), defaults.start_as_admin),
        offer_gsudo: bool_or_default(get("offerGsudo"), defaults.offer_gsudo),
        manual_aliases_text: get("manualAliasesText")
            .and_then(Value::as_str)
            .map(|text| text.chars().take(16_384).collect())
            .unwrap_or_else(|| defaults.manual_aliases_text.clone()),
        favorite_repl_ids: get("favoriteReplIds")
            .and_then(Value::as_str)
            .map(|text| {
                let mut seen = std::collections::HashSet::new();
                text.split(',')
                    .map(str::trim)
                    .filter(|id| {
                        !id.is_empty()
                            && id.len() <= 100
                            && id
                                .chars()
                                .all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '-' | '_'))
                            && seen.insert((*id).to_string())
                    })
                    .take(24)
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .unwrap_or_else(|| defaults.favorite_repl_ids.clone()),
        hidden_environment_ids: get("hiddenEnvironmentIds")
            .and_then(Value::as_str)
            .map(|text| sanitize_id_list(text, 256))
            .unwrap_or_else(|| defaults.hidden_environment_ids.clone()),
        shortcut_command_palette: safe_shortcut(
            get("shortcutCommandPalette"),
            &defaults.shortcut_command_palette,
        ),
        shortcut_new_tab: safe_shortcut(get("shortcutNewTab"), &defaults.shortcut_new_tab),
        shortcut_next_tab: safe_shortcut(get("shortcutNextTab"), &defaults.shortcut_next_tab),
        shortcut_previous_tab: safe_shortcut(
            get("shortcutPreviousTab"),
            &defaults.shortcut_previous_tab,
        ),
        shortcut_cycle_panes: safe_shortcut(
            get("shortcutCyclePanes"),
            &defaults.shortcut_cycle_panes,
        ),
        shortcut_toggle_explorer: safe_shortcut(
            get("shortcutToggleExplorer"),
            &defaults.shortcut_toggle_explorer,
        ),
        shortcut_toggle_terminal_only: safe_shortcut(
            get("shortcutToggleTerminalOnly"),
            &defaults.shortcut_toggle_terminal_only,
        ),
        shortcut_pane_left,
        shortcut_pane_right,
        shortcut_pane_up,
        shortcut_pane_down,
        shortcut_open_settings: safe_shortcut(
            get("shortcutOpenSettings"),
            &defaults.shortcut_open_settings,
        ),
        shortcut_open_projects: safe_shortcut(
            get("shortcutOpenProjects"),
            &defaults.shortcut_open_projects,
        ),
        shortcut_open_scripts: safe_shortcut(
            get("shortcutOpenScripts"),
            &defaults.shortcut_open_scripts,
        ),
        shortcut_open_dependencies: safe_shortcut(
            get("shortcutOpenDependencies"),
            &defaults.shortcut_open_dependencies,
        ),
        shortcut_close_panel: safe_shortcut(
            get("shortcutClosePanel"),
            &defaults.shortcut_close_panel,
        ),
        shortcut_refresh_environments: safe_shortcut(
            get("shortcutRefreshEnvironments"),
            &defaults.shortcut_refresh_environments,
        ),
        shortcut_explorer_follow: safe_shortcut(
            get("shortcutExplorerFollow"),
            &defaults.shortcut_explorer_follow,
        ),
        shortcut_explorer_cd: safe_shortcut(
            get("shortcutExplorerCd"),
            &defaults.shortcut_explorer_cd,
        ),
        shortcut_clear_terminal: safe_shortcut(
            get("shortcutClearTerminal"),
            &defaults.shortcut_clear_terminal,
        ),
        shortcut_search_terminal: safe_shortcut(
            get("shortcutSearchTerminal"),
            &defaults.shortcut_search_terminal,
        ),
        shortcut_search_history: safe_shortcut(
            get("shortcutSearchHistory"),
            &defaults.shortcut_search_history,
        ),
        shortcut_previous_command: safe_shortcut(
            get("shortcutPreviousCommand"),
            &defaults.shortcut_previous_command,
        ),
        shortcut_next_command: safe_shortcut(
            get("shortcutNextCommand"),
            &defaults.shortcut_next_command,
        ),
        shortcut_open_system_explorer: safe_shortcut(
            get("shortcutOpenSystemExplorer"),
            &defaults.shortcut_open_system_explorer,
        ),
        shortcut_ui_scale_up: safe_shortcut(
            get("shortcutUiScaleUp"),
            &defaults.shortcut_ui_scale_up,
        ),
        shortcut_ui_scale_down: safe_shortcut(
            get("shortcutUiScaleDown"),
            &defaults.shortcut_ui_scale_down,
        ),
        shortcut_ui_scale_reset: safe_shortcut(
            get("shortcutUiScaleReset"),
            &defaults.shortcut_ui_scale_reset,
        ),
        shortcut_close_tab: safe_shortcut(get("shortcutCloseTab"), &defaults.shortcut_close_tab),
        shortcut_rename_tab: safe_shortcut(get("shortcutRenameTab"), &defaults.shortcut_rename_tab),
        shortcut_copy_last_output: safe_shortcut(
            get("shortcutCopyLastOutput"),
            &defaults.shortcut_copy_last_output,
        ),
        shortcut_save_terminal_output: safe_shortcut(
            get("shortcutSaveTerminalOutput"),
            &defaults.shortcut_save_terminal_output,
        ),
        shortcut_terminal_font_up: safe_shortcut(
            get("shortcutTerminalFontUp"),
            &defaults.shortcut_terminal_font_up,
        ),
        shortcut_terminal_font_down: safe_shortcut(
            get("shortcutTerminalFontDown"),
            &defaults.shortcut_terminal_font_down,
        ),
        shortcut_reopen_tab: safe_shortcut(get("shortcutReopenTab"), &defaults.shortcut_reopen_tab),
        shortcut_toggle_agent_chat: safe_shortcut(
            get("shortcutToggleAgentChat"),
            &defaults.shortcut_toggle_agent_chat,
        ),
        shortcut_go_to_tab: safe_shortcut(get("shortcutGoToTab"), &defaults.shortcut_go_to_tab),
        shortcut_terminal_font_reset: safe_shortcut(
            get("shortcutTerminalFontReset"),
            &defaults.shortcut_terminal_font_reset,
        ),
        accent_color: safe_hex_color(get("accentColor"), &palette.accent),
        ui_background_color: safe_hex_color(get("uiBackgroundColor"), &palette.background),
        ui_surface_color: safe_hex_color(get("uiSurfaceColor"), &palette.surface),
        ui_surface_alt_color: safe_hex_color(get("uiSurfaceAltColor"), &palette.surface_alt),
        ui_border_color: safe_hex_color(get("uiBorderColor"), &palette.border),
        ui_text_color: safe_hex_color(get("uiTextColor"), &palette.text),
        ui_muted_color: safe_hex_color(get("uiMutedColor"), &palette.muted),
        terminal_selection_color: safe_hex_color(get("terminalSelectionColor"), &palette.selection),
        fastfetch_color: safe_hex_color(get("fastfetchColor"), &palette.accent),
        terminal_cursor_color: safe_hex_color(get("terminalCursorColor"), &palette.accent),
        terminal_background: safe_hex_color(
            get("terminalBackground"),
            &palette.terminal_background,
        ),
        terminal_foreground: safe_hex_color(
            get("terminalForeground"),
            &palette.terminal_foreground,
        ),
        accent_soft_color: safe_hex_color(get("accentSoftColor"), &palette.accent_soft),
        ui_danger_color: safe_hex_color(get("uiDangerColor"), STATUS_DANGER),
        ui_warning_color: safe_hex_color(get("uiWarningColor"), STATUS_WARNING),
        ui_success_color: safe_hex_color(get("uiSuccessColor"), STATUS_SUCCESS),
        ui_favorite_color: safe_hex_color(get("uiFavoriteColor"), STATUS_FAVORITE),
        ui_online_color: safe_hex_color(get("uiOnlineColor"), STATUS_ONLINE),
        theme_id,
        theme_recolor_all,
        theme_high_contrast,
        skin_id: id_or_empty(get("skinId")),
        skin_style: id_or_empty(get("skinStyle")),
        custom_themes,
        theme_parts: super::skins::sanitize_part_colors(get("themeParts")),
        theme_shells: super::skins::sanitize_shell_colors(get("themeShells")),
        terminal_ansi_colors: sanitize_ansi_colors(get("terminalAnsiColors")),
        terminal_font_custom: sanitize_font_name(get("terminalFontCustom")),
        terminal_font_family: one_of(
            get("terminalFontFamily"),
            &font_ids,
            &defaults.terminal_font_family,
        ),
        terminal_font_size: integer_in_range(
            get("terminalFontSize"),
            10,
            24,
            defaults.terminal_font_size,
        ),
        terminal_line_height: number_in_range(
            get("terminalLineHeight"),
            0.9,
            5.0,
            defaults.terminal_line_height,
            2,
        ),
        terminal_letter_spacing: number_in_range(
            get("terminalLetterSpacing"),
            -1.0,
            3.0,
            defaults.terminal_letter_spacing,
            1,
        ),
        terminal_cursor_style: one_of(
            get("terminalCursorStyle"),
            &CURSOR_STYLES,
            &defaults.terminal_cursor_style,
        ),
        terminal_font_weight: one_of(
            get("terminalFontWeight"),
            &FONT_WEIGHTS,
            &defaults.terminal_font_weight,
        ),
        terminal_padding: integer_in_range(
            get("terminalPadding"),
            4,
            24,
            defaults.terminal_padding,
        ),
        terminal_scrollback: integer_in_range(
            get("terminalScrollback"),
            1000,
            100_000,
            defaults.terminal_scrollback,
        ),
        terminal_cursor_blink: bool_or_default(
            get("terminalCursorBlink"),
            defaults.terminal_cursor_blink,
        ),
        terminal_command_marks: bool_or_default(
            get("terminalCommandMarks"),
            defaults.terminal_command_marks,
        ),
        terminal_links: bool_or_default(get("terminalLinks"), defaults.terminal_links),
        terminal_links_confirm: bool_or_default(
            get("terminalLinksConfirm"),
            defaults.terminal_links_confirm,
        ),
        busy_tab_rename: bool_or_default(get("busyTabRename"), defaults.busy_tab_rename),
        busy_tab_color: bool_or_default(get("busyTabColor"), defaults.busy_tab_color),
        busy_tab_seconds: integer_in_range(
            get("busyTabSeconds"),
            1,
            3600,
            defaults.busy_tab_seconds,
        ),
        busy_tab_seconds_low_power: integer_in_range(
            get("busyTabSecondsLowPower"),
            1,
            3600,
            defaults.busy_tab_seconds_low_power,
        ),
        busy_tab_colors: line_text(get("busyTabColors"), 400, &defaults.busy_tab_colors),
        busy_tab_rules: line_text(get("busyTabRules"), 2000, &defaults.busy_tab_rules),
        busy_tab_exclude: line_text(get("busyTabExclude"), 2000, &defaults.busy_tab_exclude),
        command_done_notice: bool_or_default(
            get("commandDoneNotice"),
            defaults.command_done_notice,
        ),
        command_done_seconds: integer_in_range(
            get("commandDoneSeconds"),
            1,
            86400,
            defaults.command_done_seconds,
        ),
        command_done_seconds_low_power: integer_in_range(
            get("commandDoneSecondsLowPower"),
            1,
            86400,
            defaults.command_done_seconds_low_power,
        ),
        command_done_notice_seconds: integer_in_range(
            get("commandDoneNoticeSeconds"),
            0,
            3600,
            defaults.command_done_notice_seconds,
        ),
        busy_done_mark_seconds: integer_in_range(
            get("busyDoneMarkSeconds"),
            0,
            3600,
            defaults.busy_done_mark_seconds,
        ),
        command_history_max: integer_in_range(
            get("commandHistoryMax"),
            0,
            100_000,
            defaults.command_history_max,
        ),
        agent_chat_max_open: integer_in_range(
            get("agentChatMaxOpen"),
            1,
            20,
            defaults.agent_chat_max_open,
        ),
        agent_chat_max_attachments: integer_in_range(
            get("agentChatMaxAttachments"),
            1,
            20,
            defaults.agent_chat_max_attachments,
        ),
        command_done_other_tab: bool_or_default(
            get("commandDoneOtherTab"),
            defaults.command_done_other_tab,
        ),
        busy_tab_group: bool_or_default(get("busyTabGroup"), defaults.busy_tab_group),
        busy_tab_ungroup: bool_or_default(get("busyTabUngroup"), defaults.busy_tab_ungroup),
        busy_tab_ungroup_seconds: integer_in_range(
            get("busyTabUngroupSeconds"),
            0,
            3600,
            defaults.busy_tab_ungroup_seconds,
        ),
        python_repl_visible_width: bool_or_default(
            get("pythonReplVisibleWidth"),
            defaults.python_repl_visible_width,
        ),
        action_commands_at_once: bool_or_default(
            get("actionCommandsAtOnce"),
            defaults.action_commands_at_once,
        ),
        keep_action_command_line: bool_or_default(
            get("keepActionCommandLine"),
            defaults.keep_action_command_line,
        ),
        apply_program_defaults: bool_or_default(
            get("applyProgramDefaults"),
            defaults.apply_program_defaults,
        ),
        ai_key_offer: bool_or_default(get("aiKeyOffer"), defaults.ai_key_offer),
        agent_chat: bool_or_default(get("agentChat"), defaults.agent_chat),
        agent_chat_advisor: bool_or_default(get("agentChatAdvisor"), defaults.agent_chat_advisor),
        agent_chat_advisor_send: bool_or_default(
            get("agentChatAdvisorSend"),
            defaults.agent_chat_advisor_send,
        ),
        show_agent_chat_button: bool_or_default(
            get("showAgentChatButton"),
            defaults.show_agent_chat_button,
        ),
        agent_chat_remember: bool_or_default(
            get("agentChatRemember"),
            defaults.agent_chat_remember,
        ),
        agent_chat_history: bool_or_default(get("agentChatHistory"), defaults.agent_chat_history),
        agent_chat_restore: bool_or_default(get("agentChatRestore"), defaults.agent_chat_restore),
        agent_chat_native_sessions: bool_or_default(
            get("agentChatNativeSessions"),
            defaults.agent_chat_native_sessions,
        ),
        agent_chat_auto_title: bool_or_default(
            get("agentChatAutoTitle"),
            defaults.agent_chat_auto_title,
        ),
        agent_chat_show_resumed: bool_or_default(
            get("agentChatShowResumed"),
            defaults.agent_chat_show_resumed,
        ),
        agent_chat_pin_help: bool_or_default(get("agentChatPinHelp"), defaults.agent_chat_pin_help),
        agent_chat_forget_native: bool_or_default(
            get("agentChatForgetNative"),
            defaults.agent_chat_forget_native,
        ),
        agent_chat_cleanup: bool_or_default(get("agentChatCleanup"), defaults.agent_chat_cleanup),
        regenerable_auto_clean: bool_or_default(
            get("regenerableAutoClean"),
            defaults.regenerable_auto_clean,
        ),
        regenerable_clean_caches: bool_or_default(
            get("regenerableCleanCaches"),
            defaults.regenerable_clean_caches,
        ),
        regenerable_clean_downloads: bool_or_default(
            get("regenerableCleanDownloads"),
            defaults.regenerable_clean_downloads,
        ),
        regenerable_clean_detection: bool_or_default(
            get("regenerableCleanDetection"),
            defaults.regenerable_clean_detection,
        ),
        regenerable_clean_logs: bool_or_default(
            get("regenerableCleanLogs"),
            defaults.regenerable_clean_logs,
        ),
        agent_chat_cleanup_days: integer_in_range(
            get("agentChatCleanupDays"),
            1,
            3650,
            defaults.agent_chat_cleanup_days,
        ),
        agent_chat_help_max_days: integer_in_range(
            get("agentChatHelpMaxDays"),
            0,
            3650,
            defaults.agent_chat_help_max_days,
        ),
        agent_chat_help_max_messages: integer_in_range(
            get("agentChatHelpMaxMessages"),
            0,
            10000,
            defaults.agent_chat_help_max_messages,
        ),
        regenerable_auto_clean_days: integer_in_range(
            get("regenerableAutoCleanDays"),
            1,
            365,
            defaults.regenerable_auto_clean_days,
        ),
        agent_chat_can_edit: bool_or_default(get("agentChatCanEdit"), defaults.agent_chat_can_edit),
        agent_chat_guide: bool_or_default(get("agentChatGuide"), defaults.agent_chat_guide),
        agent_tab_guide: bool_or_default(get("agentTabGuide"), defaults.agent_tab_guide),
        agent_guide_language: one_of(
            get("agentGuideLanguage"),
            &AGENT_GUIDE_LANGUAGES,
            &defaults.agent_guide_language,
        ),
        agent_control: bool_or_default(get("agentControl"), defaults.agent_control),
        agent_chat_allow_bypass: bool_or_default(
            get("agentChatAllowBypass"),
            defaults.agent_chat_allow_bypass,
        ),
        terminal_scroll_sensitivity: integer_in_range(
            get("terminalScrollSensitivity"),
            1,
            10,
            defaults.terminal_scroll_sensitivity,
        ),
        copy_on_select: bool_or_default(get("copyOnSelect"), defaults.copy_on_select),
        terminal_menu_hidden: menu_items_text(
            get("terminalMenuHidden"),
            &defaults.terminal_menu_hidden,
        ),
        terminal_right_click: one_of(
            get("terminalRightClick"),
            &TERMINAL_RIGHT_CLICK,
            &defaults.terminal_right_click,
        ),
        paste_warning: bool_or_default(get("pasteWarning"), defaults.paste_warning),
        paste_warning_held: bool_or_default(get("pasteWarningHeld"), defaults.paste_warning_held),
        close_warning: bool_or_default(get("closeWarning"), defaults.close_warning),
        restore_tabs: bool_or_default(get("restoreTabs"), defaults.restore_tabs),
        screen_reader: one_of(get("screenReader"), &SCREEN_READER, &defaults.screen_reader),
        terminal_contrast: one_of(
            get("terminalContrast"),
            &TERMINAL_CONTRAST,
            &defaults.terminal_contrast,
        ),
        system_contrast: bool_or_default(get("systemContrast"), defaults.system_contrast),
        ui_font_family: one_of(
            get("uiFontFamily"),
            &UI_FONT_FAMILIES,
            &defaults.ui_font_family,
        ),
        ui_density: one_of(get("uiDensity"), &UI_DENSITIES, &defaults.ui_density),
        ui_scale: integer_in_range(get("uiScale"), 80, 500, defaults.ui_scale),
        suggest_repository_import: bool_or_default(
            get("suggestRepositoryImport"),
            defaults.suggest_repository_import,
        ),
        external_control: bool_or_default(get("externalControl"), defaults.external_control),
        external_open_target: one_of(
            get("externalOpenTarget"),
            &EXTERNAL_OPEN_TARGETS,
            &defaults.external_open_target,
        ),
        association_editor: line_text(get("associationEditor"), 400, &defaults.association_editor),
        script_run_commands: run_commands_text(
            get("scriptRunCommands"),
            &defaults.script_run_commands,
        ),
        low_power_mode: bool_or_default(get("lowPowerMode"), defaults.low_power_mode),
        probe_low_priority: bool_or_default(get("probeLowPriority"), defaults.probe_low_priority),
        probe_max_parallel: integer_in_range(
            get("probeMaxParallel"),
            0,
            64,
            defaults.probe_max_parallel,
        ),
        low_power_suggest: bool_or_default(get("lowPowerSuggest"), defaults.low_power_suggest),
        suggest_missing_tools: bool_or_default(
            get("suggestMissingTools"),
            defaults.suggest_missing_tools,
        ),
        auto_detect_after_install: bool_or_default(
            get("autoDetectAfterInstall"),
            defaults.auto_detect_after_install,
        ),
        check_wsl_virtualization: bool_or_default(
            get("checkWslVirtualization"),
            defaults.check_wsl_virtualization,
        ),
        offer_portable_profile: bool_or_default(
            get("offerPortableProfile"),
            defaults.offer_portable_profile,
        ),
        offer_profile_update: bool_or_default(
            get("offerProfileUpdate"),
            defaults.offer_profile_update,
        ),
        profile_auto_save: bool_or_default(get("profileAutoSave"), defaults.profile_auto_save),
        profile_parts: get("profileParts").and_then(Value::as_str).map_or_else(
            || defaults.profile_parts.clone(),
            crate::app::profile_parts::parts_text,
        ),
        profile_settings_keys: get("profileSettingsKeys")
            .and_then(Value::as_str)
            .map_or_else(
                || defaults.profile_settings_keys.clone(),
                |text| {
                    crate::app::profile_parts::settings_keys_text(text, &preference_keys(defaults))
                },
            ),
        github_session_mode: one_of(
            get("githubSessionMode"),
            &GITHUB_SESSION_MODES,
            &defaults.github_session_mode,
        ),
        check_updates_on_startup: bool_or_default(
            get("checkUpdatesOnStartup"),
            defaults.check_updates_on_startup,
        ),
        check_package_updates_on_startup: bool_or_default(
            get("checkPackageUpdatesOnStartup"),
            defaults.check_package_updates_on_startup,
        ),
        package_update_muted_sources: source_id_list(get("packageUpdateMutedSources")),
        package_update_all_skip: source_id_list(get("packageUpdateAllSkip")),
        update_reinstall: bool_or_default(get("updateReinstall"), defaults.update_reinstall),
        package_update_reminder_hours: integer_in_range(
            get("packageUpdateReminderHours"),
            0,
            720,
            defaults.package_update_reminder_hours,
        ),
        low_disk_warn_gb: integer_in_range(get("lowDiskWarnGb"), 0, 500, defaults.low_disk_warn_gb),
        check_project_updates_on_startup: bool_or_default(
            get("checkProjectUpdatesOnStartup"),
            defaults.check_project_updates_on_startup,
        ),
        webview2_missing: one_of(
            get("webview2Missing"),
            &WEBVIEW2_MISSING_MODES,
            &defaults.webview2_missing,
        ),
        default_environment_id: safe_environment_id(get("defaultEnvironmentId")),
        toolchain_store_enabled: bool_or_default(
            get("toolchainStoreEnabled"),
            defaults.toolchain_store_enabled,
        ),
        toolchain_store_downloads: bool_or_default(
            get("toolchainStoreDownloads"),
            defaults.toolchain_store_downloads,
        ),
        toolchain_store_ai_models: bool_or_default(
            get("toolchainStoreAiModels"),
            defaults.toolchain_store_ai_models,
        ),
        toolchain_store_tools: bool_or_default(
            get("toolchainStoreTools"),
            defaults.toolchain_store_tools,
        ),
        toolchain_store_repl_history: bool_or_default(
            get("toolchainStoreReplHistory"),
            defaults.toolchain_store_repl_history,
        ),
        toolchain_store_toolchains: bool_or_default(
            get("toolchainStoreToolchains"),
            defaults.toolchain_store_toolchains,
        ),
        toolchain_store_programs: bool_or_default(
            get("toolchainStorePrograms"),
            defaults.toolchain_store_programs,
        ),
        toolchain_store_projects: bool_or_default(
            get("toolchainStoreProjects"),
            defaults.toolchain_store_projects,
        ),
        shell_assist: bool_or_default(get("shellAssist"), defaults.shell_assist),
        offer_shell_assist: bool_or_default(get("offerShellAssist"), defaults.offer_shell_assist),
        shell_assist_cmd: bool_or_default(get("shellAssistCmd"), defaults.shell_assist_cmd),
        shell_assist_powershell: bool_or_default(
            get("shellAssistPowershell"),
            defaults.shell_assist_powershell,
        ),
        shell_assist_bash: bool_or_default(get("shellAssistBash"), defaults.shell_assist_bash),
        shell_assist_zsh: bool_or_default(get("shellAssistZsh"), defaults.shell_assist_zsh),
        shell_assist_suggestion_color: safe_hex_color(get("shellAssistSuggestionColor"), ""),
        shell_assist_suggestion_italic: bool_or_default(
            get("shellAssistSuggestionItalic"),
            defaults.shell_assist_suggestion_italic,
        ),
        shell_assist_syntax: bool_or_default(
            get("shellAssistSyntax"),
            defaults.shell_assist_syntax,
        ),
        shell_assist_command_color: safe_hex_color(get("shellAssistCommandColor"), ""),
        shell_assist_argument_color: safe_hex_color(get("shellAssistArgumentColor"), ""),
        shell_assist_error_color: safe_hex_color(get("shellAssistErrorColor"), ""),
        shell_assist_list_view: bool_or_default(
            get("shellAssistListView"),
            defaults.shell_assist_list_view,
        ),
        toolchain_store_dir: safe_absolute_dir(get("toolchainStoreDir")),
        toolchain_store_config: bool_or_default(
            get("toolchainStoreConfig"),
            defaults.toolchain_store_config,
        ),
        toolchain_store_plugins: bool_or_default(
            get("toolchainStorePlugins"),
            defaults.toolchain_store_plugins,
        ),
        toolchain_store_category_dirs: safe_category_dirs(get("toolchainStoreCategoryDirs")),
        toolchain_store_disabled: get("toolchainStoreDisabled")
            .and_then(Value::as_str)
            .map(|text| sanitize_id_list(text, 64))
            .unwrap_or_else(|| defaults.toolchain_store_disabled.clone()),
        default_script_environment_id: safe_environment_id(get("defaultScriptEnvironmentId")),
        file_manager_id: safe_identifier(get("fileManagerId")),
        viewport_cols: integer_in_range(get("viewportCols"), 20, 1000, defaults.viewport_cols),
        viewport_rows: integer_in_range(get("viewportRows"), 5, 500, defaults.viewport_rows),
    }
}

/// Las preferencias guardadas en disco, ya validadas.
pub fn current() -> Preferences {
    sanitize_preferences(&Value::Object(crate::settings::load_settings()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_catalogo_de_temas_va_por_familias_de_al_menos_dos() {
        let ids: Vec<&str> = THEME_PRESETS.iter().map(|theme| theme.id).collect();
        assert_eq!(ids.len() % 5, 0, "{ids:?}");
        assert_eq!(ids[0], "silver", "el primero es el de respaldo");
        let mut listed: Vec<&str> = Vec::new();
        for (family, members) in THEME_FAMILIES {
            assert!(members.len() >= 2, "{family}");
            listed.extend(members.iter().copied());
        }
        // Cada tema en exactamente una familia y en el mismo orden.
        assert_eq!(listed, ids);
    }
    use serde_json::json;

    #[test]
    fn una_entrada_vacia_da_los_valores_de_fabrica() {
        assert_eq!(sanitize_preferences(&json!({})), Preferences::default());
        assert_eq!(sanitize_preferences(&Value::Null), Preferences::default());
    }

    #[test]
    fn toda_fuente_cae_en_iconos_y_emoji_antes_del_monospace_generico() {
        let mut ids = std::collections::HashSet::new();
        for font in FONT_FAMILIES.iter() {
            assert!(ids.insert(font.id), "id repetido: {}", font.id);
            assert!(
                font.css
                    .ends_with(&format!("{SYMBOL_FALLBACKS}, monospace")),
                "{} no termina en el respaldo de símbolos: {}",
                font.id,
                font.css
            );
            assert_eq!(font.css.matches("monospace").count(), 1, "{}", font.id);
        }
        // La fuente por defecto sigue existiendo y las Nerd Font se prueban
        // antes que la familia normal.
        assert!(FONT_FAMILIES
            .iter()
            .any(|font| font.id == Preferences::default().terminal_font_family));
        let jetbrains = FONT_FAMILIES
            .iter()
            .find(|font| font.id == "jetbrains")
            .unwrap();
        assert!(
            jetbrains.css.find("Nerd Font").unwrap()
                < jetbrains.css.find("'JetBrains Mono'").unwrap()
        );
    }

    /// La tabla de la documentación dice el valor de fábrica de verdad: al
    /// cambiar la base de los temas (20-12), ocho colores se quedaron con el
    /// de antes.
    #[test]
    fn la_documentacion_dice_el_valor_de_fabrica_de_cada_ajuste() {
        let doc = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
                "../documentacion/uso/configuracion/todos-los-ajustes-con-su-tipo-y-su-valor-de-fabrica.md",
            ),
        )
        .unwrap();
        let defaults: toml::Table = toml::from_str(DEFAULT_SETTINGS).unwrap();
        let mut documented = std::collections::BTreeSet::new();
        let mut wrong = Vec::new();
        for line in doc.lines().filter(|line| line.starts_with("| `")) {
            let cells: Vec<&str> = line.trim_matches('|').split(" | ").map(str::trim).collect();
            let shown = cells[cells.len() - 1].split('`').nth(1);
            for key in cells[0].split('`').skip(1).step_by(2) {
                let Some(real) = defaults.get(key) else {
                    continue;
                };
                documented.insert(key.to_string());
                let same = match real {
                    toml::Value::String(text) => {
                        shown.is_some_and(|shown| shown.trim_matches('"') == text)
                    }
                    toml::Value::Float(number) => {
                        shown.and_then(|shown| shown.parse().ok()) == Some(*number)
                    }
                    other => shown == Some(other.to_string().as_str()),
                };
                if !same {
                    wrong.push(format!("{key}: {} (es {real})", cells[cells.len() - 1]));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        let missing: Vec<_> = defaults
            .keys()
            .filter(|key| !documented.contains(*key))
            .collect();
        assert!(missing.is_empty(), "sin documentar: {missing:?}");
    }

    #[test]
    fn los_limites_que_eran_fijos_se_configuran_y_se_acotan() {
        let defaults = Preferences::default();
        assert_eq!(defaults.package_update_all_skip, "");
        assert_eq!(defaults.package_update_reminder_hours, 24);
        assert_eq!(defaults.low_disk_warn_gb, 5);
        assert_eq!(defaults.command_history_max, defaults.terminal_scrollback);
        assert_eq!(defaults.command_done_notice_seconds, 12);
        assert_eq!(defaults.busy_done_mark_seconds, 8);
        assert_eq!(defaults.agent_chat_max_open, 6);
        assert_eq!(defaults.agent_chat_max_attachments, 5);
        let custom = sanitize_preferences(&json!({
            "packageUpdateAllSkip": "Choco, pip,choco,mal id",
            "packageUpdateReminderHours": 0,
            "lowDiskWarnGb": -3,
            "commandHistoryMax": 9_999_999,
            "commandDoneNoticeSeconds": 0,
            "busyDoneMarkSeconds": 30,
            "agentChatMaxOpen": 0,
            "agentChatMaxAttachments": 99
        }));
        assert_eq!(custom.package_update_all_skip, "choco,pip");
        assert_eq!(custom.package_update_reminder_hours, 0);
        assert_eq!(custom.low_disk_warn_gb, 0);
        assert_eq!(custom.command_history_max, 100_000);
        assert_eq!(custom.command_done_notice_seconds, 0);
        assert_eq!(custom.busy_done_mark_seconds, 30);
        assert_eq!(custom.agent_chat_max_open, 1);
        assert_eq!(custom.agent_chat_max_attachments, 20);
    }

    #[test]
    fn la_carpeta_de_una_categoria_no_es_una_raiz_de_disco_ni_pisa_la_de_otra() {
        let (disco, caches, dentro, madre, ia, herramientas) = if cfg!(windows) {
            (
                r"E:\",
                r"E:\WT\caches",
                r"E:\wt\Caches\npm",
                r"E:\WT",
                r"E:\ia",
                r"D:\herramientas",
            )
        } else {
            (
                "/",
                "/datos/caches",
                "/datos/caches/npm",
                "/datos",
                "/datos/ia",
                "/otro/herramientas",
            )
        };
        let texto = [
            format!("caches={disco}"),
            format!("caches={caches}"),
            // Dentro de la de cachés (en Windows, sin mayúsculas), la misma o
            // conteniéndola: npm global y la caché de npm serían la misma
            // `npm`, y «Vaciar cachés» borraría lo de la otra.
            format!("tools={dentro}"),
            format!("plugins={caches}/"),
            format!("config={madre}"),
            format!("aiModels={ia}"),
            // Rechazada la primera, vale la siguiente de la misma categoría.
            format!("tools={herramientas}"),
        ]
        .join("\n");
        let prefs = sanitize_preferences(&json!({ "toolchainStoreCategoryDirs": texto }));
        assert_eq!(
            prefs.toolchain_store_category_dirs,
            format!("caches={caches}\naiModels={ia}\ntools={herramientas}")
        );
    }

    #[test]
    fn los_numeros_se_recortan_al_rango() {
        let prefs = sanitize_preferences(&json!({
            "terminalFontSize": 99,
            "terminalScrollback": 10,
            "scriptsHereDepth": -4,
            "viewportCols": 5000
        }));
        assert_eq!(prefs.terminal_font_size, 24);
        assert_eq!(prefs.terminal_scrollback, 1000);
        assert_eq!(prefs.scripts_here_depth, 0);
        assert_eq!(prefs.viewport_cols, 1000);
    }

    #[test]
    fn los_decimales_se_redondean_como_en_javascript() {
        let prefs = sanitize_preferences(&json!({
            "terminalLineHeight": 1.2345,
            "terminalLetterSpacing": 0.46
        }));
        assert_eq!(prefs.terminal_line_height, 1.23);
        assert_eq!(prefs.terminal_letter_spacing, 0.5);
    }

    #[test]
    fn la_altura_de_linea_admite_hasta_cinco() {
        let prefs = sanitize_preferences(&json!({
            "terminalLineHeight": 9.0
        }));
        assert_eq!(prefs.terminal_line_height, 5.0);
    }

    #[test]
    fn los_elementos_del_banner_se_validan_sin_duplicados_ni_valores_desconocidos() {
        let prefs = sanitize_preferences(&json!({
            "bannerHiddenItems": "gpu, cpu, gpu, inventado,storage"
        }));
        assert_eq!(prefs.banner_hidden_items, "cpu,gpu,storage");
    }

    #[test]
    fn ocultar_y_volver_a_mostrar_un_elemento_del_banner_deja_el_ajuste_igual() {
        let defaults = default_preferences();
        let shown = sanitize_preferences(&json!({
            "bannerHiddenItems": defaults.banner_hidden_items.replace("host,", "")
        }));
        let hidden_again = sanitize_preferences(&json!({
            "bannerHiddenItems": format!("{},host", shown.banner_hidden_items)
        }));
        assert_eq!(
            hidden_again.banner_hidden_items,
            defaults.banner_hidden_items
        );
    }

    #[test]
    fn todos_los_colores_del_tema_se_pueden_cambiar() {
        // 04-12: el fondo de lo activo de un tema (el amarillo oscuro del
        // antiguo «Alto contraste») venía del tema y no había forma de quitarlo.
        let gold = sanitize_preferences(&json!({ "themeId": "gold" }));
        assert_eq!(gold.accent_soft_color, "#4a3f0f");
        let custom = sanitize_preferences(&json!({
            "themeId": "gold",
            "accentSoftColor": "#123456",
            "uiDangerColor": "#ABCDEF",
            "uiWarningColor": "#010203",
            "uiSuccessColor": "#0a0b0c",
            "uiFavoriteColor": "#111111",
            "uiOnlineColor": "#222222"
        }));
        assert_eq!(custom.accent_soft_color, "#123456");
        assert_eq!(custom.ui_danger_color, "#abcdef");
        assert_eq!(custom.ui_warning_color, "#010203");
        assert_eq!(custom.ui_success_color, "#0a0b0c");
        assert_eq!(custom.ui_favorite_color, "#111111");
        assert_eq!(custom.ui_online_color, "#222222");
        let defaults = default_preferences();
        assert_eq!(defaults.ui_danger_color, STATUS_DANGER);
        assert_eq!(defaults.ui_online_color, STATUS_ONLINE);
        let broken = sanitize_preferences(&json!({ "uiWarningColor": "amarillo" }));
        assert_eq!(broken.ui_warning_color, STATUS_WARNING);
    }

    #[test]
    fn un_id_desconocido_cae_al_valor_por_defecto() {
        let prefs = sanitize_preferences(&json!({
            "themeId": "no-existe",
            "terminalFontFamily": "comic-sans",
            "uiDensity": "gigante",
            "language": "xx"
        }));
        assert_eq!(prefs.theme_id, "silver");
        assert_eq!(prefs.terminal_font_family, "ubuntu-mono");
        assert_eq!(prefs.ui_density, "comfortable");
        assert_eq!(prefs.language, "auto");
    }

    #[test]
    fn los_colores_del_tema_rellenan_los_que_faltan() {
        // Sin recolorear, el tema solo aporta el acento: fondo y texto son
        // los de la base neutra de «Negro y plata».
        let prefs = sanitize_preferences(&json!({ "themeId": "matrix", "themeRecolorAll": false }));
        assert_eq!(prefs.accent_color, "#3ddc45");
        assert_eq!(prefs.fastfetch_color, "#3ddc45");
        assert_eq!(prefs.terminal_cursor_color, "#3ddc45");
        assert_eq!(prefs.terminal_background, "#080808");
        assert_eq!(prefs.terminal_foreground, "#d7d7d7");
        assert_eq!(prefs.ui_background_color, "#080808");
        // Recoloreando manda la paleta completa; apagado es lo de fábrica (27-12).
        assert_eq!(sanitize_preferences(&json!({ "themeId": "matrix" })), prefs);
        let full = sanitize_preferences(&json!({ "themeId": "matrix", "themeRecolorAll": true }));
        assert_eq!(full.terminal_background, "#000000");
        assert_eq!(full.terminal_foreground, "#8ef78e");
    }

    #[test]
    fn pegar_cerrar_recuperar_y_ver_bien_vienen_puestos_y_se_apagan_uno_a_uno() {
        let defaults = Preferences::default();
        assert!(defaults.paste_warning && defaults.paste_warning_held);
        assert!(defaults.close_warning && defaults.restore_tabs && defaults.system_contrast);
        assert_eq!(defaults.screen_reader, "auto");
        assert_eq!(defaults.terminal_contrast, "aa");
        assert_eq!(defaults.shortcut_reopen_tab, "ctrl+shift+z");
        for key in [
            "pasteWarning",
            "pasteWarningHeld",
            "closeWarning",
            "restoreTabs",
            "systemContrast",
        ] {
            let off = sanitize_preferences(&json!({ key: false }));
            let on = [
                off.paste_warning,
                off.paste_warning_held,
                off.close_warning,
                off.restore_tabs,
                off.system_contrast,
            ];
            assert_eq!(on.iter().filter(|on| !**on).count(), 1, "{key}");
        }
        let chosen =
            sanitize_preferences(&json!({ "screenReader": "off", "terminalContrast": "aaa" }));
        assert_eq!(chosen.screen_reader, "off");
        assert_eq!(chosen.terminal_contrast, "aaa");
        let bad = sanitize_preferences(&json!({ "screenReader": true, "terminalContrast": "21" }));
        assert_eq!(bad.screen_reader, "auto");
        assert_eq!(bad.terminal_contrast, "aa");
    }

    #[test]
    fn el_menu_del_clic_derecho_se_elige_opcion_a_opcion() {
        // 20-12: de fábrica salen las de siempre; las dos nuevas, ocultas.
        let defaults = Preferences::default();
        assert_eq!(defaults.terminal_menu_hidden, "selectAll,clear");
        assert_eq!(defaults.terminal_right_click, "menu");
        assert_eq!(defaults.ui_font_family, "terminal");
        assert!(defaults.copy_on_select);
        let prefs = sanitize_preferences(&json!({
            "terminalMenuHidden": " paste ,nada,copy,paste,openDirectory",
            "terminalRightClick": "copyPaste",
            "uiFontFamily": "system",
        }));
        // En el orden del menú, sin repetir y sin lo desconocido.
        assert_eq!(prefs.terminal_menu_hidden, "copy,paste,openDirectory");
        assert_eq!(prefs.terminal_right_click, "copyPaste");
        assert_eq!(prefs.ui_font_family, "system");
        let empty = sanitize_preferences(&json!({ "terminalMenuHidden": "" }));
        assert_eq!(empty.terminal_menu_hidden, "");
        let bad = sanitize_preferences(&json!({
            "terminalRightClick": "borrar",
            "uiFontFamily": "comic",
            "terminalMenuHidden": 3,
        }));
        assert_eq!(bad.terminal_right_click, "menu");
        assert_eq!(bad.ui_font_family, "terminal");
        assert_eq!(bad.terminal_menu_hidden, "selectAll,clear");
    }

    #[test]
    fn de_fabrica_negro_y_plata_sin_recolorear_ni_alto_contraste() {
        // 20-12 y 27-12, Romen: el tema de fábrica es «Negro y plata», y las
        // dos casillas de Temas vienen apagadas.
        let defaults = Preferences::default();
        assert_eq!(defaults.theme_id, "silver");
        assert!(!defaults.theme_recolor_all);
        assert_eq!(defaults.skin_id, "");
        assert_eq!(defaults.skin_style, "");
        for (id, kept) in [("mi-tema", "mi-tema"), ("../mi-tema", "")] {
            let saved = sanitize_preferences(&json!({ "skinId": id, "skinStyle": id }));
            assert_eq!(
                (saved.skin_id.as_str(), saved.skin_style.as_str()),
                (kept, kept)
            );
        }
        assert!(!defaults.theme_high_contrast);
        let silver = &theme_by_id("silver").palette;
        assert_eq!(defaults.ui_background_color, silver.background);
        assert_eq!(defaults.ui_surface_color, silver.surface);
        assert_eq!(defaults.ui_text_color, silver.text);
        assert_eq!(defaults.terminal_background, silver.terminal_background);
    }

    #[test]
    fn cian_tecnico_recolorea_la_interfaz_cuando_se_pide() {
        // 20-12, Romen: «el tema cian técnico, aun con la opción de
        // recolorear toda la interfaz con el tema, no la recolorea».
        let cyan = theme_by_id("winslim");
        let neutral = &theme_by_id(NEUTRAL_THEME_ID).palette;
        let full = effective_palette(cyan, true);
        assert_ne!(full.background, neutral.background);
        assert_ne!(full.surface, neutral.surface);
        assert_ne!(full.text, neutral.text);
        let prefs = sanitize_preferences(&json!({ "themeId": "winslim", "themeRecolorAll": true }));
        assert_eq!(prefs.ui_background_color, cyan.palette.background);
        // Y sin recolorear, como cualquier otro, solo pone su acento.
        let only_accent = effective_palette(cyan, false);
        assert_eq!(only_accent.background, neutral.background);
        assert_eq!(only_accent.accent, cyan.palette.accent);
    }

    #[test]
    fn el_tema_de_alto_contraste_amarillo_pasa_a_la_casilla_de_alto_contraste() {
        // 20-12, Romen: «un tema amarillo, que no sea alto contraste, y
        // quitar el tema de alto contraste amarillo».
        assert!(THEME_PRESETS.iter().all(|theme| theme.id != "contrast"));
        let gold = theme_by_id("gold");
        assert_eq!(gold.id, "gold");
        assert!(THEME_FAMILIES
            .iter()
            .any(|(family, ids)| *family == "yellow" && ids.contains(&"gold")));
        // Quien lo tenía elegido conserva el alto contraste con la casilla.
        let old = sanitize_preferences(&json!({ "themeId": "contrast" }));
        assert_eq!(old.theme_id, NEUTRAL_THEME_ID);
        assert!(old.theme_high_contrast);
        // Si ya decidió la casilla, se respeta.
        let decided =
            sanitize_preferences(&json!({ "themeId": "contrast", "themeHighContrast": false }));
        assert!(!decided.theme_high_contrast);
        // La casilla vale con cualquier tema y no cambia los colores guardados.
        let any = sanitize_preferences(&json!({ "themeId": "crimson", "themeHighContrast": true }));
        assert!(any.theme_high_contrast);
        assert_eq!(any.theme_id, "crimson");
        assert_eq!(
            any.ui_text_color,
            theme_by_id(NEUTRAL_THEME_ID).palette.text
        );
    }

    #[test]
    fn los_temas_de_fabrica_comparten_la_base_neutra_salvo_el_acento() {
        let base = &theme_by_id(NEUTRAL_THEME_ID).palette;
        for theme in THEME_PRESETS.iter() {
            let palette = effective_palette(theme, false);
            assert_eq!(palette.accent, theme.palette.accent, "{}", theme.id);
            assert_eq!(palette.background, base.background, "{}", theme.id);
            assert_eq!(palette.text, base.text, "{}", theme.id);
            assert_eq!(
                effective_palette(theme, true).background,
                theme.palette.background
            );
        }
    }

    #[test]
    fn los_temas_propios_se_validan_y_se_pueden_elegir() {
        let ansi: Vec<String> = (0..16).map(|index| format!("#0000{index:02x}")).collect();
        let prefs = sanitize_preferences(&json!({
            "themeId": "custom-mio",
            "customThemes": [
                { "id": "custom-mio", "label": "  Mío  ", "palette": { "background": "#101010", "accent": "#FF0000", "text": "rojo" }, "ansi": ansi,
                  "colors": { "uiDangerColor": "#AA0000", "uiWarningColor": "naranja", "otra": "#000000" },
                  "parts": { "tab": { "background": "#112233", "radius": 9 }, "menu:vista": { "color": "#ffffff" } },
                  "shells": { "cmd": { "colors": { "terminalBackground": "#001122" } } } },
                { "id": "custom-mio", "label": "Repetido", "palette": {} },
                { "id": "../malo", "label": "Sin id válido", "palette": {}, "ansi": ["#000000"] },
                { "id": "custom-x", "label": "", "palette": {} },
                "no es un objeto"
            ],
        }));
        assert_eq!(prefs.theme_id, "custom-mio");
        let ids: Vec<&str> = prefs
            .custom_themes
            .iter()
            .map(|theme| theme.id.as_str())
            .collect();
        assert_eq!(ids.len(), 3, "{ids:?}");
        assert_eq!(ids[0], "custom-mio");
        assert!(ids.iter().all(|id| id.starts_with("custom-")));
        assert_eq!(prefs.custom_themes[0].label, "Mío");
        assert_eq!(prefs.custom_themes[0].ansi.len(), 16);
        // 27-12: un tema propio lleva también cursor y estados; lo inválido
        // y lo desconocido se descarta.
        assert_eq!(
            prefs.custom_themes[0].colors,
            [("uiDangerColor".to_string(), "#aa0000".to_string())].into()
        );
        assert_eq!(
            serde_json::to_value(&prefs.custom_themes[0].parts).unwrap(),
            json!({ "tab": { "background": "#112233" } })
        );
        assert_eq!(
            prefs.custom_themes[0].shells["cmd"].colors["terminalBackground"],
            "#001122"
        );
        assert!(
            prefs.custom_themes[2].ansi.is_empty(),
            "una paleta ANSI incompleta se descarta"
        );
        // Los colores que faltan salen del tema propio elegido.
        assert_eq!(prefs.ui_background_color, "#101010");
        assert_eq!(prefs.accent_color, "#ff0000");
        assert_eq!(
            prefs.ui_text_color,
            theme_by_id(NEUTRAL_THEME_ID).palette.text
        );
        // Un tema propio que ya no existe vuelve al de fábrica.
        let gone = sanitize_preferences(&json!({ "themeId": "custom-borrado" }));
        assert_eq!(gone.theme_id, Preferences::default().theme_id);
        assert!(
            serde_json::to_value(&prefs).unwrap()["customThemes"][0]["palette"]["surfaceAlt"]
                .is_string()
        );
    }

    #[test]
    fn los_colores_de_cada_pieza_y_de_cada_terminal_se_validan() {
        let prefs = sanitize_preferences(&json!({
            "themeParts": {
                "chat-question": { "background": "#223344", "color": "uiTextColor", "borderColor": "transparent", "hoverColor": "rojo", "size": 30, "css": "x" },
                "tab@cmd": { "activeBackground": "#102030" },
                "tab@otra": { "background": "#102030" },
                "menu:vista": { "background": "#102030" },
                "no-existe": { "background": "#102030" },
                "toolbar": { "background": "url(x)" },
                "tabs": "rojo"
            },
            "themeShells": {
                "powershell": { "colors": { "terminalBackground": "#012456", "uiTextColor": "#ffffff", "terminalCursorColor": "x" }, "ansi": ["#000000"] },
                "cmd": { "colors": {} },
                "otra": { "colors": { "terminalBackground": "#012456" } },
                "bash": { "ansi": 3 }
            },
        }));
        assert_eq!(
            serde_json::to_value(&prefs.theme_parts).unwrap(),
            json!({
                "chat-question": { "background": "#223344", "color": "uiTextColor", "borderColor": "transparent" },
                "tab@cmd": { "activeBackground": "#102030" }
            })
        );
        assert_eq!(
            serde_json::to_value(&prefs.theme_shells).unwrap(),
            json!({ "powershell": { "colors": { "terminalBackground": "#012456" } } })
        );
        let plain = Preferences::default();
        assert!(plain.theme_parts.is_empty() && plain.theme_shells.is_empty());
    }

    #[test]
    fn la_paleta_ansi_y_la_fuente_propia_se_validan() {
        let ansi: Vec<String> = (0..16).map(|_| "#ABCDEF".to_string()).collect();
        let prefs = sanitize_preferences(&json!({
            "terminalAnsiColors": ansi,
            "terminalFontCustom": "  Cascadia   Code PL ",
        }));
        assert_eq!(prefs.terminal_ansi_colors.len(), 16);
        assert_eq!(prefs.terminal_ansi_colors[0], "#abcdef");
        assert_eq!(prefs.terminal_font_custom, "Cascadia Code PL");
        let bad = sanitize_preferences(&json!({
            "terminalAnsiColors": ["#000000", "#ffffff"],
            "terminalFontCustom": "Arial', serif; x: url(y)",
        }));
        assert!(bad.terminal_ansi_colors.is_empty());
        assert!(bad.terminal_font_custom.is_empty());
    }

    #[test]
    fn solo_se_acepta_hexadecimal_de_seis_digitos() {
        let prefs = sanitize_preferences(&json!({
            "accentColor": "#ABCDEF",
            "fastfetchColor": "#123ABC",
            "terminalBackground": "rojo",
            "terminalForeground": "#fff"
        }));
        assert_eq!(prefs.accent_color, "#abcdef");
        assert_eq!(prefs.fastfetch_color, "#123abc");
        // Lo inválido cae en el color del tema de fábrica («Negro y plata»).
        assert_eq!(prefs.terminal_background, "#080808");
        assert_eq!(prefs.terminal_foreground, "#d7d7d7");
    }

    #[test]
    fn los_booleanos_respetan_su_lado_por_defecto() {
        let prefs = sanitize_preferences(&json!({
            "autoStartDocker": "no",
            "copyOnSelect": "si",
            "showSystemBanner": false,
            "autoOpenFirstGroup": true
        }));
        // Una entrada que no sea booleana conserva el valor de fábrica...
        assert!(!prefs.auto_start_docker);
        assert!(!prefs.show_system_banner);
        // (encendido de fábrica desde el 22-11)
        assert!(prefs.copy_on_select);
        assert!(prefs.auto_open_first_group);
    }

    #[test]
    fn los_enlaces_vienen_activados_y_con_confirmacion() {
        let defaults = Preferences::default();
        assert!(defaults.terminal_links && defaults.terminal_links_confirm);
        let prefs = sanitize_preferences(&json!({
            "terminalLinks": "no",
            "terminalLinksConfirm": false
        }));
        assert!(
            prefs.terminal_links,
            "un valor no booleano conserva el de fábrica"
        );
        assert!(!prefs.terminal_links_confirm);
    }

    #[test]
    fn las_sondas_van_con_prioridad_baja_y_en_automatico_de_fabrica() {
        let defaults = Preferences::default();
        assert!(defaults.probe_low_priority);
        assert_eq!(defaults.probe_max_parallel, 0);
        let prefs =
            sanitize_preferences(&json!({ "probeMaxParallel": 500, "probeLowPriority": false }));
        assert_eq!(prefs.probe_max_parallel, 64);
        assert!(!prefs.probe_low_priority);
    }

    #[test]
    fn las_pestanas_ocupadas_vienen_como_se_pidio_y_se_limpian() {
        let defaults = Preferences::default();
        assert!(defaults.busy_tab_rename && defaults.busy_tab_color);
        assert_eq!(
            (
                defaults.busy_tab_seconds,
                defaults.busy_tab_seconds_low_power
            ),
            (5, 10)
        );
        assert_eq!(
            (
                defaults.command_done_seconds,
                defaults.command_done_seconds_low_power
            ),
            (10, 20)
        );
        assert!(defaults.command_done_notice && defaults.command_done_other_tab);
        // Agrupar cambia lo que se ve: apagado de fábrica.
        assert!(!defaults.busy_tab_group && defaults.busy_tab_ungroup);
        assert!(defaults.busy_tab_colors.contains("logs=blue"));
        assert!(defaults
            .busy_tab_exclude
            .split(',')
            .any(|item| item == "vim"));
        let prefs = sanitize_preferences(&json!({
            "busyTabSeconds": 0,
            "busyTabRules": "ping=red\u{0007};kubectl logs=pink",
            "busyTabExclude": "",
            "busyTabColors": 5
        }));
        assert_eq!(prefs.busy_tab_seconds, 1);
        assert_eq!(prefs.busy_tab_rules, "ping=red;kubectl logs=pink");
        assert!(prefs.busy_tab_exclude.is_empty(), "una lista vacía vale");
        assert_eq!(prefs.busy_tab_colors, defaults.busy_tab_colors);
    }

    #[test]
    fn python_usa_el_ancho_visible_de_fabrica_y_se_puede_apagar() {
        assert!(Preferences::default().python_repl_visible_width);
        let off = sanitize_preferences(&json!({ "pythonReplVisibleWidth": false }));
        assert!(!off.python_repl_visible_width);
        let invalid = sanitize_preferences(&json!({ "pythonReplVisibleWidth": "no" }));
        assert!(
            invalid.python_repl_visible_width,
            "un valor no booleano conserva el de fábrica"
        );
    }

    #[test]
    fn las_ordenes_de_las_acciones_salen_de_una_vez_de_fabrica() {
        // Encendido de fábrica desde el 15-11 (Romen: «ponlo activado por
        // defecto»); apagado, se ven escribir como las repinta la shell.
        assert!(Preferences::default().action_commands_at_once);
        let off = sanitize_preferences(&json!({ "actionCommandsAtOnce": false }));
        assert!(!off.action_commands_at_once);
        let invalid = sanitize_preferences(&json!({ "actionCommandsAtOnce": "no" }));
        assert!(
            invalid.action_commands_at_once,
            "un valor no booleano conserva el de fábrica"
        );
    }

    #[test]
    fn el_chat_de_agentes_y_el_consejero_vienen_activados() {
        let defaults = Preferences::default();
        assert!(defaults.agent_chat);
        // Encendido de fábrica desde el 13-11 (Romen): solo ofrece preguntar.
        assert!(defaults.agent_chat_advisor);
        // El botón de la barra se ve de fábrica: sin él, Romen no encontraba
        // cómo abrir el chat.
        assert!(defaults.show_agent_chat_button);
        // Recordar la conversación, de fábrica (13-11).
        assert!(defaults.agent_chat_remember);
        assert!(defaults.agent_chat_history);
        assert!(defaults.agent_chat_restore);
        assert!(defaults.agent_chat_native_sessions);
        // La pregunta de ayuda se deja escrita de fábrica (24-11).
        assert!(!defaults.agent_chat_advisor_send);
        // Mejoras del chat y limpieza de lo regenerable (24-11).
        assert!(!defaults.agent_chat_auto_title);
        assert!(defaults.agent_chat_show_resumed);
        assert!(defaults.agent_chat_pin_help);
        assert!(!defaults.agent_chat_forget_native);
        assert!(!defaults.agent_chat_cleanup);
        assert!(!defaults.regenerable_auto_clean);
        assert!(defaults.regenerable_clean_caches);
        assert!(defaults.regenerable_clean_downloads);
        assert!(defaults.regenerable_clean_detection);
        assert!(defaults.regenerable_clean_logs);
        assert_eq!(defaults.agent_chat_cleanup_days, 90);
        assert_eq!(defaults.agent_chat_help_max_days, 0);
        assert_eq!(defaults.agent_chat_help_max_messages, 0);
        assert_eq!(defaults.regenerable_auto_clean_days, 30);
        // Editar la carpeta, apagado de fábrica: los agentes solo leen.
        assert!(!defaults.agent_chat_can_edit);
        // Acceso completo, apagado de fábrica (14-11).
        assert!(!defaults.agent_chat_allow_bypass);
        // Ofrecer el ayudante de la shell, encendido de fábrica (14-11).
        assert!(defaults.offer_shell_assist);
        assert!(!sanitize_preferences(&json!({ "offerShellAssist": false })).offer_shell_assist);
        // Ofrecer gsudo, encendido de fábrica (14-11).
        assert!(defaults.offer_gsudo);
        assert!(!sanitize_preferences(&json!({ "offerGsudo": false })).offer_gsudo);
        // La guía en las pestañas de las IA y el control, encendidos (14-11).
        assert!(defaults.agent_tab_guide && defaults.agent_control);
        assert!(!sanitize_preferences(&json!({ "agentControl": false })).agent_control);
    }

    #[test]
    fn abrir_desde_fuera_y_las_asociaciones_se_sanean() {
        let defaults = default_preferences();
        assert!(defaults.external_control);
        assert_eq!(defaults.external_open_target, "tab");
        assert_eq!(defaults.association_editor, "");
        assert_eq!(defaults.script_run_commands, "");
        assert_eq!(defaults.package_update_muted_sources, "");
        assert_eq!(
            sanitize_preferences(
                &json!({ "packageUpdateMutedSources": "Choco, pip,choco,mal id,;x" })
            )
            .package_update_muted_sources,
            "choco,pip,x"
        );
        let prefs = sanitize_preferences(&json!({
            "externalControl": false,
            "externalOpenTarget": "pantalla",
            "associationEditor": "nvim {file}\u{7}",
            "scriptRunCommands": "PY = uv run {file}\nmal\n.mysh=mysh --x {file}\u{1b}",
        }));
        assert!(!prefs.external_control);
        assert_eq!(
            prefs.external_open_target, "tab",
            "lo desconocido vuelve al de fábrica"
        );
        assert_eq!(prefs.association_editor, "nvim {file}");
        assert_eq!(
            prefs.script_run_commands,
            "py=uv run {file}\nmysh=mysh --x {file}"
        );
        let prefs = sanitize_preferences(&json!({
            "externalOpenTarget": "window",
            "scriptRunCommands": "",
        }));
        assert_eq!(prefs.external_open_target, "window");
        assert_eq!(prefs.script_run_commands, "", "vaciarlo vale");
        // La guía para los agentes, encendida de fábrica (14-11).
        assert!(defaults.agent_chat_guide);
        assert!(!sanitize_preferences(&json!({ "agentChatGuide": false })).agent_chat_guide);
        let changed = sanitize_preferences(&json!({
            "agentChat": false,
            "agentChatAdvisor": false,
            "showAgentChatButton": false,
            "agentChatRemember": false,
            "agentChatCanEdit": true,
            "agentChatAllowBypass": true
        }));
        assert!(!changed.agent_chat);
        assert!(!changed.agent_chat_advisor);
        assert!(!changed.show_agent_chat_button);
        assert!(!changed.agent_chat_remember);
        assert!(changed.agent_chat_can_edit);
        assert!(changed.agent_chat_allow_bypass);
        // Un valor que no es booleano no lo enciende.
        assert!(
            !sanitize_preferences(&json!({ "agentChatAllowBypass": "sí" })).agent_chat_allow_bypass
        );
    }

    #[test]
    fn ofrecer_la_clave_de_una_ia_viene_activado_y_se_puede_apagar() {
        assert!(Preferences::default().ai_key_offer);
        // Los dos avisos nuevos del 17-11, encendidos de fábrica y apagables.
        let defaults = Preferences::default();
        assert!(
            defaults.suggest_missing_tools
                && defaults.offer_portable_profile
                && defaults.offer_profile_update
        );
        let off = sanitize_preferences(
            &json!({ "suggestMissingTools": false, "offerPortableProfile": false, "offerProfileUpdate": false }),
        );
        assert!(
            !off.suggest_missing_tools && !off.offer_portable_profile && !off.offer_profile_update
        );
        assert!(!sanitize_preferences(&json!({ "aiKeyOffer": false })).ai_key_offer);
        // 21-12: el aviso de virtualización al abrir WSL.
        assert!(defaults.check_wsl_virtualization);
        assert!(
            !sanitize_preferences(&json!({ "checkWslVirtualization": false }))
                .check_wsl_virtualization
        );
    }

    #[test]
    fn el_id_de_entorno_rechaza_caracteres_de_control() {
        let prefs = sanitize_preferences(&json!({ "defaultEnvironmentId": "wsl\u{7}Ubuntu" }));
        assert_eq!(prefs.default_environment_id, "");

        let prefs = sanitize_preferences(&json!({ "defaultEnvironmentId": "  wsl:Ubuntu  " }));
        assert_eq!(prefs.default_environment_id, "wsl:Ubuntu");
    }

    #[test]
    fn el_id_de_gestor_solo_admite_letras_numeros_y_guiones() {
        assert_eq!(
            sanitize_preferences(&json!({ "fileManagerId": "nautilus" })).file_manager_id,
            "nautilus"
        );
        assert_eq!(
            sanitize_preferences(&json!({ "fileManagerId": "../../bin/sh" })).file_manager_id,
            ""
        );
    }

    #[test]
    fn el_json_conserva_los_nombres_de_la_version_electron() {
        let text = serde_json::to_string(&Preferences::default()).unwrap();
        let parsed: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed["terminalFontSize"], json!(12));
        assert_eq!(parsed["scriptsHereDepth"], json!(3));
        assert_eq!(parsed["viewportRows"], json!(24));
        assert_eq!(parsed["clearReprintBanner"], json!(true));
        assert_eq!(parsed["showDependenciesPanel"], json!(true));
        assert_eq!(parsed["showProjectsPanel"], json!(true));
        assert_eq!(parsed["showScriptsPanel"], json!(true));
        assert_eq!(parsed["ltoolsEnabled"], json!(false));
        assert_eq!(parsed["showExplorerPanel"], json!(true));
    }

    #[test]
    fn los_atajos_se_normalizan_para_todos_los_teclados() {
        let prefs = sanitize_preferences(&json!({
            "shortcutNewTab": " SHIFT + CTRL + T ",
            "shortcutCyclePanes": "ctrl+shift+backslash"
        }));
        assert_eq!(prefs.shortcut_new_tab, "ctrl+shift+t");
        assert_eq!(prefs.shortcut_cycle_panes, "ctrl+shift+backslash");
    }

    #[test]
    fn la_paleta_de_comandos_tiene_atajo_de_fabrica_editable() {
        // El TOML lo escribe como se lee; la preferencia, en su forma guardada.
        assert!(DEFAULT_SETTINGS.contains(r#"shortcutCommandPalette = "Ctrl+Shift+P""#));
        assert_eq!(
            Preferences::default().shortcut_command_palette,
            "ctrl+shift+p"
        );
        let parsed: Value =
            serde_json::from_str(&serde_json::to_string(&Preferences::default()).unwrap()).unwrap();
        assert_eq!(parsed["shortcutCommandPalette"], json!("ctrl+shift+p"));
        assert_eq!(
            sanitize_preferences(&json!({ "shortcutCommandPalette": " alt + SHIFT + k " }))
                .shortcut_command_palette,
            "alt+shift+k"
        );
        // Un valor que no es un atajo vuelve al de fábrica en vez de dejar la
        // paleta sin forma de abrirse con el teclado.
        assert_eq!(
            sanitize_preferences(&json!({ "shortcutCommandPalette": "p" }))
                .shortcut_command_palette,
            "ctrl+shift+p"
        );
        // Vaciarlo con «×» sí la deja sin atajo: es una decisión explícita.
        assert_eq!(
            sanitize_preferences(&json!({ "shortcutCommandPalette": "" })).shortcut_command_palette,
            ""
        );
    }

    #[test]
    fn guardar_sin_tocar_nada_no_cambia_ninguna_preferencia() {
        // Suite `nuevas`, build 91: tras guardar desde Ajustes, settings_get
        // devolvía todos los atajos de fábrica cambiados («Ctrl+Shift+P» →
        // «ctrl+shift+p»). Lo que sale de sanear tiene que volver igual.
        for profile in [
            json!({}),
            serde_json::to_value(Preferences::default()).unwrap(),
        ] {
            let first = serde_json::to_value(sanitize_preferences(&profile)).unwrap();
            let second = serde_json::to_value(sanitize_preferences(&first)).unwrap();
            let Value::Object(first) = first else {
                unreachable!()
            };
            let changed: Vec<_> = first
                .iter()
                .filter(|(key, value)| second.get(key.as_str()) != Some(value))
                .map(|(key, value)| format!("{key}: {value} → {}", second[key.as_str()]))
                .collect();
            assert!(changed.is_empty(), "{changed:#?}");
        }
    }

    #[test]
    fn un_atajo_vacio_queda_sin_asignar_y_uno_invalido_vuelve_al_de_fabrica() {
        let defaults = Preferences::default();
        let prefs = sanitize_preferences(&json!({
            "shortcutNewTab": "",
            "shortcutSearchTerminal": "   ",
            "shortcutToggleTerminalOnly": "",
            "shortcutToggleExplorer": "p",
            "shortcutCyclePanes": "Ctrl+Shift+TeclaInventada",
            "shortcutNextTab": 5,
            "shortcutPreviousTab": null
        }));
        assert_eq!(prefs.shortcut_new_tab, "");
        assert_eq!(prefs.shortcut_search_terminal, "", "solo espacios = vacío");
        assert_eq!(prefs.shortcut_toggle_terminal_only, "");
        let factory = |value: &str| canonical_shortcut(value).unwrap();
        assert_eq!(
            prefs.shortcut_toggle_explorer,
            factory(&defaults.shortcut_toggle_explorer)
        );
        assert_eq!(
            prefs.shortcut_cycle_panes,
            factory(&defaults.shortcut_cycle_panes)
        );
        assert_eq!(
            prefs.shortcut_next_tab,
            factory(&defaults.shortcut_next_tab)
        );
        assert_eq!(
            prefs.shortcut_previous_tab,
            factory(&defaults.shortcut_previous_tab)
        );
        // Una clave ausente (perfil antiguo) recibe el de fábrica.
        assert_eq!(prefs.shortcut_command_palette, "ctrl+shift+p");

        // `settings:save` sanea, guarda el JSON y lo vuelve a sanear al
        // releerlo: el vacío tiene que sobrevivir a esa ida y vuelta.
        let reloaded = sanitize_preferences(&serde_json::to_value(&prefs).unwrap());
        assert_eq!(reloaded.shortcut_new_tab, "");
        assert_eq!(reloaded.shortcut_search_terminal, "");
        assert_eq!(reloaded.shortcut_toggle_terminal_only, "");
    }

    #[test]
    fn los_atajos_de_panel_vacios_no_disparan_la_migracion() {
        let cleared = sanitize_preferences(&json!({
            "shortcutPaneLeft": "",
            "shortcutPaneRight": "",
            "shortcutPaneUp": "",
            "shortcutPaneDown": ""
        }));
        assert_eq!(cleared.shortcut_pane_left, "");
        assert_eq!(cleared.shortcut_pane_right, "");
        assert_eq!(cleared.shortcut_pane_up, "");
        assert_eq!(cleared.shortcut_pane_down, "");

        // Un conjunto heredado al que el usuario quitó un atajo ya es
        // personal: no se migra y el hueco se conserva.
        let partial = sanitize_preferences(&json!({
            "shortcutPaneLeft": "Alt+ArrowLeft",
            "shortcutPaneRight": "Alt+ArrowRight",
            "shortcutPaneUp": "Alt+ArrowUp",
            "shortcutPaneDown": ""
        }));
        assert_eq!(partial.shortcut_pane_left, "alt+arrowleft");
        assert_eq!(partial.shortcut_pane_down, "");

        let partial_mnemonic = sanitize_preferences(&json!({
            "shortcutPaneLeft": "",
            "shortcutPaneRight": "Ctrl+Alt+L",
            "shortcutPaneUp": "Ctrl+Alt+K",
            "shortcutPaneDown": "Ctrl+Alt+J"
        }));
        assert_eq!(partial_mnemonic.shortcut_pane_left, "");
        assert_eq!(partial_mnemonic.shortcut_pane_right, "ctrl+alt+l");
    }

    #[test]
    fn migra_solo_el_conjunto_completo_de_atajos_de_flechas_heredado() {
        let migrated = sanitize_preferences(&json!({
            "shortcutPaneLeft": "Alt+ArrowLeft",
            "shortcutPaneRight": "Alt+ArrowRight",
            "shortcutPaneUp": "Alt+ArrowUp",
            "shortcutPaneDown": "Alt+ArrowDown"
        }));
        assert_eq!(migrated.shortcut_pane_left, "ctrl+alt+arrowleft");
        assert_eq!(migrated.shortcut_pane_right, "ctrl+alt+arrowright");
        assert_eq!(migrated.shortcut_pane_up, "ctrl+alt+arrowup");
        assert_eq!(migrated.shortcut_pane_down, "ctrl+alt+arrowdown");

        let restored = sanitize_preferences(&json!({
            "shortcutPaneLeft": "Ctrl+Alt+H",
            "shortcutPaneRight": "Ctrl+Alt+L",
            "shortcutPaneUp": "Ctrl+Alt+K",
            "shortcutPaneDown": "Ctrl+Alt+J"
        }));
        assert_eq!(restored.shortcut_pane_left, "ctrl+alt+arrowleft");
        assert_eq!(restored.shortcut_pane_right, "ctrl+alt+arrowright");
        assert_eq!(restored.shortcut_pane_up, "ctrl+alt+arrowup");
        assert_eq!(restored.shortcut_pane_down, "ctrl+alt+arrowdown");

        // 22-11: el W/A/S/D de fábrica anterior también pasa al nuevo.
        let wasd = sanitize_preferences(&json!({
            "shortcutPaneLeft": "Ctrl+A",
            "shortcutPaneRight": "Ctrl+D",
            "shortcutPaneUp": "Ctrl+W",
            "shortcutPaneDown": "Ctrl+S"
        }));
        assert_eq!(wasd.shortcut_pane_left, "ctrl+alt+arrowleft");
        assert_eq!(wasd.shortcut_pane_down, "ctrl+alt+arrowdown");
        // Uno parcial es personal y se respeta.
        let partial_wasd = sanitize_preferences(&json!({
            "shortcutPaneLeft": "Ctrl+A",
            "shortcutPaneRight": "Ctrl+D",
            "shortcutPaneUp": "Ctrl+W",
            "shortcutPaneDown": "Ctrl+Alt+S"
        }));
        assert_eq!(
            partial_wasd.shortcut_pane_left.to_ascii_lowercase(),
            "ctrl+a"
        );

        let custom = sanitize_preferences(&json!({
            "shortcutPaneLeft": "Alt+ArrowLeft",
            "shortcutPaneRight": "Alt+ArrowRight",
            "shortcutPaneUp": "Alt+ArrowUp",
            "shortcutPaneDown": "Ctrl+Alt+S"
        }));
        assert_eq!(custom.shortcut_pane_left, "alt+arrowleft");
        assert_eq!(custom.shortcut_pane_down, "ctrl+alt+s");
    }

    #[test]
    fn cada_panel_se_puede_desactivar_sin_afectar_a_los_demas() {
        let prefs = sanitize_preferences(&json!({
            "showDependenciesPanel": false,
            "showProjectsPanel": true,
            "showScriptsPanel": false,
            "ltoolsEnabled": true,
            "showExplorerPanel": false
        }));
        assert!(!prefs.show_dependencies_panel);
        assert!(prefs.show_projects_panel);
        assert!(!prefs.show_scripts_panel);
        assert!(prefs.ltools_enabled);
        assert!(!prefs.show_explorer_panel);
    }

    #[test]
    fn los_ids_de_tema_y_fuente_son_unicos() {
        let mut ids: Vec<&str> = THEME_PRESETS.iter().map(|theme| theme.id).collect();
        let total = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), total);
        assert_eq!(total, 15);
    }
}
