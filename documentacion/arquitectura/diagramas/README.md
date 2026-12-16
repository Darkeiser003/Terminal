# WTerminal · Diagramas de flujo

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Arquitectura](../README.md) › Diagramas de flujo

> Un diagrama por flujo, con los archivos y funciones reales en cada nodo.

## Diagramas de flujo detallados


Un diagrama por flujo, con los **archivos y funciones reales** en cada nodo.
Todos se pueden pegar tal cual en [mermaid.live](https://mermaid.live).
`npm run check:flows` (`scripts/verify-flow-documentation.mjs`) comprueba que
cada función citada aquí sigue existiendo en el archivo indicado: si se
renombra o se mueve, el contrato falla y obliga a actualizar el diagrama.

## Contenido

| Página | De qué trata |
|---|---|
| [Arranque, ciclo de una pestaña y PTY/ConPTY](arranque-ciclo-de-una-pestana-y-pty-conpty.md) | La rejilla de xterm nunca baja de 1024 columnas (la geometría de ConPTY) y la shell no arranca hasta la primera medición real (`viewport_confirmed`). |
| [IPC por dominio](ipc-por-dominio.md) |  |
| [Detección de entornos y WSL](deteccion-de-entornos-y-wsl.md) |  |
| [Entorno y dependencias, con sus sondas](entorno-y-dependencias-con-sus-sondas.md) | En cmd la orden visible es una sola línea: |
| [Sugerencias, colores y temas](sugerencias-colores-y-temas.md) |  |
| [Imágenes Sixel y símbolos](imagenes-sixel-y-simbolos.md) |  |
| [Enlaces de la salida](enlaces-de-la-salida.md) |  |
| [Almacenamiento y cachés](almacenamiento-y-caches.md) |  |
| [Paleta de comandos](paleta-de-comandos.md) |  |
| [Actualizador](actualizador.md) |  |
| [Portable de un solo archivo](portable-de-un-solo-archivo.md) |  |
| [Build y release](tema-build-y-release.md) |  |
| [E2E](e2e.md) |  |
| [Órdenes internas y su idioma](ordenes-internas-y-su-idioma.md) | Una línea que empieza por `:` puede llegar tecleada, desde la paleta o desde una IA con `--ctl`; las tres pasan por el mismo parser de Rust, y la respuesta… |
| [Ajustes: guardado automático y aviso del perfil](ajustes-guardado-automatico-y-aviso-del-perfil.md) | El guardado automático y el aviso «Guardar en el perfil» al cerrar Ajustes (la carrera que tumbó las builds 120 a 123, cerrada el 11-12). |
| [«Actualizar todo con winget»](actualizar-todo-con-winget.md) | Lo que hace el botón de Entorno y dependencias, todo en una pestaña a la vista (`WINGET_UPGRADE_ALL`, probado de verdad el 11-12). |
| [Actualizar por origen](actualizar-por-origen.md) | «Actualizar todo (todos los orígenes)»: cada origen si está, en la misma pestaña; solo Chocolatey se eleva (15-12). |
| [gsudo: encontrarlo y repararlo](gsudo-encontrarlo-y-repararlo.md) | Cómo se decide si gsudo está, y qué hace «Instalar gsudo» cuando WinGet lo da por instalado sin que estén sus archivos (el caso de Christian, 11-12). |
| [Integración con Windows: pestañas desde fuera](integracion-con-windows-pestanas-desde-fuera.md) | `wterminal open` (y `run`, `edit`) desde el Explorador, un script o el sistema. |
| [La guía de los agentes](la-guia-de-los-agentes.md) | De dónde sale lo que WTerminal les cuenta a las IA, y por dónde les llega. |
