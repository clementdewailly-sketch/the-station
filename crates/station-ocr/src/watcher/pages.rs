//! Pages hors des fiches : sac, succès, équipes, résultats de fin de jeu.

use super::*;

impl Watcher {
    /// Relique choisie dans le Sac. Seules celles que personne ne porte sont
    /// transmises, après deux lectures égales.
    pub(super) fn read_bag(&mut self, img: &Image, view: &Viewport, events: &mut Vec<Event>) -> Result<(), OcrError> {
        let mut sig = Signature::of(img, Self::rect(view, BAG_PANEL));
        sig.0.extend(Signature::of(img, Self::rect(view, BAG_OWNER)).0);
        if sig.difference(&self.bag_sig) > CHANGED {
            self.bag_sig = sig;
            self.bag_tries = 0;
        }
        if self.bag_tries >= MAX_TRIES {
            return Ok(());
        }
        self.bag_tries += 1;
        self.zones.borrow_mut().clear();
        let panel = self.read(img, view, BAG_PANEL, 1.0)?;
        let owner = self.read(img, view, BAG_OWNER, 1.0)?;
        let read = parse_relic(&self.catalogue, &self.names, &panel);
        let equipped = is_equipped(&owner);
        let result = match &read {
            Ok(_) if equipped => "relique portée",
            Ok(_) => "relique libre",
            Err(RelicError::Unsure) => "relique vue, lecture incomplète",
            Err(RelicError::NotARelic) => "rien de reconnu",
        };
        let text = self.zones.take().join("\n");
        self.pages.insert("Sac".into(), format!("  image : {} × {}\n{text}\n  résultat : {result}", img.width, img.height));
        let relic = read.ok().filter(|_| !equipped);
        if relic.is_some() && relic == self.bag_seen {
            self.bag_tries = MAX_TRIES;
            events.extend(relic.filter(|r| !self.bag_sent.contains(r)).map(|r| {
                self.bag_sent.push(r.clone());
                Event::BagRelic(r)
            }));
        } else {
            self.bag_seen = relic;
        }
        Ok(())
    }

    /// Liste des succès, que le joueur fait défiler. Un succès compte après
    /// avoir été lu deux fois, sur deux images différentes ou non.
    pub(super) fn read_achievements(&mut self, img: &Image, view: &Viewport, events: &mut Vec<Event>) -> Result<(), OcrError> {
        let sig = Signature::of(img, Self::rect(view, FULL));
        let change = sig.difference(&self.achievements.sig);
        if change > CHANGED {
            self.achievements.sig = sig;
            self.achievements.reads = 0;
        }
        // La liste défile : le texte serait flou, et la lecture inutile.
        if change > MOVING && self.achievements.moving < MAX_MOVING {
            self.achievements.moving += 1;
            return Ok(());
        }
        self.achievements.moving = 0;
        if self.achievements.reads >= 2 {
            return Ok(());
        }
        self.achievements.reads += 1;
        self.zones.borrow_mut().clear();
        let lines = self.read(img, view, FULL, 0.9)?;
        let done = parse_achievements(&self.names, &lines);
        let text: Vec<String> = lines.iter().map(|l| format!("{} [{:.0},{:.0}]", l.text, l.x, l.y)).collect();
        // L'UID est écrit en bas de l'écran.
        let text = text.into_iter().filter(|t| find_uid(t).is_none()).collect::<Vec<_>>().join(" | ");
        self.pages.insert("Succès".into(), format!("  image : {} × {}\n  {text}\n  résultat : {} accomplis", img.width, img.height, done.len()));
        let mut sure = Vec::new();
        for id in done {
            let seen = self.achievements.seen.entry(id).or_insert(0u32);
            *seen += 1;
            if *seen == 2 {
                sure.push(id);
            }
        }
        if !sure.is_empty() {
            events.push(Event::Achievements(sure));
        }
        Ok(())
    }

    pub(super) fn read_team(&mut self, img: &Image, view: &Viewport, now: f64, events: &mut Vec<Event>) -> Result<(), OcrError> {
        self.next_team = now + TEAM_EVERY;
        let lines = self.read(img, view, TEAM, 0.9)?;
        let Some(team) = parse_lineup(&self.names, &lines, self.female) else { return Ok(()) };
        self.context = None;
        let same = match &self.team {
            Some((prev, n)) if *prev == team => n + 1,
            _ => 1,
        };
        if same == 1 {
            // À confirmer sans attendre.
            self.next_team = now + 0.4;
        } else {
            self.next_team = now + TEAM_KNOWN;
        }
        if same == 2 {
            events.push(Event::Lineup(team.clone()));
        }
        if same >= 2 && self.run_teams.last() != Some(&team) {
            self.run_teams.push(team.clone());
        }
        self.team = Some((team, same));
        Ok(())
    }

    /// Résultat accompagné des équipes vues pendant le défi.
    fn endgame(&mut self, result: EndgameResult) -> Event {
        // Deux nœuds, sauf si l'écran en montre un autre nombre.
        // L'Arbitre de l'instable se joue un adversaire à la fois.
        let nodes = match result.nodes.len() {
            0 if result.mode == EndgameMode::AnomalyArbitration => 1,
            0 => 2,
            n => n,
        };
        let teams = if self.last_mode.is_some() { teams_of_run(&self.run_teams, nodes) } else { Vec::new() };
        self.run_teams.clear();
        Event::Endgame { result, teams }
    }

    pub(super) fn read_result(&mut self, img: &Image, view: &Viewport, now: f64, events: &mut Vec<Event>) -> Result<(), OcrError> {
        let zone = Self::rect(view, RESULT_TITLE);
        let mut boxes = self.ocr.detect(img, zone, 0.4 / view.scale)?;
        // Le titre est l'un des textes les plus grands de la zone.
        boxes.retain(|b| b.h / view.scale >= 34.0);
        boxes.sort_by(|a, b| b.h.total_cmp(&a.h));
        let mut lines = Vec::new();
        for b in boxes.into_iter().take(4) {
            let l = self.ocr.read_line(img, b, crate::Charset::Latin)?;
            lines.push(view.line(Anchor::Center, l.text, (b.x, b.y, b.w, b.h), l.confidence));
        }
        if result_title(&lines).is_none() {
            // Écran quitté : le dernier résultat lu est le bon.
            if let (Some((r, _)), false) = (self.result.take(), self.result_sent) {
                events.push(self.endgame(r));
            }
            self.result_sent = false;
            return Ok(());
        }
        if self.result_sent {
            return Ok(());
        }
        let lines = self.read(img, view, FULL, 0.8)?;
        let mode = self.last_mode.filter(|(_, t)| now - t < MODE_MEMORY).map(|(m, _)| m);
        if let Some(r) = parse_result(&lines, mode) {
            // Les scores défilent avant de se figer : trois lectures égales.
            let same = match &self.result {
                Some((prev, n)) if *prev == r => n + 1,
                _ => 1,
            };
            if same >= 3 {
                events.push(self.endgame(r.clone()));
                self.result_sent = true;
            }
            self.result = Some((r, same));
        }
        // Tant que l'écran de résultat est là, on regarde plus souvent.
        self.next_result = now + 0.8;
        Ok(())
    }
}
