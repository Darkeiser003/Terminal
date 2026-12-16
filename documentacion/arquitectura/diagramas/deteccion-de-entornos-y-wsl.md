# WTerminal · Detección de entornos y WSL

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Arquitectura](../README.md) › [Diagramas de flujo](README.md)

## Detección de entornos y WSL

```mermaid
flowchart TD
  A["environments/mod.rs detect_environments"] --> B["detect_system_shells<br/>cmd, PowerShell, pwsh, Git Bash, MSYS2"]
  A --> C["environments/wsl.rs get_wsl_context"]
  C --> C1["parse_installed_distros<br/>wsl.exe --list"]
  C1 --> C2["probe_distro por distro<br/>wsl.exe -d X --exec sh LISTING_SCRIPT"]
  C2 --> C3{"¿respondió?"}
  C3 -->|sí| C4["shells, gestor de paquetes y marcadores<br/>de ble.sh y plugins de zsh"]
  C3 -->|no, en frío| C5["«sin comprobar»: tabs.rs heal_unverified_wsl<br/>reintenta al abrir la pestaña"]
  A --> D["languages: REPL por lenguaje"]
  A --> E["environments/ai.rs detect_ai_environments<br/>CLIs de IA y un chat por modelo de Ollama"]
  E --> E1["infrastructure/path_env.rs which<br/>PATH o known_install_location"]
  E1 --> E2["Claude Code: ~/.local/bin, npm o<br/>%APPDATA%/Claude/claude-code/versión/hash"]
  E --> E3["installed_ollama_models<br/>manifiestos en OLLAMA_MODELS o ~/.ollama"]
  B --> F["Inventory: selector de pestañas y default_env_id"]
  C4 --> F
  D --> F
  E --> F
```


---

[← IPC por dominio](ipc-por-dominio.md) · [Entorno y dependencias, con sus sondas →](entorno-y-dependencias-con-sus-sondas.md)
