# WTerminal · «Actualizar todo con winget»

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Arquitectura](../README.md) › [Diagramas de flujo](README.md)

## «Actualizar todo con winget»

Lo que hace el botón de Entorno y dependencias, todo en una pestaña a la vista
(`WINGET_UPGRADE_ALL`, probado de verdad el 11-12).

```mermaid
flowchart TD
    Inicio["Entorno y dependencias › «Actualizar todo con winget»<br/>actions.rs WINGET_UPGRADE_ALL"] --> Upgrade["winget upgrade --all, con la salida a la vista"]
    Upgrade --> Leer["Lee la salida: la tabla, cada [Id], los códigos,<br/>los «reinicie la aplicación» y los registros MSI"]
    Leer --> Codigo{"¿código 0?"}
    Codigo -- sí --> Hecho["✔ Actualizado"]
    Codigo -- no --> Admin{"¿algún paquete pide administrador?<br/>0x80073d28, 1925 o el MSI con 1303, 1304, 1310, 1925, 1926 o 1730"}
    Admin -- "sí, y WTerminal no lo es" --> Elevar["Reintento elevado solo de esos paquetes<br/>con gsudo, el sudo de Windows o una ventana con UAC"]
    Admin -- no --> Veredicto
    Elevar --> Veredicto["Veredicto: lo reintentado con éxito cuenta como hecho;<br/>lo que espera a reabrirse, también"]
    Veredicto --> Lista{"¿queda algo según<br/>winget list --id X --upgrade-available?"}
    Lista -- nada --> Hecho
    Lista -- algo --> Pendiente["✘ «Siguen sin actualizar: …»<br/>con el motivo y el registro de cada uno"]
```


---

[← Ajustes: guardado automático y aviso del perfil](ajustes-guardado-automatico-y-aviso-del-perfil.md) · [Actualizar por origen →](actualizar-por-origen.md)
