# WTerminal · Arranque, ciclo de una pestaña y PTY/ConPTY

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Arquitectura](../README.md) › [Diagramas de flujo](README.md)

## Arranque, ciclo de una pestaña y PTY/ConPTY

La rejilla de xterm nunca baja de 1024 columnas (la geometría de ConPTY) y la
shell no arranca hasta la primera medición real (`viewport_confirmed`).

```mermaid
sequenceDiagram
    autonumber
    participant Lib as lib.rs run/setup
    participant State as app/state.rs
    participant App as App.svelte + appState.load
    participant Pane as TerminalPane.svelte
    participant Cmd as app/commands.rs
    participant Tabs as terminal/tabs.rs TabManager
    participant Files as terminal/session_files.rs
    participant PTY as terminal/pty.rs spawn_pty
    Lib->>State: migrate_local_data y estado compartido
    opt falta el runtime de WebView2
        Lib->>Lib: platform/windows/webview2.rs ensure_runtime: lo dice antes de abrir
    end
    Lib->>Tabs: create_tab con el entorno por defecto
    alt el entorno guardado ya no existe
        Tabs->>Tabs: se usa el entorno automático del sistema
    end
    App->>Cmd: tabs_list + settings_get + app_info
    App->>Pane: un TerminalPane por pestaña
    Pane->>Pane: xterm + FitAddon y fitAndReport
    Pane->>Cmd: pty_resize con la medida real
    Cmd->>Tabs: resize_from_frontend marca viewport_confirmed
    alt la medida llega a tiempo
        Tabs->>Tabs: effective_startup_viewport: la de la casilla
    else no llega (casilla oculta o diminuta)
        Tabs->>Tabs: la heredada o la de fábrica, y se corrige al medir
    end
    Tabs->>Files: write_session_files banner + init + assist_lines
    Tabs->>PTY: spawn_pty con WSTERM_UI y TERM
    alt no arranca
        PTY-->>Tabs: error
        Tabs-->>App: pty-data «[No se pudo iniciar …]»
    else arranca
        PTY-->>Tabs: bytes de ConPTY o de la PTY
        Tabs-->>App: evento pty-data con tabId y generación
        App->>Pane: xterm.write en la cola del tab
        Pane->>Cmd: tabs_ready y frontend_ready
        Cmd->>Tabs: mark_ready: banner y cola
        Pane->>Pane: releaseInput libera la entrada en cola
    end
    Note over Lib,PTY: al arrancar, prune_orphaned_sessions borra<br/>las carpetas de sesiones de procesos que ya no existen
```


---

[IPC por dominio →](ipc-por-dominio.md)
