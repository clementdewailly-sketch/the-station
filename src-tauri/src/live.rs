//! Aide en direct des Guerres des monnaies : la petite fenêtre au-dessus du jeu,
//! et l'état de la partie que la lecture à l'écran y envoie. L'app regarde
//! seulement : aucun clic n'est fait pour cette aide.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use serde::Serialize;
use station_core::catalogue::Catalogue;
use station_core::screen::currency::{Board, Roster};
use station_core::screen::ExtraNames;
use station_ocr::faces::Faces;
use station_ocr::Watcher;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::screen::{Command, Screen};
use crate::{complement, AppState, Res};

pub const WINDOW: &str = "aide";
const SIZE: LogicalSize<f64> = LogicalSize::new(372.0, 560.0);
/// Images introuvables de suite avant de ne plus insister : sans connexion.
const MAX_MISSES: u32 = 2;

#[derive(Default)]
pub struct Live {
    wanted: AtomicBool,
    board: Mutex<Option<Board>>,
}

/// Ce que voit l'interface.
#[derive(Debug, Clone, Serialize)]
pub struct LiveState {
    /// L'aide est ouverte.
    open: bool,
    /// Partie en cours, pendant la phase de préparation.
    board: Option<Board>,
}

impl Live {
    pub fn state(&self) -> LiveState {
        LiveState { open: self.wanted.load(Ordering::Relaxed), board: self.board.lock().unwrap_or_else(|p| p.into_inner()).clone() }
    }

    fn want(&self, app: &AppHandle, wanted: bool) {
        self.wanted.store(wanted, Ordering::Relaxed);
        if !wanted {
            *self.board.lock().unwrap_or_else(|p| p.into_inner()) = None;
        }
        let _ = app.emit("live", self.state());
    }

    fn publish(&self, app: &AppHandle, board: Option<&Board>) {
        let mut shared = self.board.lock().unwrap_or_else(|p| p.into_inner());
        if shared.as_ref() != board {
            *shared = board.cloned();
            drop(shared);
            let _ = app.emit("live", self.state());
        }
    }
}

/// Appelé par la lecture à l'écran : commence ou cesse de suivre la partie.
pub fn prepare(app: &AppHandle, watcher: &mut Watcher, cat: &Catalogue, names: impl FnOnce() -> Result<ExtraNames, String>) -> Result<(), String> {
    let wanted = app.state::<Live>().wanted.load(Ordering::Relaxed);
    if wanted != watcher.follows_currency() {
        watcher.follow_currency(if wanted { Some(material(&app.state::<AppState>(), cat, &names()?)?) } else { None });
    }
    Ok(())
}

/// Envoie la partie lue à l'interface. `None` : le jeu n'est plus là.
pub fn publish(app: &AppHandle, watcher: Option<&Watcher>) {
    let live = app.state::<Live>();
    if live.wanted.load(Ordering::Relaxed) {
        live.publish(app, watcher.and_then(Watcher::currency));
    }
}

/// Personnages de la saison, leurs noms et leurs icônes.
fn material(state: &AppState, cat: &Catalogue, extra: &ExtraNames) -> Result<(Roster, Faces), String> {
    let roster = Roster::new(&state.modes.json(), cat, extra).map_err(|e| e.to_string())?;
    let more = complement(state);
    let mut faces = Faces::default();
    let mut misses = 0;
    for f in &roster.fighters {
        let Some(c) = f.character else { continue };
        // Le Pionnier existe en deux visages, au choix du joueur.
        for c in if c >= 8000 { vec![c, if c % 2 == 0 { c - 1 } else { c + 1 }] } else { vec![c] } {
            let path = format!("icon/character/{c}.png");
            let png = state.images.quick(&cat.pack.info.revision, &more, &path, misses < MAX_MISSES);
            match png.as_deref().and_then(decode) {
                Some((w, h, rgba)) => {
                    misses = 0;
                    faces.add(f.id, f.cost, w, h, &rgba);
                }
                None => misses += 1,
            }
        }
    }
    Ok((roster, faces))
}

fn decode(bytes: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::Rgba {
        return None;
    }
    buf.truncate(info.buffer_size());
    Some((info.width as usize, info.height as usize, buf))
}

#[tauri::command]
pub fn live_state(live: State<Live>) -> LiveState {
    live.state()
}

/// Ouvre la petite fenêtre. Asynchrone : sous Windows, créer une fenêtre depuis
/// une commande ordinaire bloquerait l'app.
#[tauri::command]
pub async fn live_open(app: AppHandle) -> Res<()> {
    if let Some(w) = app.get_webview_window(WINDOW) {
        w.show()?;
    } else {
        let mut builder = WebviewWindowBuilder::new(&app, WINDOW, WebviewUrl::App("index.html#aide".into()))
            .title("Aide en direct")
            .inner_size(SIZE.width, SIZE.height)
            .min_inner_size(300.0, 220.0)
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .maximizable(false)
            // Invisible pour les captures : l'app lit le jeu à travers elle.
            .content_protected(true)
            // Le jeu garde le clavier.
            .focused(false);
        // La première fois : à droite, et plus grande sur un grand écran.
        if let Some(m) = app.primary_monitor()? {
            let (size, origin) = (m.size().to_logical::<f64>(m.scale_factor()), m.position().to_logical::<f64>(m.scale_factor()));
            let grown = (size.width / 1920.0).clamp(1.0, 1.7);
            let (w, h) = (SIZE.width * grown, SIZE.height * grown);
            builder = builder.inner_size(w, h).position(origin.x + size.width - w - 16.0, origin.y + size.height * 0.2);
        }
        let window = builder.build()?;
        let handle = app.clone();
        window.on_window_event(move |e| {
            if matches!(e, WindowEvent::Destroyed) {
                handle.state::<Live>().want(&handle, false);
                handle.state::<Screen>().send(Command::Live);
            }
        });
    }
    app.state::<Live>().want(&app, true);
    app.state::<Screen>().send(Command::Live);
    Ok(())
}

#[tauri::command]
pub fn live_close(app: AppHandle) -> Res<()> {
    if let Some(w) = app.get_webview_window(WINDOW) {
        w.close()?;
    }
    Ok(())
}

/// La petite fenêtre ne survit pas à l'app.
pub fn close_with_main(app: &AppHandle) {
    let handle = app.clone();
    if let Some(main) = app.get_webview_window("main") {
        main.on_window_event(move |e| {
            if matches!(e, WindowEvent::Destroyed) {
                let _ = live_close(handle.clone());
            }
        });
    }
}
