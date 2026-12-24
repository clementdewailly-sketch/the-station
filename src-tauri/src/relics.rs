//! Optimisation des reliques : notes, répartition, lieux, reliques du sac.

use std::collections::HashMap;

use serde::Serialize;
use station_core::db::{BagEffect, OwnedRelic};
use station_core::enka::Relic;
use station_core::relics::value::Rank;
use station_core::relics::{from_input, judge_one, notes, report, Account, Fit, Judged, Piece, RelicInput, Report, SLOTS};
use tauri::State;

use crate::combat::work;
use crate::{catalogue, lock_db, AppState, Res, UiError};

/// Relique connue, avec son porteur.
#[derive(Debug, Clone, Serialize)]
pub struct Known {
    owner: Option<u32>,
    #[serde(flatten)]
    relic: OwnedRelic,
}

#[derive(Serialize)]
pub struct Overview {
    /// Les reliques citées dans l'analyse, lues au même moment.
    relics: Vec<Known>,
    report: Report,
}

fn known(state: &AppState, account_id: &str) -> Res<Vec<Known>> {
    let db = lock_db(state)?;
    let worn = db
        .characters(account_id)?
        .into_iter()
        .flat_map(|c| c.relics.into_iter().map(move |relic| Known { owner: Some(c.character_id), relic }));
    let mut all: Vec<Known> = worn.collect();
    all.extend(db.bag(account_id)?.into_iter().map(|b| Known { owner: None, relic: b.relic }));
    Ok(all)
}

fn piece(k: &Known) -> Option<Piece> {
    let r = &k.relic;
    Some(Piece {
        id: r.id.clone(),
        owner: k.owner,
        set_id: r.set_id,
        slot: SLOTS.into_iter().find(|s| s.as_str() == r.slot)?,
        rarity: r.rarity,
        level: r.level,
        main: r.main.property.clone(),
        subs: r.subs.iter().map(|s| (s.property.clone(), s.value)).collect(),
    })
}

/// Priorités choisies par le joueur ; un réglage abîmé ne bloque pas l'analyse.
fn ranks(state: &AppState, account_id: &str) -> Res<HashMap<u32, Rank>> {
    let saved = lock_db(state)?.setting(&format!("relics.ranks.{account_id}"))?;
    Ok(saved.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default())
}

#[tauri::command]
pub async fn relics_report(state: State<'_, AppState>, account_id: String) -> Res<Overview> {
    let relics = known(&state, &account_id)?;
    let ranks = ranks(&state, &account_id)?;
    work(&state, account_id, move |ctx, roster, _, played| {
        let a = Account {
            builds: roster.to_vec(),
            pieces: relics.iter().filter_map(piece).collect(),
            ranks,
            played: played.into_iter().flatten().collect(),
        };
        let report = report(ctx.data, ctx.kits, &a);
        Ok(Overview { relics, report })
    })
    .await
}

/// Note de chaque relique portée par un personnage.
#[tauri::command]
pub async fn relics_notes(state: State<'_, AppState>, account_id: String, character_id: u32) -> Res<Vec<(String, Fit)>> {
    let pieces: Vec<Piece> =
        known(&state, &account_id)?.iter().filter(|k| k.owner == Some(character_id)).filter_map(piece).collect();
    work(&state, account_id, move |ctx, roster, _, _| {
        let build = roster.iter().find(|b| b.character == character_id);
        Ok(build.map(|b| notes(ctx.data, ctx.kits, b, &pieces)).unwrap_or_default())
    })
    .await
}

fn read(state: &AppState, input: &RelicInput) -> Res<Relic> {
    Ok(from_input(&catalogue(state), input)?)
}

/// Juge une relique saisie à la main, sans l'enregistrer.
#[tauri::command]
pub async fn relics_judge(state: State<'_, AppState>, account_id: String, input: RelicInput) -> Res<Judged> {
    let new = Piece::of("saisie".into(), None, &read(&state, &input)?);
    let relics = known(&state, &account_id)?;
    let ranks = ranks(&state, &account_id)?;
    work(&state, account_id, move |ctx, roster, _, played| {
        let a = Account {
            builds: roster.to_vec(),
            pieces: relics.iter().filter_map(piece).collect(),
            ranks,
            played: played.into_iter().flatten().collect(),
        };
        Ok(judge_one(ctx.data, ctx.kits, &a, &new))
    })
    .await
}

#[tauri::command]
pub fn relics_add(state: State<AppState>, account_id: String, input: RelicInput) -> Res<BagEffect> {
    let relic = read(&state, &input)?;
    Ok(lock_db(&state)?.save_bag_relic(&account_id, &relic, "manuel")?)
}

/// Oublie des reliques du sac, recyclées en jeu.
#[tauri::command]
pub fn relics_forget(state: State<AppState>, account_id: String, ids: Vec<String>) -> Res<()> {
    Ok(lock_db(&state)?.delete_bag_relics(&account_id, &ids)?)
}

/// Le joueur a fait ces changements en jeu.
#[tauri::command]
pub fn relics_wear(state: State<AppState>, account_id: String, character_id: u32, ids: Vec<String>) -> Res<()> {
    if ids.is_empty() {
        return Err(UiError("aucune relique à équiper".into()));
    }
    Ok(lock_db(&state)?.wear_relics(&account_id, character_id, &ids)?)
}
