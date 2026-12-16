# WTerminal · E2E

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Arquitectura](../README.md) › [Diagramas de flujo](README.md)

## E2E

```mermaid
sequenceDiagram
    autonumber
    participant Run as scripts/run-e2e-suite.mjs
    participant Plan as tests/e2e/suites.mjs planSuites
    participant Sc as tests/e2e/run-scenario.mjs runSmokeScenario
    participant Smoke as tests/e2e/smoke.mjs
    participant Drv as scripts/e2e-native-driver.mjs
    participant Inst as scripts/test-installer.mjs runInstallerTest
    Run->>Plan: suites pedidas y repeticiones
    loop cada escenario
        Run->>Sc: env E2E_* y límite de tiempo
        Sc->>Smoke: E2E_CAPTURE_DIR por escenario
        Smoke->>Drv: WebDriver + CDP de WebView2
        Smoke-->>Sc: informe JSON, capturas y vídeo
    end
    Run->>Inst: instalar con un UAC, E2E sobre lo instalado y desinstalar
    Run-->>Run: summary.md y summary.json
```


---

[← Build y release](tema-build-y-release.md) · [Órdenes internas y su idioma →](ordenes-internas-y-su-idioma.md)
