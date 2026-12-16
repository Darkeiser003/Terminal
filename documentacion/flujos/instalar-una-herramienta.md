# WTerminal · Flujo: instalar una herramienta

[WTerminal](../../README.md) › [Documentación](../README.md) › [Flujos](README.md) › Instalar una herramienta

> Desde Entorno y dependencias: de pulsar «Instalar» en una tarjeta a ver la
> herramienta instalada y disponible en las pestañas nuevas. Actualizar,
> desinstalar y reparar siguen el mismo camino.

## Lo que ve el usuario

1. Abre Entorno y dependencias (`:panel deps`), busca la herramienta (por
   ejemplo Python) y pulsa **Instalar**.
2. En la pestaña activa (o en otra de shell, si la activa es un REPL) aparece
   una cabecera con la orden **del catálogo** que se va a ejecutar, y la orden
   corre a la vista, con su progreso.
3. Al terminar, la pestaña dice el código de salida y espera un Intro.
4. Al volver al panel, la tarjeta ya dice «Instalado» y ofrece «Actualizar» o
   «Desinstalar».

## La cadena, paso a paso

| # | Dónde | Qué pasa |
|---|---|---|
| 1 | [`DependenciesPanel.svelte`](../referencia/codigo/src/components/DependenciesPanel.svelte.md) | Al abrirse pide el catálogo (`api.loadInstallCatalog` → `install_catalog`): primero la parte estructural, al momento, y luego las sondas de cada familia en segundo plano (`api.checkInstallAction` → `install_check`). Cada tarjeta enseña solo las acciones que aplican a este equipo. |
| 2 | `DependenciesPanel.svelte` › `run` | Al pulsar Instalar: `api.runInstallAction(tabId, actionId)` → `install_run`. Anota la familia de la acción (`rememberRanFamily`) para volver a comprobarla al reabrir el panel. |
| 3 | [`packages/commands.rs`](../referencia/codigo/src-tauri/src/packages/commands.rs.md) › `install_run` | Comprueba que la pestaña sigue viva y **vacía las cachés de detección** (`invalidate_detection_caches`: la lista de WinGet y `which`), porque lo que se va a instalar las deja viejas. Después busca la acción **en la lista que el panel enseñó** (`state.install_actions`): se ejecuta exactamente lo que se ofreció, no una orden que llegue de la ventana. Si la lista ya no la tiene pero el catálogo completo sí, la ejecuta igualmente. |
| 4 | `install_run` | Si la acción necesita un comando que falta (`requires_cmd`: Composer para un framework de PHP, Ruby para una gema) y el catálogo tiene la acción que lo instala, **va primero, en la misma orden**. |
| 5 | `install_run` | Si la acción es de administrador y WTerminal no lo es, la envuelve con **gsudo** o con el sudo de Windows «en línea» (piden el UAC solo para ella); sin ninguno, instala gsudo en la misma orden y sigue ([elevación](../uso/entornos-y-shells/permisos-de-administrador-y-nsudo/README.md)). Si la shell de la pestaña no es la que la acción necesita, la pasa por `powershell -NoProfile -Command …`. |
| 6 | `install_run` › `shell_tab` | Elige la pestaña: la activa si es una shell de verdad; si no (un REPL, una IA), otra que lo sea o una nueva. |
| 7 | [`tabs.rs`](../referencia/codigo/src-tauri/src/terminal/tabs.rs.md) › `write_command_shown` | Escribe la orden en esa pestaña **a la vista**, como si la tecleara el usuario, con la cabecera que enseña la orden del catálogo (no la envoltura), y avisa con `pty-command-written` para que cuente como orden (marcas, chat, consejero). Se registra «Acción de instalación ejecutada» con la orden completa. |
| 8 | La shell | Ejecuta el gestor (WinGet, Chocolatey, Scoop, pip, npm, apt…). Las acciones que instalan en la [carpeta propia](../uso/instalacion/carpeta-propia-caches-descargas-modelos-herramientas.md) llevan sus variables (`PYTHONUSERBASE`, `CARGO_HOME`…). Al terminar, la pausa muestra el código y espera un Intro (`set_awaiting_pause`). |
| 9 | `install_run` | Olvida la lista autorizada (`forget_install_actions`): lo que el panel enseñe después saldrá de una comprobación nueva. |
| 10 | `DependenciesPanel.svelte` | Al volver a abrirse, vuelve a comprobar las familias que se tocaron (`recheckRanFamilies`) y muestra el estado real. Las pestañas **nuevas** ya ven la herramienta (PATH refrescado del registro, `program_paths`); las abiertas, con `:reload` o reabriéndolas. |

## Diagrama

```mermaid
sequenceDiagram
    autonumber
    actor U as Usuario
    participant D as DependenciesPanel.svelte
    participant C as packages/commands.rs install_run
    participant T as Pestaña de shell
    participant G as Gestor (winget, choco, pip, apt…)
    D->>C: install_catalog e install_check, por partes
    C-->>D: tarjetas, solo con los caminos que existen en este equipo
    U->>D: Instalar
    D->>C: install_run(tabId, actionId)
    C->>C: vacía las cachés y comprueba la acción y sus requisitos
    alt la acción no está en la lista autorizada o ya no aplica
        C-->>D: error, y no se escribe nada
    else falta un requisito (por ejemplo, WinGet)
        C-->>D: la tarjeta ofrece instalar antes el requisito
    else lista
        opt necesita administrador
            C->>C: elevated_environment_prefix: la orden sale por gsudo
        end
        C->>T: write_command_shown: la orden entera, a la vista
        T->>G: ejecuta
        G-->>T: progreso y código de salida
        alt código distinto de 0
            T-->>U: la salida dice por qué, y la tarjeta sigue sin «Instalado»
        else 0
            T-->>U: «Pulsa Intro para continuar»
        end
        C->>C: olvida la lista autorizada
    end
    U->>D: vuelve al panel
    D->>C: recheckRanFamilies: install_check de lo que se tocó
    C-->>D: «Instalado» y su versión, o el estado real
```

## Si algo falla

| Síntoma | Por qué y qué hacer |
|---|---|
| «La pestaña ya no está disponible.» | Se cerró entre abrir el panel y pulsar; pulsa otra vez. |
| La orden falla por permisos | Necesitaba administrador y se canceló el UAC; vuelve a pulsar y acepta. |
| «Instalado» pero la pestaña no lo encuentra | Las pestañas abiertas tienen el PATH de cuando se abrieron: `:reload` o una pestaña nueva. |
| WinGet dice «ya instalado» pero no está | Registro viejo sin archivos (el caso de gsudo): «Instalar» lo repara ([gsudo: encontrarlo y repararlo](../arquitectura/diagramas/gsudo-encontrarlo-y-repararlo.md)). |

## En los registros

«Acción de instalación ejecutada» con `tabId`, `actionId`, `envId` y la orden completa (con `gsudo.exe` si se elevó); `ipc.install_run`, `ipc.install_check` con su duración.

## Qué lo prueba

- Rust: cientos de pruebas en [`packages/actions.rs`](../referencia/codigo/src-tauri/src/packages/actions.rs.md) (la orden de cada acción, qué aplica en cada plataforma, gsudo, «Actualizar todo»).
- E2E: `admin-actions` (cada acción de administrador desde su botón, con gsudo), `destructiva` (instalar y desinstalar de verdad 8 herramientas), y la etapa `catalogo` (instalación real del catálogo en la VM de pruebas).

## Para profundizar

- [Entorno y dependencias](../uso/entorno-y-dependencias/README.md) y su [catálogo completo](../uso/entorno-y-dependencias/todo-lo-que-se-puede-instalar-windows/README.md)
- [Flujo de instaladores, inventario y dependencias](../arquitectura/flujos-de-ejecucion/flujo-de-instaladores-inventario-y-dependencias.md)
- [Actualizar todo con winget](actualizar-todo-con-winget.md)
