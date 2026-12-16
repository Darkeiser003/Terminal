# `scripts/test-installer.mjs`

[Documentación](../../../README.md) › [Referencia del código](../README.md) › `scripts/test-installer.mjs`

**Lo que dice el propio archivo:**

> Prueba real del instalador NSIS de Windows (cambia el equipo y lo deja
> como estaba). Uso:
>   node scripts/test-installer.mjs --installer release/WTerminal-X-x64-setup.exe
>        [--release-dir src-tauri/target/dist/WTerminal-X] [--out artifacts/installer-test] [--video] [--quick]
>
> 0. Si hay un SHA256SUMS.txt junto al instalador, su huella debe coincidir.
> 1. Se niega a actuar si ya hay un WTerminal instalado: nunca toca la
>    instalación del usuario.
> 2. Un único aviso de UAC lanza windows/test-installer-elevated.ps1, que
>    instala en silencio y espera.
> 3. Comprueba archivos, entrada de desinstalación, accesos directos y que el
>    ejecutable instalado es el de la release (solo puede cambiar la marca de
>    tipo de paquete que Tauri escribe al empaquetar).
> 4. Ejecuta el recorrido E2E completo sobre la aplicación instalada.
> 5. Pide la desinstalación y comprueba que no queda nada, ni en el PATH del
>    usuario.

*JavaScript (Node) · 293 líneas · lo ejecuta `npm run e2e:installer`*

## Funciones

| Nombre | Tipo | Qué hace |
|---|---|---|
| `findInstalledWTerminal` | función | Entrada de desinstalación de WTerminal (HKLM/HKCU, vistas de 64 y 32 bits). |
| `compareInstalledBinary` | función | El empaquetador de Tauri escribe en el ejecutable del instalador el tipo de paquete (`__TAURI_BUNDLE_TYPE_VAR_NSS` frente a `..._UNK` de la release). Cualquier otra diferencia significa que se instaló otro binario. |
| `installerIntegrity` | función | Compara el instalador con su línea de SHA256SUMS.txt, si hay uno a su lado. Un apagado brusco poco después de publicar dejó el instalador con su final a ceros y NSIS solo respondía «código 2»: así el fallo dice qué pasa. @returns {null \| {ok: boolean, message?: string}} |
| `runInstallerTest` | función | @returns {Promise<{status: 'passed'\|'failed'\|'skipped', summary: string, durationMs: number, steps: object[], scenario?: object}>} |

## Relaciones

**Usa:** [`tests/e2e/powershell-env.mjs`](../tests/e2e/powershell-env.mjs.md), [`tests/e2e/run-scenario.mjs`](../tests/e2e/run-scenario.mjs.md), [`tests/e2e/suites.mjs`](../tests/e2e/suites.mjs.md), [`tests/e2e/windows-path-guard.mjs`](../tests/e2e/windows-path-guard.mjs.md)

**Lo usan:** [`scripts/run-e2e-suite.mjs`](run-e2e-suite.mjs.md), [`scripts/test-e2e-suite.mjs`](test-e2e-suite.mjs.md)
