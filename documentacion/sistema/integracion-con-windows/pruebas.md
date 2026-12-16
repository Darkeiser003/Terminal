# WTerminal · Pruebas

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Sistema e integración](../README.md) › [Integración con Windows](README.md)

## 7. Pruebas

| Qué | Dónde |
|---|---|
| Línea de órdenes, URL, JSON de la tubería, citado, plantillas y alias de entorno | Rust, `app/open_contract.rs` |
| Una tubería de control de verdad: varias peticiones a la vez, una línea enorme y sin nadie escuchando | Rust, `platform/windows/control_pipe.rs` |
| Una pseudoconsola de verdad (cmd) traspasada a una sesión: respuesta a `ESC[c`, prompt, tecleo, señal de tamaño, código de salida y fin | Rust, `terminal/handoff.rs` (`una_consola_de_verdad_se_traspasa_a_una_sesion_de_pestana`) |
| Claves de registro, órdenes, ProgID del doble clic y terminal predeterminada | Rust, `platform/windows_shell_extras.rs` |
| Perfil `.ps1`, preferencias nuevas y lo que va a cada pestaña | Rust, `config/programs.rs`, `config/preferences.rs`, `app/external_open.rs` |
| Lógica de Ajustes y contratos del frontend | `scripts/test-frontend-logic.mjs` |
| Contratos de seguridad, elevación y documentación | `scripts/verify-test-surface.mjs` |
| Extremo a extremo con la app de verdad: `ping`, `open` en la ventana abierta (carpeta, shell, nombre y orden), una URL que no ejecuta, `handoff-launch` y Ajustes | E2E `external-open` (suite `focused`, `tests/e2e/smoke.mjs`), con su propia `WTERMINAL_PIPE` |

---

[← Explorador, buscador y asociaciones](explorador-buscador-y-asociaciones.md)
