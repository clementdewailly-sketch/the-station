//! Équipes gardées dans le jeu, et téléphone qui y mène.

use super::*;

/// Barre des numéros d'équipe : le numéro choisi est souligné d'un trait blanc.
const SLOTS: Zone = Zone { x: 500.0, y: 101.0, w: 910.0, h: 2.0, anchor: Anchor::Center };
/// Longueur du trait.
const UNDERLINE: std::ops::RangeInclusive<usize> = 90..=150;
/// Après un changement d'emplacement, les noms du précédent restent un instant.
const NEW_SLOT: f64 = 0.4;
/// Une équipe égale à la précédente, incomplète ou vide n'est crue qu'après ce
/// temps : les personnages apparaissent peut-être encore.
const DOUBTFUL: f64 = 2.0;
/// Relecture : le joueur peut modifier l'équipe affichée.
const TEAM_RECHECK: f64 = 3.0;
const MENU_EVERY: f64 = 0.3;

#[derive(Default)]
pub(super) struct TeamPage {
    /// Quand l'emplacement affiché a changé.
    since: f64,
    next: f64,
    /// Équipe de l'emplacement affiché, et nombre de lectures égales.
    seen: Option<(Lineup, u32)>,
    /// Équipe de l'emplacement affiché juste avant.
    before: Option<Lineup>,
    /// Ce qui a déjà été transmis, par emplacement.
    pub(super) sent: BTreeMap<u32, (Option<String>, Lineup)>,
}

#[derive(Default)]
pub(super) struct Menu {
    wanted: bool,
    next: f64,
}

impl Watcher {
    /// Chercher le téléphone du jeu : seulement quand l'import doit y passer.
    pub fn seek_menu(&mut self, wanted: bool) {
        self.menu.wanted = wanted;
    }

    pub(super) fn read_menu(&mut self, img: &Image, view: &Viewport, now: f64) -> Result<(), OcrError> {
        if !self.menu.wanted || self.header.is_some() || self.tabs || self.view.team.is_some() {
            self.view.menu.clear();
        } else if now >= self.menu.next {
            self.menu.next = now + MENU_EVERY;
            self.view.menu = menu_tiles(&self.read(img, view, MENU, 0.8)?);
        }
        Ok(())
    }

    /// L'en-tête vient d'être relu : `header` s'il n'est pas celui d'une fiche.
    pub(super) fn open_teams(&mut self, header: Option<&[Line]>, now: f64) {
        if !header.is_some_and(is_team_page) {
            self.view.team = None;
        } else if self.view.team.is_none() {
            self.view.team = Some(TeamView::default());
            self.teams = TeamPage { since: now, sent: std::mem::take(&mut self.teams.sent), ..TeamPage::default() };
            (self.uid_seen, self.uid_tries) = (None, 0);
            self.context = None;
        }
    }

    /// Emplacement choisi : centre du trait blanc et numéro au-dessus.
    fn selected_slot(&self, img: &Image, view: &Viewport) -> Result<Option<(u32, f32)>, OcrError> {
        let width = SLOTS.w as usize;
        let row = img.crop_resized(Self::rect(view, SLOTS), width, 1);
        let mut line: Option<(usize, usize)> = None;
        let mut start = 0;
        for x in 0..=width {
            if x < width && row.pixel(x, 0).iter().all(|v| *v > 200) {
                continue;
            }
            if x - start > line.map_or(0, |(a, b)| b - a) {
                line = Some((start, x));
            }
            start = x + 1;
        }
        let Some((a, b)) = line.filter(|(a, b)| UNDERLINE.contains(&(b - a))) else { return Ok(None) };
        let x = SLOTS.x + (a + b) as f32 / 2.0;
        // Entre la marque de l'équipe active, à gauche, et l'étoile, à droite.
        let number = Zone { x: x - 31.0, y: 46.0, w: 56.0, h: 46.0, anchor: Anchor::Center };
        let read = self.ocr.read_line(img, Self::rect(view, number), crate::Charset::Digits)?;
        let slot = read.text.trim().parse().ok().filter(|n| read.confidence >= 0.7 && (1..=99).contains(n));
        Ok(slot.map(|n| (n, x)))
    }

    pub(super) fn read_game_team(&mut self, img: &Image, view: &Viewport, now: f64, events: &mut Vec<Event>) -> Result<(), OcrError> {
        let Some((slot, x)) = self.selected_slot(img, view)? else { return Ok(()) };
        let shown = self.view.team.get_or_insert_default();
        shown.x = x;
        if shown.slot != Some(slot) {
            (shown.slot, shown.read) = (Some(slot), false);
            self.teams.before = self.teams.seen.take().map(|(t, _)| t);
            (self.teams.since, self.teams.next) = (now, now + NEW_SLOT);
        }
        if now < self.teams.next {
            return Ok(());
        }
        self.read_uid(img, view, events)?;
        let lines = self.read(img, view, TEAM_MEMBERS, 1.0)?;
        let team = parse_game_team(&self.names, &lines, self.female);
        let text: Vec<String> = lines.iter().map(|l| format!("{} [{:.0},{:.0}]", l.text, l.x, l.y)).collect();
        let result = match &team {
            Some(t) if t.is_empty() => "emplacement vide".to_string(),
            Some(t) => format!("{} membres", t.len()),
            None => "lecture incomplète".into(),
        };
        self.pages.insert(
            format!("Équipe {slot}"),
            format!("  image : {} × {}\n  {}\n  résultat : {result}", img.width, img.height, text.join(" | ")),
        );
        let Some(team) = team else {
            self.teams.seen = None;
            return Ok(());
        };
        let same = match &self.teams.seen {
            Some((t, n)) if *t == team => n + 1,
            _ => 1,
        };
        let doubtful = team.len() < 4 || self.teams.before.as_ref() == Some(&team);
        let sure = same >= 2 && (!doubtful || now - self.teams.since >= DOUBTFUL);
        self.teams.seen = Some((team.clone(), same));
        if !sure {
            return Ok(());
        }
        self.teams.next = now + TEAM_RECHECK;
        self.view.team = Some(TeamView { slot: Some(slot), x, read: true });
        let name = team_name(&self.read(img, view, HEADER, 1.0)?);
        let sent = (name.clone(), team.clone());
        if self.teams.sent.get(&slot) != Some(&sent) {
            self.teams.sent.insert(slot, sent);
            events.push(Event::GameTeam { slot, name, team });
        }
        Ok(())
    }
}
