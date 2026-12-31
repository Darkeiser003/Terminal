//! El banner de WTerminal en las consolas que Windows le traspasa.
//!
//! Anteponerlo a la salida no sirve: OpenConsole coloca parte del texto en
//! posiciones absolutas y lo pisaría. Lo escribe el servidor de traspaso en la
//! propia consola, conectándose a ella como un programa más, en cuanto se
//! conecta la shell y antes de su primera línea. Si `cmd` se adelanta, se pone por
//! encima de lo que haya escrito; si se adelanta otra shell, no se escribe. Ni las
//! shells ni sus archivos de arranque se tocan.
//!
//! La shell escribe cuando quiere, también mientras se escribe el banner. Por eso
//! nada de lo que se hace aquí vacía la pantalla ni supone dónde está el cursor.
//!
//! Solo lo llevan las shells: los demás programas (python, ping), no.

/// La única que escribe a los pocos milisegundos de empezar.
const CMD: &str = "cmd.exe";
/// Las shells: su ejecutable y cómo se llaman en el banner.
const SHELLS: &[(&str, &str)] = &[
    ("cmd", CMD),
    ("powershell", "Windows PowerShell"),
    ("pwsh", "PowerShell 7"),
    ("bash", "Bash"),
    ("sh", "sh"),
    ("dash", "Dash"),
    ("zsh", "Zsh"),
    ("fish", "Fish"),
    ("ksh", "Ksh"),
    ("mksh", "Mksh"),
    ("tcsh", "Tcsh"),
    ("nu", "Nushell"),
    ("xonsh", "Xonsh"),
    ("elvish", "Elvish"),
    ("wsl", "WSL"),
];
/// Los ejecutables con los que se abren las distribuciones de WSL de Microsoft
/// Store (`ubuntu2404.exe`, `openSUSE-Leap-15.6.exe`).
const DISTROS: &[&str] = &[
    "ubuntu",
    "debian",
    "kali",
    "opensuse",
    "sles",
    "suse",
    "fedora",
    "archlinux",
    "almalinux",
    "oraclelinux",
    "alpine",
];

/// Cómo se llama una shell en el banner, por el nombre de su ejecutable; nada si
/// no es una shell.
pub fn shell_label(process: &str) -> Option<&'static str> {
    let name = process.to_ascii_lowercase();
    let stem = name.strip_suffix(".exe").unwrap_or(&name);
    SHELLS
        .iter()
        .find(|(shell, _)| *shell == stem)
        .map(|(_, label)| *label)
        .or_else(|| {
            DISTROS
                .iter()
                .any(|distro| stem.starts_with(distro))
                .then_some("WSL")
        })
}

/// La shell que lleva banner al traspasar la consola de `process`: si lo es y el
/// usuario no lo ha quitado en Ajustes.
pub fn wanted(process: Option<&str>) -> Option<&'static str> {
    let prefs = crate::preferences::current();
    (prefs.handoff_banner && prefs.show_system_banner)
        .then_some(process)
        .flatten()
        .and_then(shell_label)
}

#[cfg(windows)]
pub use system::*;

#[cfg(windows)]
mod system {
    use std::time::{Duration, Instant};
    use windows::core::w;
    use windows::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_GENERIC_READ, FILE_GENERIC_WRITE,
        FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::Win32::System::Console::{
        AttachConsole, FillConsoleOutputCharacterW, FreeConsole, GetConsoleMode,
        GetConsoleProcessList, GetConsoleScreenBufferInfo, ReadConsoleOutputW,
        ScrollConsoleScreenBufferW, SetConsoleCtrlHandler, SetConsoleCursorPosition,
        SetConsoleMode, WriteConsoleW, CHAR_INFO, CHAR_INFO_0, COMMON_LVB_TRAILING_BYTE,
        CONSOLE_MODE, CONSOLE_SCREEN_BUFFER_INFO, COORD, ENABLE_PROCESSED_OUTPUT,
        ENABLE_VIRTUAL_TERMINAL_PROCESSING, ENABLE_WRAP_AT_EOL_OUTPUT, SMALL_RECT,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
    };

    /// Lo que se espera a que el programa se conecte a su consola. OpenConsole
    /// pregunta antes al terminal qué sabe hacer y espera la respuesta, que
    /// tarda lo que la pestaña en verse.
    const PATIENCE: Duration = Duration::from_secs(10);

    /// Si ese programa ya no se ejecuta. Mientras alguien guarde un handle suyo
    /// (OpenConsole lo hace) su PID sigue existiendo: hay que mirar el proceso.
    fn has_ended(pid: u32) -> bool {
        // SAFETY: el handle abierto se cierra aquí mismo.
        unsafe {
            match OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
                Ok(process) => {
                    let ended = WaitForSingleObject(process, 0) == WAIT_OBJECT_0;
                    let _ = CloseHandle(process);
                    ended
                }
                Err(error) => error.code() == ERROR_INVALID_PARAMETER.to_hresult(),
            }
        }
    }

    const ORIGIN: COORD = COORD { X: 0, Y: 0 };
    /// Veces que se rehace el banner si la shell cambia el modo en ese instante.
    const ATTEMPTS: u32 = 5;
    /// El modo con el que se escribe: saltos de línea y códigos de color.
    const WITH_COLORS: CONSOLE_MODE = CONSOLE_MODE(
        ENABLE_PROCESSED_OUTPUT.0
            | ENABLE_WRAP_AT_EOL_OUTPUT.0
            | ENABLE_VIRTUAL_TERMINAL_PROCESSING.0,
    );
    /// `cmd` apaga todos los modos al empezar, una vez, entre 0,7 y 3 ms después
    /// de conectarse, y los vuelve a poner en una décima de milisegundo. No
    /// escribe hasta unos 9 ms más tarde: ese es el momento del banner. Las demás
    /// shells no los tocan, y tardan mucho más en escribir.
    const SETTLING: Duration = Duration::from_millis(5);
    /// Lo que se espera a que vuelvan los colores antes de cada escritura.
    const MODE_PATIENCE: Duration = Duration::from_millis(3);
    /// El final de color de `build_banner`, sin su carácter de control.
    const RESET_AS_TEXT: &str = "[0m";
    /// Lo que se espera a que la shell acabe la línea que está escribiendo.
    const LINE_PATIENCE: Duration = Duration::from_millis(20);
    /// Lo que se puede tardar en poner el banner por encima de lo de cmd. Con una
    /// letra ya tecleada, la consola recuerda dónde empezó esa línea y escribiría
    /// las siguientes encima del banner: a nadie le da tiempo a teclearla.
    const UNTYPED: Duration = Duration::from_millis(100);
    const ESCAPE: u16 = 0x1b;
    /// El archivo que fuerza el choque en las pruebas.
    const FORCE_COLLISION: &str = "forzar-choque-del-banner";
    /// Guarda el cursor y va al principio de la pantalla.
    const TO_THE_TOP: &str = "\x1b7\x1b[H";
    /// Devuelve el cursor a donde estaba.
    const BACK: &str = "\x1b8";

    /// El banner por encima de lo que tenga la pantalla, que baja lo que haga
    /// falta, con el cursor detrás. Todo es relativo al cursor y va en una sola
    /// escritura: queda bien escriba lo que escriba la shell mientras tanto.
    /// `blank` son las filas vacías que ya hay arriba.
    fn above_the_shell(banner: &str, blank: i16) -> String {
        let (open, follow) = match rows_of_text(banner) - blank {
            0 => (String::new(), String::new()),
            more @ 1.. => (format!("\x1b[{more}L"), format!("\x1b[{more}B")),
            fewer => (format!("\x1b[{}M", -fewer), format!("\x1b[{}A", -fewer)),
        };
        let banner = banner.trim_end_matches(['\r', '\n']);
        format!("{TO_THE_TOP}{open}{banner}{BACK}{follow}")
    }

    /// Solo en las pruebas con la ventana real: el primer banner sale con los
    /// códigos a la vista, como cuando la shell apaga el modo justo entonces. El
    /// modo no se toca: lo que escriba la shell a la vez saldría roto por la
    /// prueba. Lo pide un archivo en los datos de la prueba: Windows no relee la
    /// orden del servidor cada vez, y un argumento añadido a mitad no le llega.
    fn collision_forced() -> bool {
        std::env::var("LTERMINAL_E2E_TESTING").as_deref() == Ok("1")
            && std::env::var_os("LTERMINAL_E2E_APP_DATA_DIR")
                .is_some_and(|data| std::path::Path::new(&data).join(FORCE_COLLISION).exists())
    }

    /// Cómo se ve un carácter de control con los modos apagados.
    fn as_a_symbol(char: char) -> char {
        match char {
            '\x1b' => '←',
            '\r' => '♪',
            '\n' => '◙',
            char => char,
        }
    }

    fn rows_of_text(text: &str) -> i16 {
        text.lines().count() as i16
    }

    /// Si en la consola solo están la shell y este proceso. Un programa que ya
    /// esté en marcha puede haber dibujado la pantalla a su manera.
    fn only_the_shell() -> bool {
        let mut processes = [0u32; 4];
        // SAFETY: la lista vive durante la llamada.
        unsafe { GetConsoleProcessList(&mut processes) == 2 }
    }

    /// Este proceso, conectado a la consola de otro.
    struct Attached;

    impl Attached {
        fn to(pid: u32) -> Result<Attached, String> {
            let started = Instant::now();
            loop {
                // SAFETY: sin punteros; este proceso no tiene consola propia.
                match unsafe { AttachConsole(pid) } {
                    Ok(()) => break,
                    // El programa ha terminado: no va a tener consola.
                    Err(error) if started.elapsed() > PATIENCE || has_ended(pid) => {
                        return Err(error.to_string())
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(1)),
                }
            }
            // Un Ctrl+C de ese instante es para la shell, no para este proceso.
            // SAFETY: sin punteros.
            let _ = unsafe { SetConsoleCtrlHandler(None, true) };
            Ok(Attached)
        }
    }

    impl Drop for Attached {
        fn drop(&mut self) {
            // SAFETY: suelta la consola de [`Attached::to`].
            let _ = unsafe { FreeConsole() };
        }
    }

    /// Un banner que ha salido con sus códigos como texto.
    #[derive(Debug, PartialEq)]
    struct Raw {
        start: COORD,
        /// Dónde quedó el cursor al terminar de escribirlo.
        end: COORD,
    }

    /// Lo que se ve en la pantalla en un momento dado.
    struct Seen {
        width: usize,
        cells: Vec<CHAR_INFO>,
    }

    impl Seen {
        fn char(&self, at: usize) -> u16 {
            // SAFETY: leídas con ReadConsoleOutputW, que da Unicode.
            unsafe { self.cells[at].Char.UnicodeChar }
        }

        fn is_blank(&self, at: usize) -> bool {
            matches!(self.char(at), 0 | 0x20)
        }

        fn at(&self, cell: usize) -> COORD {
            COORD {
                X: (cell % self.width) as i16,
                Y: (cell / self.width) as i16,
            }
        }

        fn cell(&self, at: COORD) -> usize {
            at.Y as usize * self.width + at.X as usize
        }

        /// Las filas vacías que hay arriba, sin pasar de la del cursor.
        fn blank_rows(&self, cursor: COORD) -> i16 {
            let used = (0..self.cells.len()).find(|&at| !self.is_blank(at));
            used.map_or(cursor.Y, |at| self.at(at).Y.min(cursor.Y))
        }

        /// La primera celda de la última aparición de `wanted` y la que sigue a
        /// su final. Un carácter de control se puede ver de varias maneras: vale
        /// cualquiera.
        fn rfind(&self, wanted: &str) -> Option<(usize, usize)> {
            let wanted: Vec<u16> = wanted.encode_utf16().collect();
            let shown = self.shown(0..self.cells.len());
            let from = (0..shown.len().saturating_sub(wanted.len()))
                .rev()
                .find(|&from| self.reads(&shown, from, &wanted))?;
            Some((shown[from], shown[from + wanted.len()]))
        }

        /// Lo mismo para lo que empieza al final de una fila y sigue al principio
        /// de esa misma fila: la celda que sigue a su final.
        fn end_around(&self, wanted: &str) -> Option<usize> {
            let wanted: Vec<u16> = wanted.encode_utf16().collect();
            let rows = self.cells.len() / self.width;
            (0..rows).find_map(|row| {
                let shown = self.shown(row * self.width..(row + 1) * self.width);
                let from = (0..shown.len()).find(|&from| self.reads(&shown, from, &wanted))?;
                Some(shown[(from + wanted.len()) % shown.len()])
            })
        }

        /// Las celdas con carácter propio: uno ancho ocupa dos y la segunda no
        /// cuenta.
        fn shown(&self, cells: std::ops::Range<usize>) -> Vec<usize> {
            cells
                .filter(|&at| self.cells[at].Attributes & COMMON_LVB_TRAILING_BYTE.0 == 0)
                .collect()
        }

        /// Si en `shown`, desde `from` y volviendo a empezar, se lee `wanted`.
        fn reads(&self, shown: &[usize], from: usize, wanted: &[u16]) -> bool {
            wanted.len() <= shown.len()
                && wanted.iter().enumerate().all(|(index, &wanted)| {
                    let at = shown[(from + index) % shown.len()];
                    wanted == ESCAPE || self.char(at) == wanted
                })
        }

        /// El banner con los códigos de color como texto, si `written` ha salido
        /// así. Con todos los modos apagados va en una sola fila; si no cabe,
        /// OpenConsole sigue desde el principio de esa misma fila.
        fn raw(&self, written: &str) -> Option<Raw> {
            let tail = &written[written.rfind(RESET_AS_TEXT)?..];
            let end = match self.rfind(tail) {
                Some((_, end)) => end,
                None => self.end_around(tail)?,
            };
            let end = self.at(end);
            let start = self
                .rfind(TO_THE_TOP)
                .map(|(start, _)| self.at(start))
                .filter(|start| (start.Y, start.X) < (end.Y, end.X))
                .unwrap_or(COORD { X: 0, Y: end.Y });
            Some(Raw { start, end })
        }
    }

    /// La pantalla de la consola a la que está conectado este proceso.
    struct Screen(HANDLE);

    impl Screen {
        fn open() -> Result<Screen, String> {
            // SAFETY: nombre constante; el handle se cierra en Drop.
            unsafe {
                CreateFileW(
                    w!("CONOUT$"),
                    (FILE_GENERIC_READ | FILE_GENERIC_WRITE).0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    None,
                    OPEN_EXISTING,
                    FILE_FLAGS_AND_ATTRIBUTES(0),
                    None,
                )
            }
            .map(Screen)
            .map_err(|error| error.to_string())
        }

        fn info(&self) -> Option<CONSOLE_SCREEN_BUFFER_INFO> {
            let mut info = CONSOLE_SCREEN_BUFFER_INFO::default();
            // SAFETY: handle válido y estructura propia.
            unsafe { GetConsoleScreenBufferInfo(self.0, &mut info) }.ok()?;
            Some(info)
        }

        /// Las columnas y las filas que se ven.
        fn size(&self) -> Option<(u16, u16)> {
            let window = self.info()?.srWindow;
            Some((
                (window.Right - window.Left + 1).max(1) as u16,
                (window.Bottom - window.Top + 1).max(1) as u16,
            ))
        }

        /// Escribe el banner si nadie ha escrito todavía o, con `above`, por encima
        /// de lo que ya haya escrito la shell.
        fn write_first(&self, banner: &str, above: bool) -> Result<Option<u32>, String> {
            let first = |cursor| cursor == ORIGIN || (above && only_the_shell());
            match self.insert(banner, 0, collision_forced(), first)? {
                Some(written) => self.settle(banner, written),
                None => Ok(None),
            }
        }

        /// El modo de la pantalla es de todos los programas de la consola: si la
        /// shell lo apaga justo antes de la escritura, los códigos de color salen
        /// como texto. Entonces se quitan y se vuelve a escribir. Devuelve cuántas
        /// veces ha hecho falta, o nada si al final no hay banner.
        fn settle(&self, banner: &str, mut written: String) -> Result<Option<u32>, String> {
            for remade in 0..ATTEMPTS {
                let seen = self.seen()?;
                let Some(raw) = seen.raw(&written) else {
                    return Ok(Some(remade));
                };
                self.undo(&raw, &seen)?;
                let blank = match self.info() {
                    Some(info) => self.seen()?.blank_rows(info.dwCursorPosition),
                    None => return Ok(None),
                };
                match self.insert(banner, blank, false, |cursor| cursor.Y >= blank)? {
                    Some(again) => written = again,
                    None => return Ok(None),
                }
            }
            let seen = self.seen()?;
            let raw = seen.raw(&written);
            if let Some(raw) = &raw {
                self.undo(raw, &seen)?;
            }
            Ok(raw.is_none().then_some(ATTEMPTS))
        }

        /// Quita un banner con los códigos a la vista. Primero aparta el cursor, si
        /// la shell aún no ha escrito: lo siguiente que escriba va a la línea de
        /// abajo, donde tampoco estorba si se cuela en ese instante. Lo que ya
        /// haya escrito a continuación del banner pasa al principio de la línea.
        fn undo(&self, raw: &Raw, seen: &Seen) -> Result<(), String> {
            let (start, end) = (raw.start, raw.end);
            let first = if start.Y == end.Y { start.X } else { 0 };
            let quiet = self.cursor() == Some(end);
            let next = if first == 0 {
                COORD { X: 0, Y: end.Y + 1 }
            } else {
                start
            };
            if quiet {
                self.move_to(next)?;
            }
            let now = self.seen()?;
            if (now.width, now.cells.len()) != (seen.width, seen.cells.len()) {
                return Err("la consola ha cambiado de tamaño".into());
            }
            let (from, line_end) = (now.cell(end), now.cell(COORD { X: 0, Y: end.Y + 1 }));
            // Detrás del final solo está lo que haya escrito la shell o, si no
            // cabía en la fila, el resto del propio banner.
            let of_the_shell = (from..line_end)
                .rev()
                .find(|&at| !now.is_blank(at) && !(quiet && now.char(at) == seen.char(at)));
            self.blank(now.cell(start), from)?;
            if quiet {
                self.blank(of_the_shell.map_or(from, |last| last + 1), line_end)?;
            }
            if let Some(last) = of_the_shell.filter(|_| end.X > first) {
                self.pull(end, now.at(last).X, first)?;
            }
            // Si la shell se coló antes de apartar el cursor y llegó más abajo, el
            // cursor vuelve al final de lo suyo.
            if quiet {
                let now = self.seen()?;
                let last = (now.cell(next)..now.cells.len())
                    .rev()
                    .find(|&at| !now.is_blank(at));
                if let Some(last) = last.filter(|_| self.cursor() == Some(next)) {
                    self.move_to(now.at(last + 1))?;
                }
            }
            Ok(())
        }

        /// Lleva a la columna `to` lo que la shell ha escrito en su fila entre
        /// `from` y `last`, y el cursor con ello si sigue ahí.
        fn pull(&self, from: COORD, last: i16, to: i16) -> Result<(), String> {
            let started = Instant::now();
            while self.cursor().is_some_and(|cursor| cursor.Y == from.Y)
                && started.elapsed() < LINE_PATIENCE
            {
                std::thread::sleep(Duration::from_millis(1));
            }
            let text = SMALL_RECT {
                Left: from.X,
                Top: from.Y,
                Right: last,
                Bottom: from.Y,
            };
            let blank = CHAR_INFO {
                Char: CHAR_INFO_0 {
                    UnicodeChar: b' ' as u16,
                },
                Attributes: self.info().map_or(7, |info| info.wAttributes.0),
            };
            // SAFETY: handle válido y estructuras propias.
            unsafe {
                ScrollConsoleScreenBufferW(self.0, &text, None, COORD { X: to, Y: from.Y }, &blank)
            }
            .map_err(|error| error.to_string())?;
            match self.cursor() {
                Some(cursor) if cursor.Y == from.Y && cursor.X >= from.X => self.move_to(COORD {
                    X: cursor.X - from.X + to,
                    Y: cursor.Y,
                }),
                _ => Ok(()),
            }
        }

        fn cursor(&self) -> Option<COORD> {
            self.info().map(|info| info.dwCursorPosition)
        }

        fn move_to(&self, at: COORD) -> Result<(), String> {
            // SAFETY: handle válido.
            unsafe { SetConsoleCursorPosition(self.0, at) }.map_err(|error| error.to_string())
        }

        /// Pone el banner por encima de lo que haya, si el cursor está donde se
        /// espera y hay sitio: para él y, por si sale con los códigos a la vista,
        /// para esos códigos detrás de lo que la shell tenga en su línea. El modo
        /// solo se cambia si la shell no tiene encendidos los colores, y vuelve a
        /// ser el de antes salvo que ella ya haya puesto el suyo. Uno apagado del
        /// todo no se devuelve: es el instante en que cmd los apaga, y sus saltos
        /// de línea saldrían como símbolos. Con `raw` salen los códigos a la vista.
        /// Devuelve lo que ha escrito.
        fn insert(
            &self,
            banner: &str,
            blank: i16,
            raw: bool,
            expected: impl Fn(COORD) -> bool,
        ) -> Result<Option<String>, String> {
            let before = self.mode_soon()?;
            let ours = before | WITH_COLORS;
            if ours != before {
                // SAFETY: handle válido.
                let _ = unsafe { SetConsoleMode(self.0, ours) };
            }
            let text = above_the_shell(banner, blank);
            let units: Vec<u16> = if raw {
                text.chars().map(as_a_symbol).collect::<String>()
            } else {
                text.clone()
            }
            .encode_utf16()
            .collect();
            let fits = self.info().is_some_and(|info| {
                let (cursor, size) = (info.dwCursorPosition, info.dwSize);
                expected(cursor)
                    && cursor.Y + rows_of_text(banner) - blank < size.Y
                    && (cursor.X == 0 || cursor.X as usize + units.len() < size.X as usize)
            });
            let written = if fits {
                // SAFETY: handle válido y búfer propio.
                unsafe { WriteConsoleW(self.0, &units, None, None) }
            } else {
                Ok(())
            };
            let borrowed = ours != before && before.contains(ENABLE_PROCESSED_OUTPUT);
            if borrowed && self.mode() == Ok(ours) {
                // SAFETY: handle válido.
                let _ = unsafe { SetConsoleMode(self.0, before) };
            }
            written.map_err(|error| error.to_string())?;
            Ok(fits.then_some(text))
        }

        fn mode(&self) -> Result<CONSOLE_MODE, String> {
            let mut mode = CONSOLE_MODE::default();
            // SAFETY: handle válido y valor propio.
            unsafe { GetConsoleMode(self.0, &mut mode) }.map_err(|error| error.to_string())?;
            Ok(mode)
        }

        /// Espera a que la shell apague y vuelva a poner los modos, como hace cmd al
        /// empezar, o a que se vea que no lo va a hacer.
        fn let_the_shell_settle(&self) {
            let started = Instant::now();
            let mut seen_off = false;
            while started.elapsed() < SETTLING {
                match self.mode() {
                    Ok(mode) if mode.contains(WITH_COLORS) && seen_off => return,
                    Ok(mode) => seen_off = !mode.contains(WITH_COLORS),
                    Err(_) => return,
                }
                std::hint::spin_loop();
            }
        }

        /// El modo de la pantalla, cuando lleve los colores o, si no los pone
        /// nadie, el que tenga.
        fn mode_soon(&self) -> Result<CONSOLE_MODE, String> {
            let started = Instant::now();
            loop {
                let mode = self.mode()?;
                if mode.contains(WITH_COLORS) || started.elapsed() > MODE_PATIENCE {
                    return Ok(mode);
                }
                std::hint::spin_loop();
            }
        }

        fn seen(&self) -> Result<Seen, String> {
            let Some(info) = self.info() else {
                return Err("la consola ya no está".into());
            };
            let size = info.dwSize;
            let mut cells = vec![CHAR_INFO::default(); size.X as usize * size.Y as usize];
            let mut region = SMALL_RECT {
                Left: 0,
                Top: 0,
                Right: size.X - 1,
                Bottom: size.Y - 1,
            };
            // SAFETY: handle válido y búfer del tamaño que se dice.
            unsafe { ReadConsoleOutputW(self.0, cells.as_mut_ptr(), size, ORIGIN, &mut region) }
                .map_err(|error| error.to_string())?;
            Ok(Seen {
                width: size.X.max(1) as usize,
                cells,
            })
        }

        /// Vacía las celdas de `from` a `to`, sin mover el cursor.
        fn blank(&self, from: usize, to: usize) -> Result<(), String> {
            let Some(width) = self.info().map(|info| info.dwSize.X.max(1) as usize) else {
                return Ok(());
            };
            if to <= from {
                return Ok(());
            }
            let at = COORD {
                X: (from % width) as i16,
                Y: (from / width) as i16,
            };
            let mut written = 0;
            // SAFETY: handle válido y contador propio.
            unsafe {
                FillConsoleOutputCharacterW(
                    self.0,
                    b' ' as u16,
                    (to - from) as u32,
                    at,
                    &mut written,
                )
            }
            .map_err(|error| error.to_string())
        }
    }

    impl Drop for Screen {
        fn drop(&mut self) {
            // SAFETY: handle propio, se cierra una vez.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    /// Lo que se espera a los datos del equipo que otra vez dejó en su caché.
    const HARDWARE_PATIENCE: Duration = Duration::from_millis(100);

    /// El banner de una shell con todo lo que tarda ya hecho: entre que se
    /// suelta la shell y escribe su primera línea pasan unos milisegundos.
    pub struct Banner {
        label: &'static str,
        preferences: crate::preferences::Preferences,
        facts: crate::system_info::BannerFacts,
        words: crate::i18n::Translator,
    }

    impl Banner {
        pub fn prepare(label: &'static str) -> Banner {
            let started = Instant::now();
            while !crate::system_info::hardware_data_ready()
                && started.elapsed() < HARDWARE_PATIENCE
            {
                std::thread::sleep(Duration::from_millis(5));
            }
            Banner {
                label,
                preferences: crate::system_info::banner_preferences(),
                facts: crate::system_info::BannerFacts::read(),
                words: crate::i18n::Translator::new(&crate::i18n::active_language()),
            }
        }

        /// El texto para una consola de ese tamaño, con el margen de arriba de
        /// una pestaña normal.
        fn text(&self, (cols, rows): (u16, u16)) -> String {
            let banner = crate::system_info::build_banner_with(
                &self.preferences,
                &self.facts,
                self.label,
                crate::identity::current().name,
                cols,
                rows,
                &self.words,
            );
            format!("\r\n{banner}")
        }

        /// Lo escribe en la consola de `pid`. Devuelve cuántas veces hubo que
        /// rehacerlo, o nada si no hay banner porque la shell se adelantó. Con cmd
        /// se pone por encima: de dónde está su cursor se ocupa la consola. Los
        /// editores de línea de las demás (PSReadLine, reedline) recuerdan la fila
        /// de su prompt y moverla los descolocaría. Este proceso no puede tener
        /// consola propia.
        pub fn greet(&self, pid: u32) -> Result<Option<u32>, String> {
            let _attached = Attached::to(pid)?;
            let started = Instant::now();
            let screen = Screen::open()?;
            let size = screen.size().ok_or("la consola ya no está")?;
            let text = self.text(size);
            screen.let_the_shell_settle();
            let above = self.label == super::CMD && started.elapsed() < UNTYPED;
            screen.write_first(&text, above)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::terminal::handoff::{HandoffPipes, PseudoConsoleHost};
        use std::io::{Read, Write};
        use std::os::windows::process::CommandExt;

        const TARGET: &str = "WTERMINAL_TEST_GREET";
        const DETACHED_PROCESS: u32 = 0x0000_0008;

        /// El papel del servidor de traspaso, en su propio proceso sin consola.
        #[test]
        #[ignore = "la lanza el_banner_va_antes_de_lo_que_escribe_la_shell"]
        fn servidor_que_escribe_el_banner() {
            let target = std::env::var(TARGET).unwrap();
            let written = Banner::prepare("cmd.exe")
                .greet(target.parse().unwrap())
                .unwrap();
            std::process::exit(if written.is_some() { 0 } else { 3 });
        }

        /// Pasa una de estas pruebas en un proceso sin consola: su código de
        /// salida y lo que ha contado.
        fn in_another_process(test: &str, pid: u32) -> (Option<i32>, String) {
            let done = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    &format!("platform::handoff_banner::system::tests::{test}"),
                    "--ignored",
                ])
                .env(TARGET, pid.to_string())
                .creation_flags(DETACHED_PROCESS)
                .output()
                .unwrap();
            let told = String::from_utf8_lossy(&done.stdout).into_owned();
            (done.status.code(), told)
        }

        fn greet_from_another_process(pid: u32) -> (Option<i32>, String) {
            in_another_process("servidor_que_escribe_el_banner", pid)
        }

        /// Lo que se ve en una consola con `command` dentro.
        struct Session {
            host: PseudoConsoleHost,
            seen: std::sync::Arc<parking_lot::Mutex<String>>,
            keys: std::sync::Arc<parking_lot::Mutex<std::fs::File>>,
        }

        impl Session {
            fn start(command: &[&str]) -> Session {
                Session::sized(command, (100, 30))
            }

            fn sized(command: &[&str], size: (u16, u16)) -> Session {
                let pipes = HandoffPipes::unique("banner");
                let prepared = PseudoConsoleHost::prepare(&pipes).unwrap();
                let console =
                    crate::terminal::handoff::open_console(&pipes.adopt_request(None, None))
                        .unwrap();
                let seen = std::sync::Arc::new(parking_lot::Mutex::new(String::new()));
                let (mut output, sink) = (console.output, seen.clone());
                let signal = console.signal;
                let keys = std::sync::Arc::new(parking_lot::Mutex::new(console.input));
                let input = keys.clone();
                std::thread::spawn(move || {
                    // Lo que mantiene viva la consola se suelta con la salida.
                    let _open = signal;
                    let mut buffer = [0u8; 4096];
                    while let Ok(size @ 1..) = output.read(&mut buffer) {
                        let text = String::from_utf8_lossy(&buffer[..size]).into_owned();
                        // Como cualquier terminal: dice qué sabe hacer.
                        if text.contains("\x1b[c") {
                            let _ = input.lock().write_all(b"\x1b[?61;6;22c");
                        }
                        sink.lock().push_str(&text);
                    }
                });
                let command: Vec<String> = command.iter().map(|arg| arg.to_string()).collect();
                let host = PseudoConsoleHost::start(prepared, &command, None, size).unwrap();
                Session { host, seen, keys }
            }

            fn type_text(&self, text: &str) {
                self.keys.lock().write_all(text.as_bytes()).unwrap();
            }

            fn wait_for(&self, text: &str) -> String {
                let started = Instant::now();
                loop {
                    let seen = self.seen.lock().clone();
                    if seen.contains(text) {
                        return seen;
                    }
                    assert!(
                        started.elapsed() < Duration::from_secs(20),
                        "no apareció {text:?} en {seen:?}"
                    );
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        }

        #[test]
        fn el_banner_va_antes_de_lo_que_escribe_la_shell() {
            // Calla lo que tarda una shell en arrancar con su perfil.
            let session = Session::start(&[
                "cmd.exe",
                "/d",
                "/c",
                "ping -n 4 127.0.0.1 >nul & echo primera línea de la shell",
            ]);
            let (code, told) = greet_from_another_process(session.host.pid);
            assert_eq!(code, Some(0), "{told}");
            let seen = session.wait_for("de la shell");
            let banner = seen
                .find(env!("CARGO_PKG_VERSION"))
                .expect("la versión, en el título del banner");
            assert!(banner < seen.find("de la shell").unwrap(), "{seen:?}");
            // Las secuencias de color no se ven como texto.
            assert!(!seen.contains("\u{2190}["), "{seen:?}");
        }

        /// cmd de verdad, que escribe nada más empezar: el banner sale siempre y va
        /// delante, y lo de cmd queda entero, en orden y con el cursor detrás.
        #[test]
        fn el_banner_nunca_queda_detras_de_una_shell_rapida() {
            let (code, told) = in_another_process("muchas_shells_rapidas", 0);
            assert_eq!(code, Some(0), "{told}");
        }

        /// Lo mismo con todos los núcleos ocupados, que es cuando más se cruzan.
        /// A mano: dura un minuto y frenaría a las demás pruebas.
        #[test]
        #[ignore = "ocupa todos los núcleos un minuto: a mano, con --ignored"]
        fn shells_rapidas_con_el_equipo_cargado() {
            let (code, told) = in_another_process("muchas_shells_rapidas", 1);
            assert_eq!(code, Some(0), "{told}");
        }

        #[test]
        #[ignore = "la lanza el_banner_nunca_queda_detras_de_una_shell_rapida"]
        fn muchas_shells_rapidas() {
            use std::sync::atomic::{AtomicBool, Ordering};
            let banner = Banner::prepare("cmd.exe");
            let done = AtomicBool::new(false);
            let greet_many = |load: &str| {
                for round in 0..20 {
                    let session = Session::sized(
                        &["cmd.exe", "/d", "/k", "prompt aqui$G&echo primera línea"],
                        (1024, 31),
                    );
                    let remade = banner.greet(session.host.pid).unwrap();
                    let _attached = Attached::to(session.host.pid).unwrap();
                    let screen = Screen::open().unwrap();
                    let started = Instant::now();
                    let seen = loop {
                        let seen = rows_of(&screen);
                        if seen.iter().any(|row| row == "aqui>") {
                            break seen;
                        }
                        assert!(started.elapsed() < Duration::from_secs(20), "{seen:#?}");
                        std::thread::sleep(Duration::from_millis(5));
                    };
                    let case = format!("{load}, vuelta {round}, {remade:?}: {seen:#?}");
                    let at = |text: &str| seen.iter().position(|row| row.contains(text));
                    let title = at(env!("CARGO_PKG_VERSION"));
                    let first = seen.iter().position(|row| row == "primera línea");
                    let prompt = at("aqui>").unwrap();
                    assert!(first.is_some_and(|first| first + 2 == prompt), "{case}");
                    assert!(remade.is_some() && title.is_some(), "{case}");
                    assert!(title < first, "{case}");
                    assert!(at(RESET_AS_TEXT).is_none(), "{case}");
                    let cursor = screen.info().unwrap().dwCursorPosition;
                    assert_eq!((cursor.X, cursor.Y), (5, prompt as i16), "{case}");
                }
            };
            if std::env::var(TARGET).unwrap() == "0" {
                return greet_many("equipo libre");
            }
            std::thread::scope(|scope| {
                let cores = std::thread::available_parallelism().map_or(4, |cores| cores.get());
                for _ in 0..cores * 2 {
                    scope.spawn(|| {
                        while !done.load(Ordering::Relaxed) {
                            std::hint::spin_loop();
                        }
                    });
                }
                let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    greet_many("equipo cargado")
                }));
                done.store(true, Ordering::Relaxed);
                if let Err(reason) = checked {
                    std::panic::resume_unwind(reason);
                }
            });
        }

        /// Lo que se lee en la pantalla, por filas.
        fn rows_of(screen: &Screen) -> Vec<String> {
            let seen = screen.seen().unwrap();
            seen.cells
                .chunks(seen.width)
                .map(|row| {
                    // SAFETY: leídas con Unicode.
                    let row: Vec<u16> = row
                        .iter()
                        .map(|cell| unsafe { cell.Char.UnicodeChar })
                        .collect();
                    String::from_utf16_lossy(&row).trim_end().to_string()
                })
                .collect()
        }

        fn filled(rows: &[String]) -> Vec<String> {
            rows.iter().filter(|row| !row.is_empty()).cloned().collect()
        }

        /// Hasta que el cmd de la consola haya lanzado su programa: ya no toca
        /// los modos. Con el equipo cargado podía apagarlos justo mientras
        /// escribía la shell de mentira, que no los comparte.
        fn wait_for_its_program() {
            let started = Instant::now();
            loop {
                let mut processes = [0u32; 8];
                // SAFETY: la lista vive durante la llamada.
                // cmd, su programa y esta prueba.
                if unsafe { GetConsoleProcessList(&mut processes) } >= 3 {
                    return;
                }
                assert!(started.elapsed() < Duration::from_secs(20));
                std::thread::sleep(Duration::from_millis(2));
            }
        }

        fn set_mode(screen: &Screen, mode: u32) {
            // SAFETY: handle válido.
            unsafe { SetConsoleMode(screen.0, CONSOLE_MODE(mode)) }.unwrap();
        }

        fn write_as_the_shell(screen: &Screen, text: &str) {
            let text: Vec<u16> = text.encode_utf16().collect();
            // SAFETY: handle válido y búfer propio.
            unsafe { WriteConsoleW(screen.0, &text, None, None) }.unwrap();
        }

        const FIRST_LINES: &str = "primera línea\r\n\r\nC:\\carpeta>";
        const PROMPT: &str = "C:\\carpeta>";
        const FROM_THE_TOP: &str = "\x1b[H\x1b[J";

        /// El choque, a propósito: el banner se escribe con los modos apagados
        /// (los dos que lo estropean) y la shell escribe, o no, antes de que se
        /// arregle. Nunca quedan códigos a la vista, y lo de la shell queda
        /// entero, debajo del banner y con el cursor detrás.
        #[test]
        fn arreglar_el_banner_no_pisa_lo_que_escribe_la_shell() {
            let (code, told) = in_another_process("arreglar_con_la_shell_escribiendo", 0);
            assert_eq!(code, Some(0), "{told}");
        }

        #[test]
        #[ignore = "la lanza arreglar_el_banner_no_pisa_lo_que_escribe_la_shell"]
        fn arreglar_con_la_shell_escribiendo() {
            let banner = Banner::prepare("cmd.exe");
            // Una consola estrecha, donde no cabe en una línea, y una como las
            // pestañas de WTerminal, donde sí.
            for size in [(100, 30), (1024, 31)] {
                let session =
                    Session::sized(&["cmd.exe", "/d", "/c", "ping -n 9 127.0.0.1 >nul"], size);
                let _attached = Attached::to(session.host.pid).unwrap();
                wait_for_its_program();
                let screen = Screen::open().unwrap();
                let text = banner.text(screen.size().unwrap());

                assert_eq!(screen.write_first(&text, false).unwrap(), Some(0));
                let clean = rows_of(&screen);
                assert!(clean[1].contains(env!("CARGO_PKG_VERSION")), "{clean:#?}");
                let below = screen.info().unwrap().dwCursorPosition;
                // Sin choque, mirar no cambia nada.
                let settled = screen.settle(&text, above_the_shell(&text, 0));
                assert_eq!(settled.unwrap(), Some(0));
                assert_eq!(rows_of(&screen), clean);

                for mode in [0, 3] {
                    // Nada, todo hasta el prompt, una línea y solo el prompt.
                    for shell in ["", FIRST_LINES, "primera línea\r\n", PROMPT] {
                        let case = format!("{size:?}, modo {mode}, escribe {shell:?}");
                        set_mode(&screen, 7);
                        write_as_the_shell(&screen, FROM_THE_TOP);
                        assert_eq!(screen.cursor(), Some(ORIGIN), "{case}");
                        set_mode(&screen, mode);
                        let raw = above_the_shell(&text, 0);
                        write_as_the_shell(&screen, &raw);
                        set_mode(&screen, 7);
                        assert!(rows_of(&screen).concat().contains(RESET_AS_TEXT), "{case}");
                        write_as_the_shell(&screen, shell);

                        let written = screen.settle(&text, raw).unwrap().is_some();
                        let seen = rows_of(&screen);
                        let now = screen.info().unwrap().dwCursorPosition;
                        let lines: Vec<&str> = shell.split("\r\n").collect();
                        if mode == 0 && size.0 < 1024 && !shell.is_empty() {
                            // El banner da la vuelta en su fila y no se sabe dónde
                            // acaba lo de la shell: se queda todo, y en su columna.
                            let at = seen.iter().position(|row| row.starts_with(lines[0]));
                            let last = lines.len() - 1;
                            let row = at.unwrap_or_else(|| panic!("{case}: {seen:#?}")) + last;
                            assert!(seen[row].starts_with(lines[last]), "{case}: {seen:#?}");
                            let end = lines[last].chars().count();
                            assert_eq!((now.X, now.Y), (end as i16, row as i16), "{case}");
                            continue;
                        }
                        // Con el prompt ya puesto, en una consola más estrecha que
                        // el banner no se arriesga: se queda sin él.
                        let fits = size.0 == 1024 || lines[lines.len() - 1].is_empty();
                        assert_eq!(written, fits, "{case}: {seen:#?}");
                        let (mut expected, top) = if fits {
                            (clean.clone(), usize::try_from(below.Y).unwrap())
                        } else {
                            let empty = vec![String::new(); clean.len()];
                            let top = seen.iter().position(|row| row == lines[0]);
                            (empty, top.unwrap_or_else(|| panic!("{case}: {seen:#?}")))
                        };
                        for (index, line) in lines.iter().enumerate() {
                            expected[top + index] = line.to_string();
                        }
                        assert_eq!(seen, expected, "{case}");
                        let end = COORD {
                            X: lines[lines.len() - 1].chars().count() as i16,
                            Y: (top + lines.len() - 1) as i16,
                        };
                        assert_eq!(now, end, "{case}");
                    }
                }
            }
        }

        /// cmd se adelanta y ya espera en su prompt: el banner entra por encima, todo
        /// baja con el cursor y lo que se teclea cae en su sitio (26-12: una de cada
        /// varias decenas de consolas se quedaba sin banner). Con las demás shells
        /// no se arriesga.
        #[test]
        fn el_banner_entra_por_encima_de_una_shell_que_ya_espera() {
            let (code, told) = in_another_process("banner_con_cmd_en_su_prompt", 0);
            assert_eq!(code, Some(0), "{told}");
        }

        #[test]
        #[ignore = "la lanza el_banner_entra_por_encima_de_una_shell_que_ya_espera"]
        fn banner_con_cmd_en_su_prompt() {
            let banner = Banner::prepare("cmd.exe");
            let session = Session::sized(
                &["cmd.exe", "/d", "/k", "prompt aqui$G&echo primera línea"],
                (1024, 31),
            );
            let _attached = Attached::to(session.host.pid).unwrap();
            let screen = Screen::open().unwrap();
            let wait_until_last = |wanted: &[&str]| {
                let started = Instant::now();
                loop {
                    let seen = rows_of(&screen);
                    let shown = filled(&seen);
                    let last = &shown[shown.len().saturating_sub(wanted.len())..];
                    if last == wanted {
                        return seen;
                    }
                    assert!(started.elapsed() < Duration::from_secs(20), "{seen:#?}");
                    std::thread::sleep(Duration::from_millis(5));
                }
            };
            let clean = wait_until_last(&["primera línea", "aqui>"]);
            let text = banner.text((1024, 31));
            assert_eq!(screen.write_first(&text, false).unwrap(), None);
            assert_eq!(rows_of(&screen), clean);
            assert_eq!(screen.write_first(&text, true).unwrap(), Some(0));
            let seen = wait_until_last(&["primera línea", "aqui>"]);
            let at = usize::try_from(rows_of_text(&text)).unwrap();
            assert!(seen[1].contains(env!("CARGO_PKG_VERSION")), "{seen:#?}");
            assert_eq!(seen[at], "primera línea", "{seen:#?}");
            session.type_text("echo segunda\r");
            let seen = wait_until_last(&["aqui>echo segunda", "segunda", "aqui>"]);
            assert_eq!(seen[at], "primera línea", "{seen:#?}");
        }

        /// cmd apaga los modos y, con el equipo cargado, tarda en encenderlos. Si el
        /// banner se escribe entonces, no se los puede dejar apagados: los saltos
        /// de línea de cmd saldrían como símbolos (`♪◙`).
        #[test]
        fn la_shell_nunca_se_queda_con_los_modos_apagados() {
            let (code, told) = in_another_process("escribir_con_los_modos_apagados", 0);
            assert_eq!(code, Some(0), "{told}");
        }

        #[test]
        #[ignore = "la lanza la_shell_nunca_se_queda_con_los_modos_apagados"]
        fn escribir_con_los_modos_apagados() {
            let banner = Banner::prepare("cmd.exe");
            let session = Session::sized(
                &["cmd.exe", "/d", "/c", "ping -n 9 127.0.0.1 >nul"],
                (1024, 31),
            );
            let _attached = Attached::to(session.host.pid).unwrap();
            wait_for_its_program();
            let screen = Screen::open().unwrap();
            println!("de fábrica: {:?}", screen.mode());
            let text = banner.text(screen.size().unwrap());
            // Apagados del todo, y sin los colores: este último es un modo normal
            // y se devuelve.
            for (found, left) in [(0, 7), (4, 7), (3, 3), (7, 7)] {
                set_mode(&screen, 7);
                write_as_the_shell(&screen, FROM_THE_TOP);
                set_mode(&screen, found);
                assert_eq!(
                    screen.write_first(&text, false).unwrap(),
                    Some(0),
                    "{found}"
                );
                assert_eq!(screen.mode(), Ok(CONSOLE_MODE(left)), "{found}");
                write_as_the_shell(&screen, FIRST_LINES);
                let seen = rows_of(&screen);
                assert!(seen[1].contains(env!("CARGO_PKG_VERSION")), "{seen:#?}");
                let shell = seen.iter().position(|row| row == "primera línea");
                assert_eq!(
                    filled(&seen[shell.unwrap_or_else(|| panic!("{found}: {seen:#?}"))..]),
                    ["primera línea", r"C:\carpeta>"]
                );
            }
        }

        /// Espera sin dormir: `sleep` no baja del milisegundo.
        fn wait_exactly(time: Duration) {
            let started = Instant::now();
            while started.elapsed() < time {
                std::hint::spin_loop();
            }
        }

        /// La shell escribe en cualquier instante mientras se arregla un banner
        /// que ha salido con los códigos a la vista: lo suyo queda siempre
        /// entero, en su columna y en orden (build 26: se perdía su primera
        /// línea).
        #[test]
        fn lo_que_escribe_la_shell_no_se_pierde_nunca() {
            let (code, told) = in_another_process("escribir_a_la_vez_que_la_shell", 0);
            assert_eq!(code, Some(0), "{told}");
        }

        #[test]
        #[ignore = "la lanza lo_que_escribe_la_shell_no_se_pierde_nunca"]
        fn escribir_a_la_vez_que_la_shell() {
            let banner = Banner::prepare("cmd.exe");
            let mut without = 0;
            // En una consola más estrecha que el banner, apagar todos los modos
            // deja un resto que no se distingue de lo de la shell: solo el otro.
            for (size, modes) in [((100, 30), [3, 3]), ((1024, 31), [0, 3])] {
                let session =
                    Session::sized(&["cmd.exe", "/d", "/c", "ping -n 90 127.0.0.1 >nul"], size);
                let _attached = Attached::to(session.host.pid).unwrap();
                wait_for_its_program();
                let screen = Screen::open().unwrap();
                for round in 0..200u64 {
                    set_mode(&screen, 7);
                    write_as_the_shell(&screen, FROM_THE_TOP);
                    let text = banner.text(screen.size().unwrap());
                    set_mode(&screen, modes[round as usize % 2]);
                    let raw = above_the_shell(&text, 0);
                    write_as_the_shell(&screen, &raw);
                    set_mode(&screen, 7);
                    let written = std::thread::scope(|scope| {
                        scope.spawn(|| {
                            let shell = Screen::open().unwrap();
                            wait_exactly(Duration::from_micros(round * 25));
                            // Como cmd: cada cosa en su escritura.
                            for text in ["primera línea", "\r\n", "\r\n", r"C:\carpeta>"] {
                                write_as_the_shell(&shell, text);
                            }
                        });
                        screen.settle(&text, raw).unwrap().is_some()
                    });
                    let seen = rows_of(&screen);
                    let case = format!("{size:?}, vuelta {round}, {written}: {seen:#?}");
                    assert!(!seen.concat().contains(RESET_AS_TEXT), "{case}");
                    let first = seen.iter().position(|row| row == "primera línea");
                    let prompt = seen.iter().position(|row| row == PROMPT);
                    assert!(first.is_some() && first < prompt, "{case}");
                    let cursor = screen.info().unwrap().dwCursorPosition;
                    let end = (PROMPT.len() as i16, prompt.unwrap() as i16);
                    assert_eq!((cursor.X, cursor.Y), end, "{case}");
                    let title = seen
                        .iter()
                        .position(|row| row.contains(env!("CARGO_PKG_VERSION")));
                    assert_eq!(title.is_some(), written, "{case}");
                    assert!(title < first, "{case}");
                    without += usize::from(!written);
                }
            }
            println!("sin banner: {without} de 400");
        }

        /// Otro programa de la misma consola apaga y enciende los modos sin parar,
        /// como hace cmd una vez, y escribe un poco después: el banner sale
        /// siempre entero, y lo suyo debajo.
        #[test]
        fn si_la_shell_cambia_el_modo_no_quedan_codigos_a_la_vista() {
            let (code, told) = in_another_process("escribir_con_el_modo_cambiando", 0);
            assert_eq!(code, Some(0), "{told}");
        }

        #[test]
        #[ignore = "la lanza si_la_shell_cambia_el_modo_no_quedan_codigos_a_la_vista"]
        fn escribir_con_el_modo_cambiando() {
            use std::sync::atomic::{AtomicBool, Ordering};
            let banner = Banner::prepare("cmd.exe");
            for _ in 0..15 {
                let session = Session::start(&["cmd.exe", "/d", "/c", "ping -n 4 127.0.0.1 >nul"]);
                let _attached = Attached::to(session.host.pid).unwrap();
                wait_for_its_program();
                let screen = Screen::open().unwrap();
                let text = banner.text(screen.size().unwrap());
                let done = AtomicBool::new(false);
                let written = std::thread::scope(|scope| {
                    scope.spawn(|| {
                        let other = Screen::open().unwrap();
                        while !done.load(Ordering::Relaxed) {
                            set_mode(&other, 0);
                            set_mode(&other, 7);
                            std::thread::sleep(Duration::from_micros(300));
                        }
                        // Lo que tarda cmd en escribir desde que acaba con los
                        // modos.
                        std::thread::sleep(Duration::from_millis(10));
                        write_as_the_shell(&other, FIRST_LINES);
                    });
                    let written = screen.write_first(&text, false);
                    done.store(true, Ordering::Relaxed);
                    written.unwrap()
                });
                let seen = rows_of(&screen);
                assert!(written.is_some(), "{seen:#?}");
                assert!(!seen.concat().contains(RESET_AS_TEXT), "{seen:#?}");
                let shell = seen.iter().position(|row| row == "primera línea");
                assert!(seen[1].contains(env!("CARGO_PKG_VERSION")), "{seen:#?}");
                assert_eq!(
                    filled(&seen[shell.unwrap_or_else(|| panic!("{seen:#?}"))..]),
                    ["primera línea", r"C:\carpeta>"]
                );
            }
        }

        /// Componer el texto no consulta nada: con los datos ya leídos tiene que
        /// caber de sobra en lo que tarda cmd en escribir.
        #[test]
        fn con_todo_preparado_el_texto_sale_al_momento() {
            let banner = Banner::prepare("cmd.exe");
            let started = Instant::now();
            for size in [(80, 24), (120, 30), (1024, 31)] {
                assert!(banner.text(size).contains(env!("CARGO_PKG_VERSION")));
            }
            let spent = started.elapsed();
            assert!(spent < Duration::from_millis(20), "{spent:?}");
        }

        /// Ni encima de cmd: el programa puede haber dibujado la pantalla.
        #[test]
        fn con_un_programa_ya_en_marcha_no_se_escribe_nada() {
            let session = Session::start(&[
                "cmd.exe",
                "/d",
                "/c",
                "echo ya escrito & ping -n 4 127.0.0.1 >nul",
            ]);
            session.wait_for("ya escrito");
            let (code, told) = greet_from_another_process(session.host.pid);
            assert_eq!(code, Some(3), "{told}");
            assert!(!session.seen.lock().contains(env!("CARGO_PKG_VERSION")));
        }

        #[test]
        fn si_el_programa_ya_ha_terminado_no_se_espera() {
            let (code, told) = in_another_process("conectarse_a_un_programa_terminado", 0);
            assert_eq!(code, Some(0), "{told}");
        }

        #[test]
        #[ignore = "la lanza si_el_programa_ya_ha_terminado_no_se_espera"]
        fn conectarse_a_un_programa_terminado() {
            let mut ended = std::process::Command::new("cmd.exe")
                .args(["/d", "/c", "exit"])
                .creation_flags(DETACHED_PROCESS)
                .spawn()
                .unwrap();
            ended.wait().unwrap();
            // Con su handle todavía abierto, y un PID que no es de nadie.
            for pid in [ended.id(), 0x7fff_fffc] {
                let started = Instant::now();
                assert!(Attached::to(pid).is_err());
                assert!(started.elapsed() < PATIENCE / 2, "{:?}", started.elapsed());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_las_shells_llevan_banner() {
        for (process, expected) in [
            ("cmd.exe", Some("cmd.exe")),
            ("CMD.EXE", Some("cmd.exe")),
            ("powershell.exe", Some("Windows PowerShell")),
            ("pwsh.exe", Some("PowerShell 7")),
            ("nu.exe", Some("Nushell")),
            ("wsl.exe", Some("WSL")),
            ("ubuntu2404.exe", Some("WSL")),
            ("openSUSE-Leap-15.6.exe", Some("WSL")),
            ("python.exe", None),
            ("ping.exe", None),
            ("node.exe", None),
            ("bashtop.exe", None),
            ("", None),
        ] {
            assert_eq!(shell_label(process), expected, "{process}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn toda_shell_que_ofrece_wterminal_es_una_shell() {
        // Una shell nueva en el selector de entorno tiene que estar aquí.
        for env in crate::environments::detect_windows_shells() {
            let shell = env.shell.as_deref().unwrap_or(&env.id);
            assert!(shell_label(shell).is_some(), "{shell} ({})", env.label);
        }
        for tool in crate::packages::actions::windows_shells() {
            assert!(shell_label(tool).is_some(), "{tool}");
        }
    }
}
