# WTerminal · Actualizar por origen

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Arquitectura](../README.md) › [Diagramas de flujo](README.md)

## Actualizar por origen

«Actualizar todo (todos los orígenes)» en Windows: cada origen, si está, en la
misma pestaña; solo Chocolatey se eleva (`updates.rs`, 15-12).

```mermaid
flowchart TD
    Inicio["Actualizaciones › «Actualizar todo (todos los orígenes)»<br/>updates.rs UPGRADE_EVERYTHING"] --> WinGet{"¿hay WinGet?"}
    WinGet -- sí --> W["WINGET_UPGRADE_ALL<br/>(reintento elevado de lo que lo pide)"]
    W --> Store["winget upgrade --all --source msstore"]
    WinGet -- no --> Choco
    Store --> Choco{"¿hay Chocolatey?"}
    Choco -- "sí, WTerminal es administrador" --> C["choco upgrade all -y"]
    Choco -- "sí, no lo es" --> CE["solo esa parte elevada:<br/>gsudo, sudo en línea o ventana con UAC<br/>(su salida se copia en la pestaña)"]
    Choco -- no --> Oficial
    C --> Oficial
    CE --> Oficial["GitHub y webs oficiales:<br/>Kotlin, ADB, Composer, Racket<br/>(solo si cambió la versión)"]
    Oficial --> Lenguajes["rustup, npm, pipx, .NET, Composer,<br/>cargo-install-update, GHCup, MSYS2<br/>(cada uno si está)"]
    Lenguajes --> Resumen["Resumen por origen:<br/>al día · no terminó bien · no está"]
    Resumen --> Git["git pull, aparte: su propio botón"]
```

---

[← «Actualizar todo con winget»](actualizar-todo-con-winget.md) · [gsudo: encontrarlo y repararlo →](gsudo-encontrarlo-y-repararlo.md)
