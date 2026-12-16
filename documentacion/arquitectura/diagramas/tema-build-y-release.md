# WTerminal · Build y release

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Arquitectura](../README.md) › [Diagramas de flujo](README.md)

## Build y release

```mermaid
flowchart TD
  A["windows/build.ps1<br/>(o build-stages.ps1 por etapas)"] --> B{"npm run check:<br/>tipos, formato, clippy, tests, contratos"}
  B -->|"falla"| Stop["se para: no se compila"]
  B -->|"pasa"| C["Invoke-TauriBuild: release, NSIS y desempaquetado"]
  C --> D["create-single-file-portable.mjs + --verify"]
  D --> E{"smoke mínimo: frontend, xterm y PTY<br/>+ E2E completo del desempaquetado y del portable"}
  E -->|"falla"| NP["release/ con NO-PUBLICAR.txt"]
  E -->|"pasa"| G["release/: zip, setup, Portable y SHA256SUMS.txt"]
  G --> Keys{"¿claves de firma?"}
  Keys -->|"no"| NoSig["sin firmas (se para si LTERMINAL_REQUIRE_SIGNING):<br/>el actualizador no aceptaría esa release"]
  Keys -->|"sí"| H["sign-release-manifest.mjs (.sig) +<br/>sign-release-ssh.mjs (.sshsig), verificadas"]
  H --> J["run-e2e-suite.mjs: focused, video, downloads,<br/>dependency-audit, installer, components…"]
  J --> V{"¿todas en verde?"}
  V -->|"no"| NP
  V -->|"sí"| INT["intermitentes ×3 sobre lo instalado"]
  INT --> REP["build-report.mjs: informe + zip de adjuntos<br/>y plantilla documentacion/versiones/‹versión›.json"]
  REP --> Pend{"¿campos «RELLENAR»?"}
  Pend -->|"sí"| Fill["AVISO en la build: rellenarlos<br/>y rehacer con --solo-pagina"]
  Fill --> Pend
  Pend -->|"no"| Rel["build-report.mjs --release: el informe a release/<br/>y SHA256SUMS con su cabecera, firmado otra vez"]
  Rel --> AS["assemble-release.mjs: Windows + Linux,<br/>manifiesto común firmado"]
  AS --> PUB["publish-github-release.mjs: borrador en GitHub,<br/>se niega con un informe sin rellenar"]
```


---

[← Portable de un solo archivo](portable-de-un-solo-archivo.md) · [E2E →](e2e.md)
