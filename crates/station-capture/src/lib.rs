//! Image de la fenêtre du jeu, prise à l'écran.
//!
//! Règle absolue : ne jamais toucher au jeu. L'image est copiée depuis
//! l'écran, telle que Windows l'affiche, comme le ferait une capture d'écran
//! ordinaire. Aucun processus n'est ouvert, rien n'est injecté, aucun message
//! ni aucune touche n'est envoyé à la fenêtre. On demande seulement à Windows
//! où elle se trouve et si elle est visible.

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

pub const SUPPORTED: bool = cfg!(windows);

#[cfg(windows)]
pub use windows_impl::{lower_thread_priority, Capture};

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
}

#[cfg(not(windows))]
pub fn lower_thread_priority() {}

#[cfg(windows)]
mod windows_impl {
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, ClientToScreen, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDC,
        ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
        SRCCOPY,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetAncestor, GetClientRect, IsIconic, IsWindowVisible, WindowFromPoint, GA_ROOT,
    };

    use super::{Frame, Unavailable};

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
                GetAncestor(WindowFromPoint(p), GA_ROOT) == hwnd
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
    }

    impl Capture {
        pub fn new() -> Self {
            Self::default()
        }

        /// Copie l'image du jeu, si elle est entièrement visible à l'écran.
        pub fn grab(&mut self) -> Result<Frame<'_>, Unavailable> {
            let hwnd = find_window().ok_or(Unavailable::NotRunning)?;
            let (x, y, w, h) = visible_area(hwnd).ok_or(Unavailable::Hidden)?;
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

    /// Le jeu passe avant la lecture : ce fil travaille en priorité réduite.
    pub fn lower_thread_priority() {
        // SAFETY : ne concerne que le fil appelant.
        unsafe {
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        }
    }
}
