# WTerminal · IPC por dominio

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Arquitectura](../README.md) › [Diagramas de flujo](README.md)

## IPC por dominio

```mermaid
flowchart LR
  subgraph Frontend["src/ (Svelte 5)"]
    API["lib/api.ts tauriInvoke + listen"]
  end
  subgraph Backend["src-tauri/src/ (generate_handler! en lib.rs)"]
    AppCmd["app/commands.rs<br/>pty_input, pty_resize, tabs_ready,<br/>frontend_ready, settings_get, settings_save,<br/>profile_export"]
    PkgCmd["packages/commands.rs<br/>install_list, install_check, install_run"]
    ProjCmd["projects/commands.rs<br/>proyectos, git y releases"]
    UpdCmd["updater/commands.rs<br/>update_check, update_check_on_startup"]
    Store["config/toolchain_store.rs<br/>toolchain_store_status,<br/>toolchain_store_external_sizes"]
    Assist["terminal/shell_assist.rs<br/>shell_assist_status"]
  end
  API --> AppCmd
  API --> PkgCmd
  API --> ProjCmd
  API --> UpdCmd
  API --> Store
  API --> Assist
  AppCmd -. "pty-data, pty-exit, pty-clear, tab-closed" .-> API
  UpdCmd -. "update-progress" .-> API
```


---

[← Arranque, ciclo de una pestaña y PTY/ConPTY](arranque-ciclo-de-una-pestana-y-pty-conpty.md) · [Detección de entornos y WSL →](deteccion-de-entornos-y-wsl.md)
