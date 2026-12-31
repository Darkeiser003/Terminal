# `src-tauri/src/terminal/saved_tabs.rs`

[Documentación](../../../../../README.md) › [Referencia del código](../../../README.md) › `src-tauri/src/terminal/saved_tabs.rs`

**Qué es** (del [mapa del código](../../../../../arquitectura/mapa-del-codigo/README.md)): Las pestañas de la última vez (`pestanas.json`): qué ventana las guarda (`pestanas.lock`), qué se recupera al abrir y borrarlas al apagar `restoreTabs`.

**Lo que dice el propio archivo:**

> Las pestañas que se recuperan al volver a abrir la ventana
> (`restoreTabs`): su entorno, su carpeta, su nombre, su color, la vista
> dividida y cuál se usaba. Lo que corría en ellas no se repite.
>
> La interfaz dice qué pestañas hay y cómo se ven (`tabs_remember`); la
> carpeta la pone [`TabManager`](super::tabs::TabManager), que es quien la
> sigue. Se guarda con cada cambio, así que un corte de luz no las pierde.
> Solo lo hace una ventana, la primera que se abre sin que nadie le pida nada
> concreto: con dos, la última en cerrarse borraría las de la otra, y abrir
> una carpeta desde el Explorador no debe traer detrás las de ayer.

*Rust · 297 líneas*

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `SavedTab` | estructura | — |
| `SavedTabs` | estructura | — |
| `ShownTab` | estructura | Una pestaña tal como la ve la interfaz. Sin `id`, una recuperada que aún espera a que se detecte su entorno: vuelve a guardarse igual. |
| `Restoring` | estructura | Lo que la interfaz tiene que terminar de recuperar. |
| `claim` | función | Al arrancar: si a esta ventana le toca recordarlas, las de la última vez. |
| `first_known` | función | Con cuál empezar: la que se usaba o, si su entorno aún no se conoce, la primera que sí. `None`: ninguna se conoce todavía. |
| `begin` | función | — |
| `take` | función | Lo que queda por recuperar. Solo se entrega una vez. |
| `remember` | función | La interfaz ha cambiado algo de sus pestañas. |
| `forget` | función | Se ha cerrado la última: la próxima vez se empieza de cero. |
| `save` | función | Guarda lo último que dijo la interfaz con la carpeta y el entorno que cada una tiene ahora (`live`; `None` si no es de las que se recuperan). |

## Ajustes que lee

Cada uno está explicado, con su valor de fábrica, en [todos los ajustes](../../../../../uso/configuracion/todos-los-ajustes-con-su-tipo-y-su-valor-de-fabrica.md).

`restoreTabs`

## Relaciones

**Usa:** [`src-tauri/src/app/startup.rs`](../app/startup.rs.md), [`src-tauri/src/config/paths.rs`](../config/paths.rs.md), [`src-tauri/src/config/preferences.rs`](../config/preferences.rs.md), [`src-tauri/src/environments/agent_chat_history.rs`](../environments/agent_chat_history.rs.md)

**Lo usan:** [`src-tauri/src/app/commands.rs`](../app/commands.rs.md), [`src-tauri/src/app/state.rs`](../app/state.rs.md), [`src-tauri/src/terminal/tabs.rs`](tabs.rs.md)

## Lo que garantizan sus pruebas

5 pruebas de Rust en este archivo (`cargo test`). Cada nombre es la regla que comprueba:

- Se guarda lo que se ve con la carpeta de ahora
- Una sola casilla no es una vista dividida
- Se empieza por la que se usaba si ya se conoce su entorno
- El archivo va y vuelve y uno roto no impide abrir
- No se guardan mas de las que se van a abrir
