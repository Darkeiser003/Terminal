# WTerminal · Sugerencias, colores y temas

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Arquitectura](../README.md) › [Diagramas de flujo](README.md)

## Sugerencias, colores y temas

```mermaid
flowchart TD
  P["config/preferences.rs sanitize_preferences"] --> S["shell_assist.rs AssistStyle::from_preferences"]
  S --> On{"¿shellAssist de esa shell encendido?<br/>(shellAssistCmd, Powershell, Bash, Zsh)"}
  On -->|"no"| Off["la shell arranca sin sugerencias de WTerminal"]
  On -->|"sí"| Tool{"¿está la herramienta?<br/>Clink · PSReadLine · ble.sh · plugins de zsh"}
  Tool -->|"no"| Offer["aviso: Entorno y dependencias ofrece instalarla"]
  Tool -->|"sí"| I["init_lines por shell"]
  I --> CMD["cmd: clink_default_settings +<br/>ensure_clink_profile_with + call clink inject"]
  I --> PS["PowerShell: psreadline_style_lines<br/>Set-PSReadLineOption -Colors"]
  I --> BA["bash: ble.sh + blesh_style_commands<br/>ble-face y bleopt"]
  I --> ZS["zsh: ZSH_AUTOSUGGEST_HIGHLIGHT_STYLE +<br/>zsh_highlight_styles"]
  CMD --> F["session_files.rs write_session_files<br/>InitOptions.assist_lines"]
  PS --> F
  BA --> F
  ZS --> F
  P --> T{"themeRecolorAll"}
  T -->|"no"| Acc["preferences.rs effective_palette:<br/>base neutra NEUTRAL_THEME_ID + acento del tema"]
  T -->|"sí"| Full["la paleta entera del tema<br/>(o del tema propio custom-…)"]
  Acc --> TS["src/lib/theme.ts effectivePalette<br/>themePreferencePatch"]
  Full --> TS
  TS --> AT["applyTheme: variables CSS"]
  TS --> TT["terminalTheme: xterm + 16 colores ANSI<br/>(los de xterm si terminalAnsiColors está vacío)"]
  TS --> TF["terminalFont: fuente propia + familia + símbolos"]
```


---

[← Entorno y dependencias, con sus sondas](entorno-y-dependencias-con-sus-sondas.md) · [Imágenes Sixel y símbolos →](imagenes-sixel-y-simbolos.md)
