//! Image de la fenêtre du jeu, prise à l'écran.
//!
//! La lecture ne touche jamais au jeu. L'image est copiée depuis l'écran,
//! telle que Windows l'affiche, comme le ferait une capture d'écran ordinaire.
//! Aucun processus n'est ouvert, rien n'est injecté. On demande seulement à
//! Windows où se trouve la fenêtre et si elle est visible.
//!
//! L'import automatique, lancé par l'utilisateur, déplace la souris et clique
//! par les fonctions ordinaires de Windows ([`Capture::click`] et suivantes),
//! seulement quand le jeu est au premier plan. Rien n'est fait pour masquer ces
//! clics, et ils cessent dès que l'utilisateur bouge la souris.

/// Capture au format BGRA, lignes de haut en bas.
pub struct Frame<'a> {
    pub width: usize,
    pub height: usize,
    pub bgra: &'a [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unavailable {
    /// Le jeu n'est pas lancé.
    NotRunning,
    /// Fenêtre réduite, ou recouverte par une autre.
    Hidden,
    /// Windows a refusé la copie, ou système non pris en charge.
    Failed,
}

/// Pourquoi un geste n'a pas été fait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// Le jeu n'est plus au premier plan, ou le point visé est hors du jeu.
    NotInFront,
    /// L'utilisateur a repris la souris.
    UserMoved,
    /// Le jeu a plus de droits que l'app (administrateur) : Windows protège ses
    /// fenêtres des gestes d'un programme ordinaire.
    Denied,
    /// Windows n'a pas accepté le geste.
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// E : relique suivante.
    Next,
    /// Échap : retour.
    Back,
}

pub const SUPPORTED: bool = cfg!(windows);

#[cfg(windows)]
pub use windows_impl::{is_elevated, lower_thread_priority, restart_elevated, wait_for_exit, Capture};

#[cfg(not(windows))]
#[derive(Default)]
pub struct Capture;

#[cfg(not(windows))]
impl Capture {
    pub fn new() -> Self {
        Self
    }

    pub fn grab(&mut self) -> Result<Frame<'_>, Unavailable> {
        Err(Unavailable::Failed)
    }

    pub fn release_pointer(&mut self) {}

    pub fn follow_pointer(&mut self) {}

    pub fn check_user(&self) -> Result<(), Refused> {
        Err(Refused::Failed)
    }

    pub fn click(&mut self, _x: f32, _y: f32) -> Result<(), Refused> {
        Err(Refused::Failed)
    }

    pub fn press(&mut self, _key: Key) -> Result<(), Refused> {
        Err(Refused::Failed)
    }

    pub fn drag(&mut self, _from: (f32, f32), _to: (f32, f32)) -> Result<(), Refused> {
        Err(Refused::Failed)
    }
}

#[cfg(not(windows))]
pub fn lower_thread_priority() {}

#[cfg(not(windows))]
pub fn is_elevated() -> bool {
    false
}

#[cfg(not(windows))]
pub fn restart_elevated(_args: &str) -> bool {
    false
}

#[cfg(not(windows))]
pub fn wait_for_exit(_pid: u32) {}

#[cfg(windows)]
mod windows_impl {
    use std::ptr::{null, null_mut};
    use std::thread::sleep;
    use std::time::Duration;

    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ACCESS_DENIED, HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, ClientToScreen, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDC,
        ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
        SRCCOPY,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentProcessId, GetCurrentThread, OpenProcess, OpenProcessToken, SetProcessInformation, SetThreadPriority,
        WaitForSingleObject, ProcessPowerThrottling, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE, PROCESS_SYNCHRONIZE,
        THREAD_PRIORITY_BELOW_NORMAL,
    };
    use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetAncestor, GetClientRect, GetCursorPos, GetForegroundWindow, GetWindowDisplayAffinity,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetCursorPos, WindowFromPoint, GA_ROOT, SW_SHOWNORMAL,
        WDA_EXCLUDEFROMCAPTURE,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP,
        MAPVK_VK_TO_VSC, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEINPUT, VK_E, VK_ESCAPE,
    };

    use super::{Frame, Key, Refused, Unavailable};

    /// Titres de la fenêtre selon la version du jeu.
    const TITLES: [&str; 3] = ["Honkai: Star Rail", "崩坏：星穹铁道", "崩壞：星穹鐵道"];
    const CLASS: &str = "UnityWndClass";

    /// Points (en fraction de la fenêtre) qui doivent être dégagés : les zones
    /// lues et le centre.
    const PROBES: [(f32, f32); 7] =
        [(0.06, 0.05), (0.2, 0.07), (0.12, 0.4), (0.5, 0.25), (0.6, 0.6), (0.87, 0.3), (0.87, 0.9)];

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn find_window() -> Option<HWND> {
        let class = wide(CLASS);
        TITLES.iter().find_map(|t| {
            let title = wide(t);
            // SAFETY : chaînes UTF-16 terminées par un zéro, valides pendant l'appel.
            let hwnd = unsafe { FindWindowW(class.as_ptr(), title.as_ptr()) };
            (!hwnd.is_null()).then_some(hwnd)
        })
    }

    /// Fenêtre de l'app que Windows laisse hors des copies d'écran : le jeu se
    /// lit à travers elle.
    fn is_glass(hwnd: HWND) -> bool {
        let (mut process, mut affinity) = (0, 0);
        // SAFETY : écrit seulement dans ces deux nombres.
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut process);
            process == GetCurrentProcessId() && GetWindowDisplayAffinity(hwnd, &mut affinity) != 0 && affinity == WDA_EXCLUDEFROMCAPTURE
        }
    }

    /// Rectangle de l'image du jeu à l'écran (x, y, largeur, hauteur), si la
    /// fenêtre est entièrement visible.
    fn visible_area(hwnd: HWND) -> Option<(i32, i32, i32, i32)> {
        let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let mut origin = POINT { x: 0, y: 0 };
        // SAFETY : simples questions posées à Windows ; une fenêtre fermée
        // entre-temps fait échouer l'appel, sans autre effet.
        unsafe {
            if IsWindowVisible(hwnd) == 0
                || IsIconic(hwnd) != 0
                || GetClientRect(hwnd, &mut rect) == 0
                || ClientToScreen(hwnd, &mut origin) == 0
            {
                return None;
            }
            let (w, h) = (rect.right, rect.bottom);
            if !(640..=16384).contains(&w) || !(360..=16384).contains(&h) {
                return None;
            }
            let clear = PROBES.iter().all(|(fx, fy)| {
                let p = POINT { x: origin.x + (w as f32 * fx) as i32, y: origin.y + (h as f32 * fy) as i32 };
                let top = GetAncestor(WindowFromPoint(p), GA_ROOT);
                top == hwnd || is_glass(top)
            });
            clear.then_some((origin.x, origin.y, w, h))
        }
    }

    /// Mémoire de copie, réutilisée d'une image à l'autre.
    struct Buffer {
        dc: HDC,
        bitmap: HBITMAP,
        previous: HGDIOBJ,
        bits: *mut u8,
        width: i32,
        height: i32,
    }

    impl Buffer {
        fn new(screen: HDC, width: i32, height: i32) -> Option<Self> {
            // SAFETY : structure entièrement initialisée ; chaque échec libère
            // ce qui a été créé avant lui.
            unsafe {
                let dc = CreateCompatibleDC(screen);
                if dc.is_null() {
                    return None;
                }
                let mut info: BITMAPINFO = std::mem::zeroed();
                info.bmiHeader = BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    // Hauteur négative : lignes de haut en bas.
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..std::mem::zeroed()
                };
                let mut bits = null_mut();
                let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
                if bitmap.is_null() || bits.is_null() {
                    DeleteDC(dc);
                    return None;
                }
                let previous = SelectObject(dc, bitmap);
                Some(Self { dc, bitmap, previous, bits: bits.cast(), width, height })
            }
        }
    }

    impl Drop for Buffer {
        fn drop(&mut self) {
            // SAFETY : objets créés par `new` et possédés par cette structure.
            unsafe {
                SelectObject(self.dc, self.previous);
                DeleteObject(self.bitmap);
                DeleteDC(self.dc);
            }
        }
    }

    #[derive(Default)]
    pub struct Capture {
        buffer: Option<Buffer>,
        /// Fenêtre et position de la dernière image copiée.
        last: Option<(HWND, (i32, i32, i32, i32))>,
        /// Où l'import a laissé la souris.
        pointer: Option<(i32, i32)>,
    }

    /// Écart de souris, en pixels, qui veut dire que l'utilisateur l'a prise.
    const USER_MOVE: i32 = 12;

    fn send(input: INPUT) -> Result<(), Refused> {
        // SAFETY : une seule entrée, entièrement initialisée.
        let sent = unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) };
        if sent == 1 { Ok(()) } else { Err(refusal()) }
    }

    /// À appeler juste après un geste refusé par Windows.
    fn refusal() -> Refused {
        // SAFETY : lit seulement le dernier code d'erreur du fil.
        if unsafe { GetLastError() } == ERROR_ACCESS_DENIED { Refused::Denied } else { Refused::Failed }
    }

    fn mouse(flags: u32) -> Result<(), Refused> {
        let mi = MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 };
        send(INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } })
    }

    fn cursor() -> Option<(i32, i32)> {
        let mut p = POINT { x: 0, y: 0 };
        // SAFETY : écrit seulement dans `p`.
        (unsafe { GetCursorPos(&mut p) } != 0).then_some((p.x, p.y))
    }

    impl Capture {
        pub fn new() -> Self {
            Self::default()
        }

        /// Copie l'image du jeu, si elle est entièrement visible à l'écran.
        pub fn grab(&mut self) -> Result<Frame<'_>, Unavailable> {
            let hwnd = find_window().ok_or(Unavailable::NotRunning)?;
            let (x, y, w, h) = visible_area(hwnd).ok_or(Unavailable::Hidden)?;
            self.last = Some((hwnd, (x, y, w, h)));
            // SAFETY : le contexte d'écran est rendu avant de quitter le bloc,
            // et la copie reste dans les limites de la mémoire allouée.
            unsafe {
                let screen = GetDC(null::<core::ffi::c_void>() as HWND);
                if screen.is_null() {
                    return Err(Unavailable::Failed);
                }
                if self.buffer.as_ref().is_none_or(|b| (b.width, b.height) != (w, h)) {
                    self.buffer = Buffer::new(screen, w, h);
                }
                let copied =
                    self.buffer.as_ref().is_some_and(|b| BitBlt(b.dc, 0, 0, w, h, screen, x, y, SRCCOPY) != 0);
                ReleaseDC(null_mut(), screen);
                GdiFlush();
                // Une fenêtre passée devant pendant la copie ne doit pas être lue.
                if visible_area(hwnd) != Some((x, y, w, h)) {
                    return Err(Unavailable::Hidden);
                }
                match &self.buffer {
                    Some(b) if copied => Ok(Frame {
                        width: w as usize,
                        height: h as usize,
                        bgra: std::slice::from_raw_parts(b.bits, w as usize * h as usize * 4),
                    }),
                    _ => Err(Unavailable::Failed),
                }
            }
        }
    }

    // Gestes de l'import automatique. Les coordonnées sont en pixels de l'image.
    impl Capture {
        /// Oublie la position de la souris : un nouvel import peut commencer.
        pub fn release_pointer(&mut self) {
            self.pointer = None;
        }

        /// Prend la position actuelle de la souris comme point de départ.
        pub fn follow_pointer(&mut self) {
            self.pointer = cursor();
        }

        /// Vérifie que le jeu est devant et que l'utilisateur n'a pas repris la
        /// souris.
        pub fn check_user(&self) -> Result<(), Refused> {
            let (hwnd, _) = self.last.ok_or(Refused::NotInFront)?;
            // SAFETY : simple question posée à Windows.
            if unsafe { GetForegroundWindow() } != hwnd {
                return Err(Refused::NotInFront);
            }
            if let (Some((x, y)), Some((cx, cy))) = (self.pointer, cursor()) {
                if (x - cx).abs() > USER_MOVE || (y - cy).abs() > USER_MOVE {
                    return Err(Refused::UserMoved);
                }
            }
            Ok(())
        }

        fn place(&mut self, x: f32, y: f32) -> Result<(), Refused> {
            let (hwnd, (left, top, w, h)) = self.last.ok_or(Refused::NotInFront)?;
            if !(0.0..w as f32).contains(&x) || !(0.0..h as f32).contains(&y) {
                return Err(Refused::NotInFront);
            }
            let p = POINT { x: left + x as i32, y: top + y as i32 };
            // SAFETY : questions posées à Windows, puis déplacement du curseur.
            unsafe {
                // Le point visé doit bien appartenir au jeu, pas à une fenêtre
                // passée par-dessus.
                if GetAncestor(WindowFromPoint(p), GA_ROOT) != hwnd {
                    return Err(Refused::NotInFront);
                }
                if SetCursorPos(p.x, p.y) == 0 {
                    return Err(refusal());
                }
            }
            self.pointer = cursor();
            Ok(())
        }

        pub fn click(&mut self, x: f32, y: f32) -> Result<(), Refused> {
            self.check_user()?;
            self.place(x, y)?;
            sleep(Duration::from_millis(60));
            mouse(MOUSEEVENTF_LEFTDOWN)?;
            sleep(Duration::from_millis(60));
            mouse(MOUSEEVENTF_LEFTUP)
        }

        pub fn press(&mut self, key: Key) -> Result<(), Refused> {
            self.check_user()?;
            let vk = match key {
                Key::Next => VK_E,
                Key::Back => VK_ESCAPE,
            };
            // SAFETY : simple table de correspondance de Windows.
            let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
            let event = |flags| {
                let ki = KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 };
                send(INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } })
            };
            event(0)?;
            sleep(Duration::from_millis(60));
            event(KEYEVENTF_KEYUP)
        }

        pub fn drag(&mut self, from: (f32, f32), to: (f32, f32)) -> Result<(), Refused> {
            const STEPS: i32 = 30;
            self.check_user()?;
            self.place(from.0, from.1)?;
            sleep(Duration::from_millis(60));
            mouse(MOUSEEVENTF_LEFTDOWN)?;
            let mut moved = Ok(());
            for i in 1..=STEPS {
                sleep(Duration::from_millis(18));
                let t = i as f32 / STEPS as f32;
                moved = self.place(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
                if moved.is_err() {
                    break;
                }
            }
            sleep(Duration::from_millis(300));
            // Le bouton est toujours relâché, même si le geste a été coupé.
            mouse(MOUSEEVENTF_LEFTUP).and(moved)
        }
    }

    /// Le jeu passe avant la lecture : ce fil travaille en priorité réduite.
    pub fn lower_thread_priority() {
        // SAFETY : ne concerne que le fil appelant.
        unsafe {
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
            // Derrière un jeu en plein écran, Windows ralentit fortement les
            // apps cachées : la lecture prendrait trop de retard.
            let state = PROCESS_POWER_THROTTLING_STATE {
                Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
                StateMask: 0,
            };
            SetProcessInformation(
                GetCurrentProcess(),
                ProcessPowerThrottling,
                (&raw const state).cast(),
                std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
            );
        }
    }

    /// Vrai si The Station a été lancée en administrateur.
    pub fn is_elevated() -> bool {
        // SAFETY : interroge seulement le processus de l'app ; le jeton est
        // refermé dans tous les cas.
        unsafe {
            let mut token = null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return false;
            }
            let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
            let size = std::mem::size_of::<TOKEN_ELEVATION>() as u32;
            let mut written = 0;
            let ok = GetTokenInformation(token, TokenElevation, (&raw mut elevation).cast(), size, &mut written);
            CloseHandle(token);
            ok != 0 && elevation.TokenIsElevated != 0
        }
    }

    /// Relance The Station en administrateur : Windows demande l'accord de
    /// l'utilisateur. Faux s'il refuse.
    pub fn restart_elevated(args: &str) -> bool {
        let Ok(exe) = std::env::current_exe() else { return false };
        let (verb, file, args) = (wide("runas"), wide(&exe.to_string_lossy()), wide(args));
        // SAFETY : chaînes UTF-16 terminées par un zéro, valides pendant l'appel.
        let r = unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), file.as_ptr(), args.as_ptr(), null(), SW_SHOWNORMAL) };
        // Au-delà de 32, le programme est lancé (règle de Windows).
        r as usize > 32
    }

    /// Attend la fin d'un ancien exemplaire de The Station, dix secondes au plus.
    pub fn wait_for_exit(pid: u32) {
        // SAFETY : droit d'attente seulement ; un processus déjà fini ne s'ouvre pas.
        unsafe {
            let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if !process.is_null() {
                WaitForSingleObject(process, 10_000);
                CloseHandle(process);
            }
        }
    }
}
