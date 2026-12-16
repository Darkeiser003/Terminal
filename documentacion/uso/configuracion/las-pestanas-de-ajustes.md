# WTerminal · Las pestañas de Ajustes

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Guía de uso](../README.md) › [Configuración](README.md)

## 13. Las pestañas de Ajustes (22-11)

Romen, 22-11: «reorganiza un poco los ajustes». Comportamiento tenía once
bloques y los ajustes de IA estaban dentro de Terminal, mezclados con la
fuente y el cursor. Ahora:

| Pestaña | Qué tiene |
|---|---|
| Apariencia | Tema y colores |
| Terminal | Texto y cursor, enlaces, marcas de orden, acciones, sugerencias de la shell y banner |
| IA | Chat de agentes, consejero, permisos, guía y control de WTerminal por las IA, clave de API |
| General (antes Comportamiento) | Inicio y paneles, secciones visibles, interfaz modular, entornos, carpeta propia, avisos, privacidad y red |
| Atajos | Atajos de teclado y alias manuales |
| Sistema | PATH, integración de Windows y permisos de administrador, perfiles portables, plugins y LTools |
| Programas | cmd, PowerShell y Git (apartado 14) |
| Información | Versión, actualización y créditos |

El id interno de General sigue siendo `behavior` (`settings-tab-behavior`)
para no romper los enlaces de Avisos ni las pruebas. Las pruebas E2E buscan
un control de Ajustes en todas las pestañas si no está en la abierta
(`showSettingsTabContaining` en `smoke.mjs`), así una reorganización no las
rompe.

---

[← Avisos](avisos.md) · [Programas (cmd, PowerShell y Git) →](programas-cmd-powershell-y-git.md)
