//! Lo que hace el Explorador, con su misma API.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::{Result, HSTRING, PCSTR, PCWSTR, PSTR, PWSTR};
use windows::Win32::Foundation::{LocalFree, HLOCAL, HWND};
use windows::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, CoUninitialize, IDataObject, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    BHID_DataObject, BHID_SFObject, BHID_SFUIObject, CommandLineToArgvW, IAssocHandler,
    IContextMenu, IShellFolder, IShellItem, IShellItemArray, SHAssocEnumHandlers,
    SHCreateItemFromParsingName, SHCreateShellItemArrayFromIDLists, SHDefExtractIconW,
    SHGetFileInfoW, SHGetIDListFromObject, ShellExecuteExW, ASSOC_FILTER_RECOMMENDED, CMF_NORMAL,
    CMINVOKECOMMANDINFOEX, GCS_VERBW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_UNICODE,
    SHELLEXECUTEINFOW, SHFILEINFOW, SHGFI_SYSICONINDEX, SHGFI_TYPENAME,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, DestroyIcon, DestroyMenu, GetMenuItemCount, GetMenuItemInfoW, HMENU,
    MENUITEMINFOW, MIIM_BITMAP, MIIM_FTYPE, MIIM_ID, MIIM_STRING, MIIM_SUBMENU, SW_SHOWNORMAL,
};

/// Una entrada de un menú: lo que se lee, su verbo y si lleva dibujo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    pub label: String,
    pub verb: String,
    pub image: bool,
}

/// «Abrir con»: una aplicación que Windows recomienda para un tipo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handler {
    pub name: String,
    pub exe: String,
}

/// Dónde se pulsa con el botón derecho.
#[derive(Debug, Clone)]
pub enum Target {
    /// Unos archivos, una carpeta o un disco.
    Items(Vec<PathBuf>),
    /// El fondo de una carpeta abierta.
    Background(PathBuf),
}

const FIRST: u32 = 1;
const LAST: u32 = 0x7fff;

/// Lo que se le pide al Explorador va en su propio hilo, con COM de un solo
/// apartamento, como el suyo.
fn on_shell_thread<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::spawn(move || {
        // SAFETY: emparejados en este hilo, que termina al acabar.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
            .ok()
            .expect("COM");
        let result = work();
        // SAFETY: lo de arriba.
        unsafe { CoUninitialize() };
        result
    })
    .join()
    .expect("el hilo del Explorador")
}

fn take(text: PWSTR) -> String {
    // SAFETY: cadena de COM, terminada en cero, que se libera aquí.
    unsafe {
        let value = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.0 as _));
        value
    }
}

fn item(path: &Path) -> Result<IShellItem> {
    // SAFETY: cadena viva durante la llamada.
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None) }
}

/// Lo seleccionado en una ventana del Explorador.
fn selection(paths: &[PathBuf]) -> Result<IShellItemArray> {
    // SAFETY: cada lista la da el Explorador y se libera al terminar, con todas
    // vivas durante la llamada.
    unsafe {
        let lists = paths
            .iter()
            .map(|path| SHGetIDListFromObject(&item(path)?))
            .collect::<Result<Vec<*mut ITEMIDLIST>>>()?;
        let pointers: Vec<*const ITEMIDLIST> = lists.iter().map(|list| list.cast_const()).collect();
        let array = SHCreateShellItemArrayFromIDLists(&pointers);
        for list in lists {
            CoTaskMemFree(Some(list.cast()));
        }
        array
    }
}

/// El menú construido, que se destruye al soltarlo.
struct Built {
    source: IContextMenu,
    menu: HMENU,
}

impl Drop for Built {
    fn drop(&mut self) {
        // SAFETY: creado por `build` y solo suyo.
        unsafe {
            let _ = DestroyMenu(self.menu);
        }
    }
}

fn build(target: &Target) -> Result<Built> {
    // SAFETY: interfaces de COM con su propio conteo; el menú pasa a `Built`
    // recién creado.
    unsafe {
        let source: IContextMenu = match target {
            Target::Items(paths) => selection(paths)?.BindToHandler(None, &BHID_SFUIObject)?,
            Target::Background(folder) => {
                let folder: IShellFolder = item(folder)?.BindToHandler(None, &BHID_SFObject)?;
                folder.CreateViewObject(HWND::default())?
            }
        };
        let built = Built {
            source,
            menu: CreatePopupMenu()?,
        };
        built
            .source
            .QueryContextMenu(built.menu, 0, FIRST, LAST, CMF_NORMAL)
            .ok()?;
        Ok(built)
    }
}

impl Built {
    fn verb(&self, id: u32) -> String {
        let mut buffer = [0u16; 260];
        // SAFETY: búfer propio; con GCS_VERBW se escriben caracteres anchos.
        let found = unsafe {
            self.source.GetCommandString(
                (id - FIRST) as usize,
                GCS_VERBW,
                None,
                PSTR(buffer.as_mut_ptr().cast()),
                buffer.len() as u32,
            )
        };
        if found.is_err() {
            return String::new();
        }
        let end = buffer.iter().position(|unit| *unit == 0).unwrap_or(0);
        String::from_utf16_lossy(&buffer[..end])
    }

    /// Las entradas con su identificador.
    fn items(&self) -> Vec<(u32, MenuItem)> {
        // SAFETY: menú vivo.
        let count = unsafe { GetMenuItemCount(Some(self.menu)) }.max(0) as u32;
        (0..count)
            .filter_map(|position| {
                let mut buffer = [0u16; 512];
                let mut info = MENUITEMINFOW {
                    cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
                    fMask: MIIM_STRING | MIIM_ID | MIIM_FTYPE | MIIM_SUBMENU | MIIM_BITMAP,
                    dwTypeData: PWSTR(buffer.as_mut_ptr()),
                    cch: buffer.len() as u32,
                    ..Default::default()
                };
                // SAFETY: estructura y búfer vivos y con su tamaño.
                unsafe { GetMenuItemInfoW(self.menu, position, true, &mut info) }.ok()?;
                let label = String::from_utf16_lossy(&buffer[..info.cch as usize]);
                if label.is_empty() {
                    return None;
                }
                let command = info.hSubMenu.is_invalid() && (FIRST..=LAST).contains(&info.wID);
                Some((
                    info.wID,
                    MenuItem {
                        label: label.replace('&', ""),
                        verb: if command {
                            self.verb(info.wID)
                        } else {
                            String::new()
                        },
                        image: !info.hbmpItem.is_invalid(),
                    },
                ))
            })
            .collect()
    }

    /// Lo que pasa al pulsar una entrada.
    fn invoke(&self, verb: &str, directory: &Path) -> std::result::Result<(), String> {
        let items = self.items();
        let (id, _) = items
            .iter()
            .find(|(_, item)| item.verb == verb)
            .ok_or_else(|| format!("no está «{verb}» en {items:?}"))?;
        let directory = HSTRING::from(directory);
        // El número de la entrada, donde iría su nombre.
        let number = (id - FIRST) as usize;
        let command = CMINVOKECOMMANDINFOEX {
            cbSize: std::mem::size_of::<CMINVOKECOMMANDINFOEX>() as u32,
            // Un fallo se devuelve en vez de enseñarse; la carpeta, en Unicode.
            fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_UNICODE,
            lpVerb: PCSTR(number as *const u8),
            lpVerbW: PCWSTR(number as *const u16),
            lpDirectoryW: PCWSTR(directory.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        // SAFETY: estructura viva y del menú que se acaba de construir.
        unsafe {
            self.source
                .InvokeCommand(std::ptr::from_ref(&command).cast())
        }
        .map_err(|error| error.to_string())
    }
}

/// El menú del botón derecho.
pub fn menu_of(target: Target) -> Vec<MenuItem> {
    on_shell_thread(move || {
        let menu = build(&target).unwrap_or_else(|error| panic!("menú de {target:?}: {error}"));
        menu.items().into_iter().map(|(_, item)| item).collect()
    })
}

/// Pulsa una entrada del menú del botón derecho.
pub fn click(target: Target, verb: &str) -> std::result::Result<(), String> {
    let verb = verb.to_string();
    on_shell_thread(move || {
        let folder = match &target {
            Target::Background(folder) => folder.clone(),
            Target::Items(paths) => paths[0].parent().unwrap_or(&paths[0]).to_path_buf(),
        };
        build(&target)
            .map_err(|error| error.to_string())?
            .invoke(&verb, &folder)
    })
}

fn handlers(ext: &str) -> Vec<IAssocHandler> {
    let mut found = Vec::new();
    // SAFETY: interfaces de COM con su propio conteo.
    unsafe {
        let Ok(list) =
            SHAssocEnumHandlers(&HSTRING::from(format!(".{ext}")), ASSOC_FILTER_RECOMMENDED)
        else {
            return found;
        };
        loop {
            let mut next = [None];
            let mut count = 0;
            if list.Next(&mut next, Some(&mut count)).is_err() || count == 0 {
                return found;
            }
            found.extend(next[0].take());
        }
    }
}

fn describe(handler: &IAssocHandler) -> Handler {
    // SAFETY: las cadenas se liberan en `take`.
    unsafe {
        Handler {
            name: handler.GetUIName().map(take).unwrap_or_default(),
            exe: handler.GetName().map(take).unwrap_or_default(),
        }
    }
}

/// Lo que ofrece «Abrir con» para una extensión, en su orden.
pub fn open_with(ext: &str) -> Vec<Handler> {
    let ext = ext.to_string();
    on_shell_thread(move || handlers(&ext).iter().map(describe).collect())
}

/// Elige una aplicación en «Abrir con» para unos archivos.
pub fn choose_in_open_with(
    ext: &str,
    exe: &str,
    paths: &[PathBuf],
) -> std::result::Result<(), String> {
    let (ext, exe, paths) = (ext.to_string(), exe.to_string(), paths.to_vec());
    on_shell_thread(move || {
        let handler = handlers(&ext)
            .into_iter()
            .find(|handler| describe(handler).exe.eq_ignore_ascii_case(&exe))
            .ok_or("no está en «Abrir con»")?;
        // SAFETY: interfaces de COM con su propio conteo.
        unsafe {
            let files: IDataObject = selection(&paths)
                .and_then(|items| items.BindToHandler(None, &BHID_DataObject))
                .map_err(|error| error.to_string())?;
            handler.Invoke(&files).map_err(|error| error.to_string())
        }
    })
}

/// Abre algo como el doble clic y como Win+R: un archivo, un programa o una
/// dirección.
pub fn open(what: &str, parameters: &str) -> std::result::Result<(), String> {
    let (what, parameters) = (HSTRING::from(what), HSTRING::from(parameters));
    on_shell_thread(move || {
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
            lpFile: PCWSTR(what.as_ptr()),
            lpParameters: PCWSTR(parameters.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        // SAFETY: estructura y cadenas vivas durante la llamada.
        unsafe { ShellExecuteExW(&mut info) }.map_err(|error| error.to_string())
    })
}

/// Los «¿Cómo quieres abrir este archivo?» que hay en pantalla.
fn questions() -> Vec<String> {
    let list = crate::process::hidden_command("tasklist.exe")
        .args(["/FI", "IMAGENAME eq OpenWith.exe", "/FO", "CSV", "/NH"])
        .output()
        .expect("tasklist");
    String::from_utf8_lossy(&list.stdout)
        .lines()
        .filter(|line| line.contains("OpenWith.exe"))
        .filter_map(|line| line.split("\",\"").nth(1).map(str::to_string))
        .collect()
}

/// Lo que hace Windows al abrir un archivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Opens,
    /// Pregunta con qué aplicación.
    Asks,
}

/// Abre algo con `open` y espera a que `opened` lo vea abierto o a que Windows
/// pregunte; entonces cierra la pregunta. Va en otro hilo porque Windows puede
/// no volver hasta que alguien contesta.
fn watch(
    open: impl FnOnce() -> std::result::Result<(), String> + Send + 'static,
    opened: impl Fn() -> bool,
) -> Outcome {
    let before = questions();
    let opening = std::thread::spawn(open);
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(15) {
        if opened() {
            return Outcome::Opens;
        }
        let new = questions().into_iter().find(|id| !before.contains(id));
        if let Some(id) = new {
            crate::process::hidden_command("taskkill.exe")
                .args(["/F", "/PID", &id])
                .output()
                .expect("taskkill");
            return Outcome::Asks;
        }
    }
    let result = opening.is_finished().then(|| opening.join());
    panic!("ni se abre ni pregunta: {result:?}");
}

/// Doble clic en un archivo.
pub fn double_click(file: &Path, opened: impl Fn() -> bool) -> Outcome {
    let what = file.to_string_lossy().into_owned();
    watch(move || open(&what, ""), opened)
}

/// Una aplicación de «Abrir con» para un archivo.
pub fn choose(ext: &str, exe: &str, file: &Path, opened: impl Fn() -> bool) -> Outcome {
    let (ext, exe, file) = (ext.to_string(), exe.to_string(), file.to_path_buf());
    watch(move || choose_in_open_with(&ext, &exe, &[file]), opened)
}

/// Cómo enseña el Explorador un archivo: su tipo y su icono.
pub fn looks(file: &Path) -> (String, i32) {
    let file = HSTRING::from(file);
    on_shell_thread(move || {
        let mut info = SHFILEINFOW::default();
        // SAFETY: estructura propia con su tamaño; sin pedir el icono en sí, no
        // hay nada que liberar.
        unsafe {
            SHGetFileInfoW(
                &file,
                Default::default(),
                Some(&mut info),
                std::mem::size_of::<SHFILEINFOW>() as u32,
                SHGFI_TYPENAME | SHGFI_SYSICONINDEX,
            )
        };
        let end = info.szTypeName.iter().position(|unit| *unit == 0);
        let name = &info.szTypeName[..end.unwrap_or(info.szTypeName.len())];
        (String::from_utf16_lossy(name), info.iIcon)
    })
}

/// Si Windows saca un dibujo de un icono del registro (`archivo,número`).
pub fn draws(icon: &str) -> bool {
    let file = crate::platform::script_associations::icon_file(icon);
    let index = icon
        .rsplit_once(',')
        .and_then(|(_, index)| index.trim().parse().ok())
        .unwrap_or(0);
    let mut large = Default::default();
    // SAFETY: el icono se destruye aquí.
    unsafe {
        let found = SHDefExtractIconW(&HSTRING::from(file), index, 0, Some(&mut large), None, 32);
        found.is_ok() && !large.is_invalid() && DestroyIcon(large).is_ok()
    }
}

/// Una línea de órdenes, partida como la parte Windows.
pub fn split_command_line(line: &str) -> Vec<String> {
    let mut count = 0;
    // SAFETY: Windows devuelve `count` cadenas en un bloque que se libera.
    unsafe {
        let args = CommandLineToArgvW(&HSTRING::from(line), &mut count);
        assert!(!args.is_null(), "{line}");
        let split = std::slice::from_raw_parts(args, count as usize)
            .iter()
            .map(|arg| arg.to_string().unwrap_or_default())
            .collect();
        LocalFree(Some(HLOCAL(args.cast())));
        split
    }
}
