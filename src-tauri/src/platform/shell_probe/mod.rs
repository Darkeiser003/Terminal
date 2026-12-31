//! El Explorador de verdad, para las pruebas: los menús, «Abrir con», el doble
//! clic y Win+R, pedidos a Windows con la misma API que usa él y desde el
//! propio proceso de la prueba.
//!
//! WTerminal se registra con el código de siempre en un registro de pruebas, y
//! [`keys::Scratch`] lo copia al del usuario con otro nombre (`wtprueba`), que
//! se borra al terminar: lo que tenga puesto quien lanza las pruebas no se
//! toca. Lo que abre el Explorador es [`stand_in::StandIn`], que apunta cómo lo
//! han llamado.
//!
//! `npm run test:windows-shell` pasa las pruebas de [`tests`].

pub mod explorer;
pub mod keys;
pub mod stand_in;
mod tests;
