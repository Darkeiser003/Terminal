# WTerminal · Para el instalador

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Sistema e integración](../README.md) › [Línea de órdenes](README.md)

## 3. Para el instalador

| Argumento | Qué hace | Código |
|---|---|---|
| `--wterminal-uninstall-cleanup` | Deshace lo que la app puso fuera de su carpeta: el PATH, los menús del Explorador, `wterminal://`, App Paths y la marca RUNASADMIN. Olvida además que el primer arranque ya se aplicó, para que una reinstalación lo repita | `platform/mod.rs` (`uninstall_cleanup`) |
| `--wterminal-delete-store` | Junto al anterior: quita también del entorno las herramientas de la carpeta propia, porque el desinstalador la va a borrar | `platform/first_run.rs` (`store_deletions`) |
| `--wterminal-uninstall-report <archivo>` | Escribe (INI en UTF-16) cuánto ocupan los datos y la carpeta propia, para que el desinstalador ofrezca borrarlos con su tamaño | `platform/first_run.rs` (`uninstall_report`) |
| `--elevated-relaunch` | Marca interna de la copia relanzada como administrador: evita pedir el UAC en bucle | `platform/windows_integration.rs` |

---

[← Para las IA que lanza WTerminal](para-las-ia-que-lanza-wterminal.md) · [Para las pruebas →](para-las-pruebas.md)
