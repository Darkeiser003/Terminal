//! Parser estricto de comandos de la aplicación. No interpreta sintaxis de la
//! shell: acepta líneas completas con `:` y el alias público del desarrollador.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InternalCommand {
    pub action: String,
    pub argument: Option<String>,
}

pub fn parse(line: &str) -> Option<InternalCommand> {
    let trimmed = line.trim();
    // Los comandos de control de la aplicación empiezan por `:`. El crédito
    // del desarrollador es la única excepción deliberada: funciona como
    // easter-egg escribiendo el alias directamente (también con `@`).
    // Al exigir una línea completa no secuestramos comandos reales de la shell
    // que simplemente contengan esos nombres como parte de una orden.
    let prefixed = trimmed.starts_with(':');
    let body = trimmed.strip_prefix(':').unwrap_or(trimmed);
    let mut parts = body.split_whitespace();
    let raw_name = parts.next()?;
    let name = raw_name
        .strip_prefix('@')
        .unwrap_or(raw_name)
        .to_ascii_lowercase();
    let argument = parts.collect::<Vec<_>>().join(" ");
    let argument = (!argument.is_empty()).then_some(argument);
    let windows_collaborator_credit = cfg!(windows) && name == "christianlg97";
    if !prefixed && name != "darkeiser003" && !windows_collaborator_credit {
        return None;
    }
    let action = match name.as_str() {
        "config" | "settings" if argument.is_none() => "config",
        "reload" if argument.is_none() => "reload",
        "repl" if argument.is_some() => "repl",
        "shell" | "env" | "environment" => "shell",
        "alias" if argument.is_none() => "alias",
        "help" => "help",
        "banner" => "banner",
        "quick-actions" | "quickactions" => "quickActions",
        "ltools" | "tools" => "ltools",
        "panel" | "open" => "panel",
        // Los colores.
        "style" | "estilo" => "style",
        // La ventana entera: `:theme default` devuelve la de siempre.
        "theme" | "tema" => "theme",
        "font" | "fuente" => "font",
        "language" | "lang" | "idioma" => "language",
        "terminal" | "term" => "terminal",
        // Cualquier ajuste por su nombre: `:set` los lista, `:set clave` lo
        // enseña y `:set clave valor` lo cambia (lo valida el backend).
        "set" | "ajuste" | "pref" => "set",
        // El chat lateral con los agentes de IA: lo muestra u oculta.
        "chat" | "agentes" | "agents" if argument.is_none() => "chat",
        // Fijar o desfijar un chat del historial (24-11): `:chat pin help`,
        // `:chat unpin <id>`. También lo puede pedir una IA con `--ctl`.
        "chat" | "agentes" | "agents" if chat_pin_argument(argument.as_deref()) => "chatPin",
        "panes" | "layout" | "grid" => "panes",
        // El tamaño de toda la interfaz (12-12): lo mismo que sus atajos y
        // que la entrada de la paleta, que ya enseñaba `:ui-scale +`.
        "ui-scale" | "uiscale" | "scale" | "zoom" | "escala" => "uiScale",
        // Los atajos de teclado con su tecla actual (12-12).
        "keys" | "shortcuts" | "atajos" => "keys",
        // La terminal predeterminada de Windows (13-12, Romen: «no podemos
        // incluir funciones que funcionaran en una pequeña parte de los
        // equipos solo… que se configure mediante comandos»): fuera de
        // Ajustes, solo por orden. Sin argumento enseña el estado; `open`
        // abre la página de Windows.
        "default-terminal" | "defterm" | "terminal-predeterminada"
            if cfg!(windows) && default_terminal_argument(argument.as_deref()) =>
        {
            "defaultTerminal"
        }
        "explorer-here" => "openDirectory",
        "explorerhere" => "openDirectory",
        "open-here" => "openDirectory",
        "openhere" => "openDirectory",
        "reveal-here" => "openDirectory",
        "darkeiser003" if argument.is_none() => "darkeiser003",
        "christianlg97" if cfg!(windows) && !prefixed && argument.is_none() => "christianlg97",
        _ => return None,
    };
    if action == "openDirectory" && argument.is_some() {
        return None;
    }
    Some(InternalCommand {
        action: action.into(),
        argument,
    })
}

/// `:default-terminal` sin nada (el estado), `open`/`abrir` (la página de
/// Windows), `on`/`off` (WTerminal como terminal predeterminada, 15-12),
/// `admin on|off` (también las consolas de administrador) y `banner on|off`
/// (el banner en las shells traspasadas).
fn default_terminal_argument(argument: Option<&str>) -> bool {
    let Some(value) = argument else {
        return true;
    };
    let value = value.to_ascii_lowercase();
    let words: Vec<&str> = value.split_whitespace().collect();
    let switch = |word: &str| matches!(word, "on" | "off" | "si" | "sí" | "no");
    match words.as_slice() {
        [single] => matches!(*single, "open" | "abrir") || switch(single),
        [scope, state] => matches!(*scope, "admin" | "administrador" | "banner") && switch(state),
        _ => false,
    }
}

/// `pin <help|id>` o `unpin <help|id>`: el id, solo letras, números y guiones.
fn chat_pin_argument(argument: Option<&str>) -> bool {
    let mut words = argument.unwrap_or_default().split_whitespace();
    let verb = words.next().unwrap_or_default().to_ascii_lowercase();
    let target = words.next().unwrap_or_default();
    matches!(verb.as_str(), "pin" | "unpin" | "fijar" | "desfijar")
        && !target.is_empty()
        && target.len() <= 64
        && target
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
        && words.next().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_terminal_predeterminada_solo_se_maneja_por_orden_en_windows() {
        let status = parse(":default-terminal");
        let open = parse(":terminal-predeterminada abrir");
        if cfg!(windows) {
            assert_eq!(status.unwrap().action, "defaultTerminal");
            let open = open.unwrap();
            assert_eq!(open.action, "defaultTerminal");
            assert_eq!(open.argument.as_deref(), Some("abrir"));
            assert!(parse(":defterm borrar").is_none());
            // 15-12: encender y apagar, también lo de administrador y el banner.
            for valid in [
                ":default-terminal on",
                ":defterm no",
                ":default-terminal admin on",
                ":terminal-predeterminada banner off",
            ] {
                assert_eq!(parse(valid).unwrap().action, "defaultTerminal", "{valid}");
            }
            for invalid in [":defterm admin", ":defterm banner tal", ":defterm on off x"] {
                assert!(parse(invalid).is_none(), "{invalid}");
            }
        } else {
            assert!(status.is_none() && open.is_none());
        }
    }

    #[test]
    fn fijar_y_desfijar_chats() {
        let pin = parse(":chat unpin help").unwrap();
        assert_eq!(pin.action, "chatPin");
        assert_eq!(pin.argument.as_deref(), Some("unpin help"));
        assert_eq!(parse(":chat pin c-abc-123").unwrap().action, "chatPin");
        assert!(parse(":chat pin ../x").is_none());
        assert!(parse(":chat borrar todo").is_none());
        assert_eq!(parse(":chat").unwrap().action, "chat");
    }

    #[test]
    fn reconoce_el_vocabulario_y_normaliza_espacios() {
        assert_eq!(
            parse(" :REPL   python  ").unwrap().argument.as_deref(),
            Some("python")
        );
        assert_eq!(parse(":config").unwrap().action, "config");
        assert_eq!(parse(":settings").unwrap().action, "config");
        assert_eq!(parse(":reload").unwrap().action, "reload");
        assert_eq!(parse(":shell powershell").unwrap().action, "shell");
        assert_eq!(parse(":env list").unwrap().action, "shell");
        assert_eq!(
            parse(":help paquetes").unwrap().argument.as_deref(),
            Some("paquetes")
        );
        assert_eq!(parse(":alias").unwrap().action, "alias");
        assert_eq!(
            parse(":quick-actions toggle").unwrap().action,
            "quickActions"
        );
        assert_eq!(
            parse(":quickactions off").unwrap().argument.as_deref(),
            Some("off")
        );
        assert_eq!(parse(":ltools").unwrap().action, "ltools");
        assert_eq!(parse(":tools").unwrap().action, "ltools");
        assert_eq!(parse(":open deps").unwrap().action, "panel");
        assert_eq!(parse(":style list").unwrap().action, "style");
        assert_eq!(parse(":theme default").unwrap().action, "theme");
        assert_eq!(parse(":font jetbrains").unwrap().action, "font");
        assert_eq!(parse(":lang es").unwrap().action, "language");
        assert_eq!(parse(":terminal fontsize 14").unwrap().action, "terminal");
        assert_eq!(parse(":layout 4").unwrap().action, "panes");
        assert_eq!(parse(":set").unwrap().action, "set");
        assert_eq!(
            parse(":ajuste actionCommandsAtOnce on")
                .unwrap()
                .argument
                .as_deref(),
            Some("actionCommandsAtOnce on")
        );
        assert_eq!(parse(":pref list python").unwrap().action, "set");
        assert_eq!(parse(":chat").unwrap().action, "chat");
        assert_eq!(parse(":agentes").unwrap().action, "chat");
        assert_eq!(parse(":banner preset compact").unwrap().action, "banner");
        assert_eq!(
            parse(":banner preset compact").unwrap().argument.as_deref(),
            Some("preset compact")
        );
        assert_eq!(parse(":explorer-here").unwrap().action, "openDirectory");
        assert_eq!(parse(":open-here").unwrap().action, "openDirectory");
    }

    #[test]
    fn el_tamano_de_la_interfaz_y_los_atajos_tienen_su_orden() {
        // La paleta enseñaba `:ui-scale +` sin que existiera: la shell lo
        // recibía como una orden suya.
        for line in [
            ":ui-scale +",
            ":ui-scale",
            ":zoom 150",
            ":scale reset",
            ":escala -",
        ] {
            assert_eq!(parse(line).unwrap().action, "uiScale", "{line}");
        }
        assert_eq!(parse(":zoom 150").unwrap().argument.as_deref(), Some("150"));
        for line in [":keys", ":shortcuts pestaña", ":atajos"] {
            assert_eq!(parse(line).unwrap().action, "keys", "{line}");
        }
        assert_eq!(parse(":keys tab").unwrap().argument.as_deref(), Some("tab"));
        assert!(parse("zoom 150").is_none());
    }

    #[test]
    fn no_secuestra_comandos_de_shell_ni_ordenes_incompletas() {
        assert!(parse("echo :repl python").is_none());
        assert!(parse(":repl").is_none());
        assert!(parse(":alias algo").is_none());
        assert!(parse(":desconocido").is_none());
        assert!(parse("").is_none());
    }

    #[test]
    fn reconoce_el_credito_del_desarrollador_sin_distinguir_mayusculas_ni_arroba() {
        for (input, expected) in [
            ("Darkeiser003", "darkeiser003"),
            ("darkeiser003", "darkeiser003"),
            ("@darkeiser003", "darkeiser003"),
            ("@Darkeiser003", "darkeiser003"),
            (":darkeiser003", "darkeiser003"),
        ] {
            assert_eq!(parse(input).unwrap().action, expected, "entrada: {input}");
        }
        assert!(parse("@darkeiser003 extra").is_none());
        assert!(parse("@@darkeiser003").is_none());
        assert_eq!(
            parse("christianlg97").map(|command| command.action),
            cfg!(windows).then(|| "christianlg97".to_string())
        );
        assert!(parse(":christianlg97").is_none());
        assert!(parse("echo darkeiser003").is_none());
    }

    #[test]
    fn el_credito_de_colaborador_solo_se_acepta_en_windows() {
        assert_eq!(
            parse("@Christianlg97").map(|command| command.action),
            cfg!(windows).then(|| "christianlg97".to_string())
        );
    }
}
