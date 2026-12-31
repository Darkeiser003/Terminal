# WTerminal · Instalador y desinstalador

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Arquitectura](../README.md) › [Diagramas de flujo](README.md)

## Instalador y desinstalador

Lo que se elige en cada asistente y quién lo hace. El instalador no instala
programas ni cambia ajustes: lo deja escrito y lo aplica WTerminal.

### Al instalar

```mermaid
flowchart TD
  Cat["src-tauri/locales/*.json"] -->|"scripts/installer-strings.mjs"| Str["strings.nsh: los textos en 15 idiomas"]
  Str --> Page
  Toml["default_settings.toml"] -->|"scripts/installer-strings.mjs"| Sets["settings.nsh: 115 ajustes, cada uno con lo que hace"]
  Cata["catálogo de Entorno y dependencias"] -->|"prueba de first_run.rs"| Progs["programs.nsh: 513 programas, con WSL,<br/>y para qué sirve cada uno"]
  Sets --> Page
  Progs --> Page
  Page["Tres páginas (hooks.nsh)<br/>1 integración · 2 cómo arranca · 3 qué instalar"] --> Post["NSIS_HOOK_POSTINSTALL"]
  Silent["/S, /P o /UPDATE: sin página"] --> Factory["queda lo de fábrica"]
  Post --> File["first-run.json junto al ejecutable"]
  Post -->|"terminal predeterminada y<br/>consolas de administrador marcadas"| Admin["integration set default-terminal-admin on"]
  File --> Start["primer arranque de cada usuario<br/>platform/first_run.rs pending"]
  Start --> Set["apply_settings: solo lo que no<br/>quedó como de fábrica"]
  Start --> Path["apply_path: el PATH, antes de la primera pestaña"]
  Start --> Int["apply_integration: menús, wterminal://<br/>y terminal predeterminada"]
  Set --> Pend["save_pending_programs, sin perfil"]
  Pend --> App["App.svelte: profilePending"]
  App -->|"nada más abrir"| Queue["install-queue.svelte.ts<br/>el siguiente, con el aviso de abajo"]
```

### La cola que instala lo marcado

```mermaid
flowchart TD
  Start["App.svelte: profilePending"] --> Lock{"¿otra ventana ya instala?<br/>instalando.lock"}
  Lock -->|"sí"| None["esta no instala nada"]
  Lock -->|"no"| Plan["queue_plan: los lenguajes antes que lo suyo<br/>y WSL al final"]
  Plan --> Next{"¿queda alguno?"}
  Next -->|"sí"| Keep["profile_pending_keep: lo que falta"]
  Keep --> Run["install_queue_run"]
  Run -->|"ya está"| Next
  Run -->|"WSL espera a reiniciar"| Later["queda para la próxima vez"] --> Next
  Run -->|"se lanza"| Tab["pestaña reservada: solo entra Ctrl+C"]
  Tab -->|"acaba bien"| Next
  Tab -->|"falla"| Failed["se apunta con su motivo"] --> Next
  Tab -->|"«Saltar este»"| Cut["Ctrl+C y, si sigue,<br/>install_queue_cut"] --> Failed
  Tab -->|"se cierra la ventana"| Ask{"install-queue-close:<br/>¿cerrar a medias?"}
  Ask -->|"seguir"| Stay["install_queue_keep_open"] --> Tab
  Ask -->|"cerrar"| Again["al volver a abrir sigue por ahí"]
  Next -->|"no"| Done["install_queue_release: la pestaña vuelve a ser normal<br/>resumen y «Reintentar» si algo falló"]
```

### Al desinstalar

```mermaid
flowchart TD
  Pre["un.WtComponentsPre"] -->|"--wterminal-uninstall-report"| Rep["first_run.rs uninstall_report:<br/>datos, apartados de la carpeta propia y programas, con su tamaño"]
  Rep --> Page["Página «Qué se borra», todo sin marcar"]
  Page --> Hook["NSIS_HOOK_PREUNINSTALL"]
  Hook -->|"por cada programa marcado"| Prog["--wterminal-uninstall-program:<br/>uninstall_program, la acción del catálogo"]
  Prog --> Clean["--wterminal-uninstall-cleanup<br/>PATH, menús, protocolo y terminal predeterminada"]
  Hook -->|"apartados marcados"| Del["--wterminal-delete-store cache,ia,…<br/>store_deletions: qué herramientas salen del entorno"]
  Del --> Clean
  Clean --> Files["se borran los archivos del programa"]
  Files --> Post["NSIS_HOOK_POSTUNINSTALL"]
  Post --> Q{"¿el informe lo da por<br/>borrable y está marcado?"}
  Q -->|"sí, o no tiene nada dentro"| Gone["se borra esa subcarpeta"]
  Q -->|"no"| Stay["se queda"]
```


---

[← Portable de un solo archivo](portable-de-un-solo-archivo.md) · [Build y release →](tema-build-y-release.md)
