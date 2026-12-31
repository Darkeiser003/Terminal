//! Si esta máquina puede virtualizar, y qué se lo impide si no.
//!
//! Módulo nuevo. Hace falta porque WSL2 y Docker Desktop no arrancan sin
//! virtualización, y hasta ahora la app los ofrecía igual: el usuario instalaba
//! Docker Desktop entero para descubrir después que su Windows no podía
//! ejecutarlo. Saberlo antes convierte un fallo desconcertante en un aviso.
//!
//! Son dos cosas distintas y se distinguen a propósito:
//!
//! - **El firmware.** VT-x / AMD-V activado en la BIOS. Sin esto no hay nada
//!   que hacer desde el sistema operativo: hay que entrar en la BIOS.
//! - **La plataforma del sistema.** Hyper-V y sus componentes. Esto sí se
//!   activa y se desactiva desde Windows, y es lo que una build recortada trae
//!   quitado.
//!
//! La diferencia importa: proponer un script que activa Hyper-V a alguien que
//! tiene la virtualización apagada en la BIOS es mandarle a dar una vuelta para
//! nada.

use serde::Serialize;
use std::sync::Mutex;

static CACHE: once_cell::sync::Lazy<Mutex<Option<Virtualization>>> =
    once_cell::sync::Lazy::new(|| Mutex::new(None));

/// Qué se sabe de la virtualización de esta máquina. `None` en cada campo
/// significa "no se ha podido averiguar", que no es lo mismo que "no".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Virtualization {
    /// VT-x / AMD-V habilitado en la BIOS.
    pub firmware_enabled: Option<bool>,
    /// Hay un hipervisor corriendo (Hyper-V, WSL2, otro). Ojo: en una máquina
    /// virtual el hipervisor es también el de fuera (VMware), que no deja
    /// virtualizar dentro sin la virtualización anidada.
    pub hypervisor_present: Option<bool>,
    /// Windows ve virtualización por hardware utilizable (Device Guard,
    /// «compatibilidad con la virtualización base»). En VMware sin
    /// virtualización anidada, firmware e hipervisor salen `True` y esto
    /// `False`: WSL2 no arrancaba y la plataforma de VM se deshacía al
    /// reiniciar (29-11).
    pub hardware_support: Option<bool>,
    /// La «Plataforma de máquina virtual» de Windows (la de WSL2) está
    /// activada. Con ella activada y sin virtualización por hardware, Windows
    /// quiere un hipervisor que no puede arrancar: WSL2 no funciona (21-12).
    pub vm_platform_enabled: Option<bool>,
}

impl Virtualization {
    /// La máquina no puede virtualizar y el motivo es el sistema, no la BIOS:
    /// es el único caso en el que tiene sentido ofrecer activarlo desde aquí.
    pub fn needs_platform_enabled(&self) -> bool {
        !self.needs_firmware_enabled()
            && self.firmware_enabled == Some(true)
            && self.hypervisor_present == Some(false)
    }

    /// El firmware lo tiene desactivado. No se arregla desde Windows.
    ///
    /// Con Hyper-V en marcha, Windows corre YA ENCIMA del hipervisor y
    /// `VirtualizationFirmwareEnabled` pasa a informar `False` aunque la BIOS lo
    /// tenga activado: el sistema ha dejado de ver el ajuste real. Comprobado en
    /// esta máquina, que da `False` + hipervisor presente y virtualiza sin
    /// problemas. Si hay hipervisor, la lectura del firmware no significa nada.
    ///
    /// Si Device Guard dice que no hay virtualización base, tampoco se arregla
    /// desde Windows: BIOS o, en una VM, la virtualización anidada.
    pub fn needs_firmware_enabled(&self) -> bool {
        self.hardware_support == Some(false)
            || (self.firmware_enabled == Some(false) && self.hypervisor_present != Some(true))
    }

    /// Se puede virtualizar ahora mismo.
    pub fn is_ready(&self) -> bool {
        self.hypervisor_present == Some(true) && self.hardware_support != Some(false)
    }
}

/// Lee un booleano de la salida de PowerShell. `True`/`False` es lo que imprime
/// un `[bool]`; cualquier otra cosa es "no se sabe".
fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// Prefijo de la línea de Device Guard en la salida de la sonda. Va marcada
/// porque PowerShell no escribe nada para una propiedad vacía y las otras dos
/// se leen por orden.
pub const HARDWARE_SUPPORT_PREFIX: &str = "virtualizacion-base=";

/// Prefijo de la línea de la «Plataforma de máquina virtual»
/// (`Win32_OptionalFeature`, `InstallState` 1 = activada).
pub const VM_PLATFORM_PREFIX: &str = "plataforma-vm=";

/// Interpreta la salida de la sonda: firmware e hipervisor por orden y la
/// virtualización base de Device Guard por su prefijo (si no está, no se sabe).
pub fn parse_probe(output: &str) -> Virtualization {
    let mut hardware_support = None;
    let mut vm_platform_enabled = None;
    let mut valores = Vec::new();
    for linea in output
        .lines()
        .map(str::trim)
        .filter(|linea| !linea.is_empty())
    {
        if let Some(valor) = linea.strip_prefix(HARDWARE_SUPPORT_PREFIX) {
            hardware_support = parse_bool(valor);
        } else if let Some(valor) = linea.strip_prefix(VM_PLATFORM_PREFIX) {
            vm_platform_enabled = parse_bool(valor);
        } else {
            valores.push(linea);
        }
    }
    Virtualization {
        firmware_enabled: valores.first().and_then(|valor| parse_bool(valor)),
        hypervisor_present: valores.get(1).and_then(|valor| parse_bool(valor)),
        hardware_support,
        vm_platform_enabled,
    }
}

/// Lo que impide que WSL virtualice, visto al abrir una pestaña de WSL
/// (21-12, Romen: «el hipervisor de Windows estaba deshabilitado y no se
/// estaba comprobando, dando fallos durante la virtualización»).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum WslVirtualizationIssue {
    /// Windows tiene la plataforma de máquina virtual activada (o la distro es
    /// WSL2), pero el equipo no expone virtualización por hardware: el
    /// hipervisor de Windows no arranca. En una VM falta la virtualización
    /// anidada del anfitrión; en un equipo físico, VT-x/AMD-V en la BIOS.
    NoHardwareSupport,
    /// La distro es WSL2 y la plataforma de máquina virtual está desactivada.
    PlatformDisabled,
}

/// Decide si avisar. Solo con datos: lo que no se sabe (`None`) no avisa. Una
/// distro WSL1 sin la plataforma activada no necesita nada y no avisa.
pub fn wsl_issue(
    v: &Virtualization,
    distro_is_wsl2: Option<bool>,
) -> Option<WslVirtualizationIssue> {
    if v.hardware_support == Some(false)
        && (v.vm_platform_enabled == Some(true) || distro_is_wsl2 == Some(true))
    {
        return Some(WslVirtualizationIssue::NoHardwareSupport);
    }
    if distro_is_wsl2 == Some(true) && v.vm_platform_enabled == Some(false) {
        return Some(WslVirtualizationIssue::PlatformDisabled);
    }
    None
}

/// Pregunta al sistema y conserva el resultado hasta una recarga explícita.
///
/// La consulta cuesta ~2,3 s (arrancar PowerShell y dos consultas a CIM) y el
/// panel de dependencias la pedía en cada apertura. Se mantiene cacheada entre
/// aperturas, pero el botón de recarga debe poder invalidarla: componentes
/// como Hyper-V, VMP, Sandbox o un backend de virtualización pueden cambiar
/// mientras la aplicación sigue abierta (por ejemplo después de otro
/// instalador o de un reinicio del servicio).
pub fn detect() -> Virtualization {
    let mut cache = CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(value) = *cache {
        return value;
    }

    let value = probe();
    *cache = Some(value);
    value
}

/// Invalida la sonda para que la siguiente detección consulte de nuevo el
/// estado real del sistema. Solo se llama desde una recarga explícita; abrir
/// el panel sigue reutilizando la caché.
pub fn reset_cache() {
    if let Ok(mut cache) = CACHE.lock() {
        *cache = None;
    }
}

fn probe() -> Virtualization {
    let salida = crate::platform::probe_virtualization();
    if salida.is_none() {
        // No es un error que merezca molestar: el resumen simplemente no dirá
        // nada de virtualización. Queda en el log por si alguien investiga.
        log_debug!("La sonda de virtualización no respondió");
    }
    salida.as_deref().map(parse_probe).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_plataforma_de_vm_se_lee_por_su_prefijo() {
        let v = parse_probe("True\nTrue\nvirtualizacion-base=False\nplataforma-vm=True\n");
        assert_eq!(v.hardware_support, Some(false));
        assert_eq!(v.vm_platform_enabled, Some(true));
        assert_eq!(parse_probe("True\nTrue").vm_platform_enabled, None);
    }

    #[test]
    fn se_avisa_al_abrir_wsl_solo_cuando_algo_impide_virtualizar() {
        // La VM de pruebas (21-12): VMware sin virtualización anidada, la
        // plataforma activada y Ubuntu en WSL1. El hipervisor de Windows no
        // arranca aunque esté configurado: se avisa.
        let vm_sin_anidada =
            parse_probe("True\nTrue\nvirtualizacion-base=False\nplataforma-vm=True");
        assert_eq!(
            wsl_issue(&vm_sin_anidada, Some(false)),
            Some(WslVirtualizationIssue::NoHardwareSupport)
        );
        // Sin la plataforma y con WSL1: no hace falta virtualizar, no se avisa.
        let solo_wsl1 = parse_probe("True\nTrue\nvirtualizacion-base=False\nplataforma-vm=False");
        assert_eq!(wsl_issue(&solo_wsl1, Some(false)), None);
        // Pero una distro WSL2 sin virtualización no arranca.
        assert_eq!(
            wsl_issue(&solo_wsl1, Some(true)),
            Some(WslVirtualizationIssue::NoHardwareSupport)
        );
        // Con virtualización y WSL2 sin la plataforma: hay que activarla.
        let sin_plataforma =
            parse_probe("True\nFalse\nvirtualizacion-base=True\nplataforma-vm=False");
        assert_eq!(
            wsl_issue(&sin_plataforma, Some(true)),
            Some(WslVirtualizationIssue::PlatformDisabled)
        );
        // Todo bien: nada.
        let bien = parse_probe("False\nTrue\nvirtualizacion-base=True\nplataforma-vm=True");
        assert_eq!(wsl_issue(&bien, Some(true)), None);
        // Lo que no se sabe no avisa.
        assert_eq!(wsl_issue(&Virtualization::default(), None), None);
    }

    #[test]
    fn la_sonda_se_lee_como_dos_booleanos_en_orden() {
        let v = parse_probe("True\nFalse\n");
        assert_eq!(v.firmware_enabled, Some(true));
        assert_eq!(v.hypervisor_present, Some(false));
    }

    #[test]
    fn una_propiedad_vacia_se_queda_en_no_se_sabe_y_no_en_no() {
        // Win32_Processor.VirtualizationFirmwareEnabled viene vacio en algunas
        // maquinas virtuales y en Windows antiguos. Tratarlo como "false" haria
        // que la app dijera que no se puede virtualizar cuando no lo sabe.
        let v = parse_probe("\nTrue\n");
        assert_eq!(v.firmware_enabled, Some(true));
        assert_eq!(v.hypervisor_present, None);
        let vacia = parse_probe("");
        assert_eq!(vacia.firmware_enabled, None);
        assert_eq!(vacia.hypervisor_present, None);
        assert!(!vacia.needs_platform_enabled());
        assert!(!vacia.needs_firmware_enabled());
    }

    #[test]
    fn solo_se_ofrece_activar_la_plataforma_cuando_el_firmware_ya_esta() {
        // Proponer activar Hyper-V a quien tiene VT-x apagado en la BIOS es
        // mandarle a dar una vuelta para nada: Windows no puede arreglarlo.
        let sin_bios = parse_probe("False\nFalse");
        assert!(!sin_bios.needs_platform_enabled());
        assert!(sin_bios.needs_firmware_enabled());

        let con_bios = parse_probe("True\nFalse");
        assert!(con_bios.needs_platform_enabled());
        assert!(!con_bios.needs_firmware_enabled());
    }

    #[test]
    fn con_hipervisor_en_marcha_no_se_manda_a_nadie_a_la_bios() {
        // Windows sobre Hyper-V informa firmware=False aunque la BIOS lo tenga
        // activado: ha dejado de ver el ajuste real. Es lo que da esta misma
        // maquina, que virtualiza perfectamente.
        let sobre_hipervisor = parse_probe("False\nTrue");
        assert!(sobre_hipervisor.is_ready());
        assert!(!sobre_hipervisor.needs_firmware_enabled());
        assert!(!sobre_hipervisor.needs_platform_enabled());
    }

    #[test]
    fn con_el_hipervisor_en_marcha_no_hay_nada_que_ofrecer() {
        let lista = parse_probe("True\nTrue");
        assert!(lista.is_ready());
        assert!(!lista.needs_platform_enabled());
        assert!(!lista.needs_firmware_enabled());
    }

    #[test]
    fn una_vm_sin_virtualizacion_anidada_no_esta_lista_aunque_haya_hipervisor() {
        // 29-11, VMware sin virtualización anidada: firmware e hipervisor (el
        // de VMware) salen True, pero Device Guard no ve virtualización base.
        // WSL2 no arrancaba y la plataforma de VM se deshacía al reiniciar.
        let vmware = parse_probe("True\nTrue\nvirtualizacion-base=False\n");
        assert_eq!(vmware.hardware_support, Some(false));
        assert!(!vmware.is_ready());
        assert!(vmware.needs_firmware_enabled());
        assert!(!vmware.needs_platform_enabled());
        // Con ella activada y el hipervisor de Windows en marcha, lista.
        let anidada = parse_probe("False\nTrue\nvirtualizacion-base=True\n");
        assert!(anidada.is_ready());
        assert!(!anidada.needs_firmware_enabled());
        // Sin la línea de Device Guard se comporta como antes.
        let sin_device_guard = parse_probe("True\nTrue\n");
        assert_eq!(sin_device_guard.hardware_support, None);
        assert!(sin_device_guard.is_ready());
        // La línea marcada no desplaza a las otras dos.
        let solo_hipervisor = parse_probe("virtualizacion-base=True\nTrue\nFalse");
        assert_eq!(solo_hipervisor.firmware_enabled, Some(true));
        assert_eq!(solo_hipervisor.hypervisor_present, Some(false));
    }

    #[test]
    fn no_se_sabe_si_hay_hipervisor_no_significa_que_este_listo() {
        let dudosa = parse_probe("True");
        assert!(!dudosa.is_ready());
        assert!(!dudosa.needs_platform_enabled());
    }
}
