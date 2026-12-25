//! Lecture de la vitrine publique d'un joueur via Enka.Network.
//!
//! Seules les données que le joueur affiche lui-même dans son profil en jeu
//! (environ 8 personnages) sont disponibles. Aucune connexion au compte,
//! aucun contact avec le client du jeu.
//!
//! Règles d'Enka respectées : User-Agent identifiable, respect du délai `ttl`
//! renvoyé par l'API (pas de nouvelle requête avant son expiration), aucune
//! énumération d'UID.

use serde::{Deserialize, Serialize};

use crate::catalogue::{Catalogue, Slot};
use crate::error::{Error, Result};

pub const API_BASE: &str = "https://enka.network/api/hsr/uid/";

/// Vérifie qu'un UID a la forme attendue (9 ou 10 chiffres).
pub fn validate_uid(uid: &str) -> Result<()> {
    let ok = (9..=10).contains(&uid.len()) && uid.bytes().all(|b| b.is_ascii_digit());
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid(
            "un UID se compose de 9 ou 10 chiffres (visible en bas à gauche de l'écran en jeu)".into(),
        ))
    }
}

/// Serveur déduit du premier chiffre de l'UID.
pub fn server_of(uid: &str) -> &'static str {
    match uid.as_bytes().first() {
        Some(b'1' | b'2') => "Chine",
        Some(b'5') => "Chine (Bilibili)",
        Some(b'6') => "Amérique",
        Some(b'7') => "Europe",
        Some(b'8') => "Asie",
        Some(b'9') => "TW, HK, MO",
        _ => "Inconnu",
    }
}

/// Message clair pour chaque code d'erreur documenté par Enka.
pub fn http_error_message(status: u16) -> String {
    match status {
        400 => "UID refusé par Enka : vérifie qu'il est correct.".into(),
        404 => "Aucun joueur avec cet UID.".into(),
        424 => "Le jeu est en maintenance ou a été mis à jour : Enka sera de retour sous peu.".into(),
        429 => "Trop de demandes : patiente une minute avant de réessayer.".into(),
        500 | 502 | 503 => "Enka ne répond pas pour le moment. Réessaie plus tard.".into(),
        s => format!("Enka a répondu avec une erreur inattendue (code {s})."),
    }
}

// ---------------------------------------------------------------------------
// Format brut de l'API (seuls les champs utiles sont lus ; les valeurs
// absentes valent 0, comme dans le format du jeu)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct RawResponse {
    #[serde(rename = "detailInfo")]
    pub detail: Option<RawDetail>,
    #[serde(default)]
    pub ttl: Option<u64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawDetail {
    #[serde(default)]
    pub nickname: String,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub world_level: u32,
    #[serde(default)]
    pub signature: String,
    #[serde(default)]
    pub friend_count: u32,
    #[serde(default)]
    pub record_info: Option<RawRecord>,
    #[serde(default)]
    pub avatar_detail_list: Vec<RawAvatar>,
    #[serde(default)]
    pub assist_avatar_list: Vec<RawAvatar>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawRecord {
    #[serde(default)]
    pub achievement_count: u32,
    #[serde(default)]
    pub avatar_count: u32,
    #[serde(default)]
    pub equipment_count: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawAvatar {
    pub avatar_id: u32,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub promotion: u32,
    #[serde(default)]
    pub rank: u32,
    #[serde(default)]
    pub enhanced_id: u32,
    /// Ex-eidolons débloqués ; absent quand il n'y en a pas.
    #[serde(default)]
    pub ex_rank_list: Vec<u32>,
    #[serde(default)]
    pub skill_tree_list: Vec<RawSkill>,
    #[serde(default)]
    pub equipment: Option<RawEquipment>,
    #[serde(default)]
    pub relic_list: Vec<RawRelic>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawSkill {
    pub point_id: u32,
    #[serde(default)]
    pub level: u32,
}

#[derive(Debug, Deserialize)]
pub struct RawEquipment {
    pub tid: u32,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub promotion: u32,
    #[serde(default)]
    pub rank: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawRelic {
    pub tid: u32,
    #[serde(rename = "type", default)]
    pub slot: u8,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub main_affix_id: u32,
    #[serde(default)]
    pub sub_affix_list: Vec<RawSubAffix>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawSubAffix {
    pub affix_id: u32,
    #[serde(default)]
    pub cnt: u32,
    #[serde(default)]
    pub step: u32,
}

// ---------------------------------------------------------------------------
// Résultat interprété, prêt à enregistrer
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Stat {
    pub property: String,
    pub value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SubStat {
    pub property: String,
    pub value: f64,
    /// Nombre de jets (1 à l'obtention, +1 par amélioration tombée dessus).
    pub rolls: u32,
    /// Paliers supplémentaires obtenus sur l'ensemble des jets.
    pub steps: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Relic {
    pub piece_id: u32,
    pub set_id: u32,
    pub slot: Slot,
    pub rarity: u8,
    pub level: u32,
    pub main: Stat,
    pub subs: Vec<SubStat>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LightConeState {
    pub id: u32,
    pub level: u32,
    pub promotion: u32,
    pub superimposition: u32,
}

/// Renforcements accordés par le jeu à un personnage déjà sorti.
/// `None` : la source n'en dit rien.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Upgrades {
    /// Ex-eidolon (« Eidolon d'affinité ») débloqué. À part des six eidolons.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ex_eidolon: Option<bool>,
    /// Novaflare (« Flamme nova ») actif. Le jeu l'active d'office et permet de
    /// revenir à la version d'origine. Sans objet pour qui n'en a pas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub novaflare: Option<bool>,
}

impl Upgrades {
    /// Garde ce qui était connu là où la nouvelle source se tait.
    pub fn or(self, known: Self) -> Self {
        Self { ex_eidolon: self.ex_eidolon.or(known.ex_eidolon), novaflare: self.novaflare.or(known.novaflare) }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CharacterState {
    pub id: u32,
    pub level: u32,
    pub promotion: u32,
    pub eidolon: u32,
    #[serde(flatten)]
    pub upgrades: Upgrades,
    pub light_cone: Option<LightConeState>,
    /// Points de traces (identifiant du point → niveau).
    pub traces: Vec<(u32, u32)>,
    pub relics: Vec<Relic>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Showcase {
    pub uid: String,
    pub nickname: String,
    pub level: u32,
    pub world_level: u32,
    pub signature: String,
    pub achievement_count: u32,
    pub character_count: u32,
    pub characters: Vec<CharacterState>,
    /// Pièces ou personnages inconnus du catalogue (nouveau patch pas encore
    /// intégré) : ignorés plutôt que mal affichés.
    pub skipped: u32,
    /// Délai minimal avant une nouvelle demande, en secondes.
    pub ttl: u64,
}

/// Valeur d'une stat principale : base + palier × niveau.
pub fn main_value(base: f64, step: f64, level: u32) -> f64 {
    base + step * level as f64
}

/// Valeur d'une sous-stat : base × jets + palier × paliers.
pub fn sub_value(base: f64, step: f64, rolls: u32, steps: u32) -> f64 {
    base * rolls as f64 + step * steps as f64
}

fn interpret_relic(cat: &Catalogue, raw: &RawRelic) -> Option<Relic> {
    let piece = cat.relic(raw.tid)?;
    let main_affix = cat.main_affix(piece.main_group, raw.main_affix_id)?;
    let mut subs = Vec::with_capacity(raw.sub_affix_list.len());
    for s in &raw.sub_affix_list {
        let a = cat.sub_affix(piece.sub_group, s.affix_id)?;
        // Une sous-stat a toujours au moins un jet.
        let rolls = s.cnt.max(1);
        subs.push(SubStat {
            property: a.property.clone(),
            value: sub_value(a.base, a.step, rolls, s.step),
            rolls,
            steps: s.step,
        });
    }
    Some(Relic {
        piece_id: piece.id,
        set_id: piece.set_id,
        slot: Slot::from_index(raw.slot).unwrap_or(piece.slot),
        rarity: piece.rarity,
        level: raw.level,
        main: Stat {
            property: main_affix.property.clone(),
            value: main_value(main_affix.base, main_affix.step, raw.level),
        },
        subs,
    })
}

/// Interprète une réponse brute d'Enka à l'aide du catalogue.
pub fn interpret(cat: &Catalogue, uid: &str, body: &[u8]) -> Result<Showcase> {
    let raw: RawResponse = serde_json::from_slice(body)
        .map_err(|e| Error::Import(format!("réponse d'Enka illisible : {e}")))?;
    let detail = raw
        .detail
        .ok_or_else(|| Error::Import("la réponse d'Enka ne contient pas de profil".into()))?;

    let mut skipped = 0;
    let mut characters: Vec<CharacterState> = Vec::new();
    // Personnages de soutien puis vitrine ; un même personnage n'est gardé qu'une fois.
    for a in detail.assist_avatar_list.iter().chain(detail.avatar_detail_list.iter()) {
        if cat.character(a.avatar_id).is_none() {
            skipped += 1;
            continue;
        }
        if let Some(pos) = characters.iter().position(|c| c.id == a.avatar_id) {
            characters.remove(pos);
        }
        let light_cone = a.equipment.as_ref().and_then(|e| {
            if cat.light_cone(e.tid).is_none() {
                skipped += 1;
                return None;
            }
            Some(LightConeState {
                id: e.tid,
                level: e.level.max(1),
                promotion: e.promotion,
                superimposition: e.rank.clamp(1, 5),
            })
        });
        let mut relics = Vec::with_capacity(a.relic_list.len());
        for r in &a.relic_list {
            match interpret_relic(cat, r) {
                Some(rel) => relics.push(rel),
                None => skipped += 1,
            }
        }
        relics.sort_by_key(|r| r.slot as u8);
        characters.push(CharacterState {
            id: a.avatar_id,
            level: a.level.max(1),
            promotion: a.promotion,
            eidolon: a.rank.min(6),
            upgrades: Upgrades {
                // Une liste absente ne prouve rien.
                ex_eidolon: (!a.ex_rank_list.is_empty()).then_some(true),
                novaflare: Some(a.enhanced_id > 0),
            },
            light_cone,
            traces: a.skill_tree_list.iter().map(|s| (s.point_id, s.level)).collect(),
            relics,
        });
    }

    let record = detail.record_info.unwrap_or(RawRecord {
        achievement_count: 0,
        avatar_count: 0,
        equipment_count: 0,
    });
    Ok(Showcase {
        uid: uid.to_string(),
        nickname: detail.nickname,
        level: detail.level,
        world_level: detail.world_level,
        signature: detail.signature,
        achievement_count: record.achievement_count,
        character_count: record.avatar_count,
        characters,
        skipped,
        ttl: raw.ttl.unwrap_or(60),
    })
}
