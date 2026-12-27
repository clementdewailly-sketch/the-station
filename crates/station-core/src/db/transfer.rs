//! Envoi des données du joueur vers un autre appareil (du PC à l'iPhone).
//!
//! Une sauvegarde est un fichier SQLite : trop gros pour passer par des codes à
//! l'écran. Ici, chaque table est écrite colonne par colonne, sans les index ni
//! le journal ; une fois compressé, c'est plusieurs fois plus petit.

use std::collections::BTreeSet;

use rusqlite::types::{Value as Sql, ValueRef};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::*;

/// Écrit au début de l'envoi : dit que c'est bien le nôtre.
const FORMAT: &str = "the-station-1";
/// Ce qui n'a de sens que sur l'appareil où c'est noté : jamais envoyé.
const LOCAL: &[&str] = &["seen_version", "screen.*", "hoyolab.*", "catalogue.*", "*.checked_at", "art.own.*"];
/// Choix d'affichage et liens reçus : ceux de l'appareil restent, s'il est déjà utilisé.
const KEPT: &[&str] = &["theme", "prefs", "modes.draft", "shares.received"];

#[derive(Serialize, Deserialize)]
struct Sent {
    format: String,
    schema: u32,
    tables: Vec<Table>,
}

#[derive(Serialize, Deserialize)]
struct Table {
    name: String,
    columns: Vec<String>,
    /// Une liste de valeurs par colonne.
    values: Vec<Vec<Value>>,
}

fn matches(list: &[&str], key: &str) -> bool {
    list.iter().any(|l| match (l.strip_suffix('*'), l.strip_prefix('*')) {
        (Some(start), _) => key.starts_with(start),
        (_, Some(end)) => key.ends_with(end),
        _ => *l == key,
    })
}

/// Tables du joueur, dans l'ordre de création : un compte avant ce qui en dépend.
fn tables(conn: &Connection) -> Result<Vec<String>> {
    let mut st = conn.prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name <> 'journal' ORDER BY rowid")?;
    let names = st.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(names)
}

fn columns(conn: &Connection, table: &str) -> Result<Vec<String>> {
    let mut st = conn.prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid")?;
    let names = st.query_map([table], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(names)
}

fn to_json(v: ValueRef) -> Result<Value> {
    Ok(match v {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => i.into(),
        ValueRef::Real(f) => f.into(),
        ValueRef::Text(t) => String::from_utf8_lossy(t).into(),
        ValueRef::Blob(_) => return Err(Error::Invalid("donnée impossible à envoyer".into())),
    })
}

fn to_sql(v: Value) -> Option<Sql> {
    Some(match v {
        Value::Null => Sql::Null,
        Value::Number(n) => n.as_i64().map(Sql::Integer).or(n.as_f64().map(Sql::Real))?,
        Value::String(s) => Sql::Text(s),
        _ => return None,
    })
}

impl Db {
    /// Tout ce que le joueur possède ou a noté, prêt à être compressé.
    pub fn to_transfer(&self) -> Result<String> {
        let mut sent = Sent { format: FORMAT.into(), schema: self.schema_version()?, tables: Vec::new() };
        for name in tables(&self.conn)? {
            let columns = columns(&self.conn, &name)?;
            let mut values = vec![Vec::new(); columns.len()];
            let mut st = self.conn.prepare(&format!("SELECT * FROM {name}"))?;
            let mut rows = st.query([])?;
            while let Some(r) = rows.next()? {
                if name == "meta" && matches(LOCAL, &r.get::<_, String>(0)?) {
                    continue;
                }
                for (i, list) in values.iter_mut().enumerate() {
                    list.push(to_json(r.get_ref(i)?)?);
                }
            }
            sent.tables.push(Table { name, columns, values });
        }
        Ok(serde_json::to_string(&sent)?)
    }

    /// Base faite d'un envoi reçu. `self` est celle de cet appareil : ses
    /// réglages propres passent dans la nouvelle. Rien n'est changé ici.
    pub fn from_transfer(&self, text: &str) -> Result<Self> {
        let bad = || Error::Invalid("ces données ne viennent pas de The Station, ou sont abîmées".into());
        let sent: Sent = serde_json::from_str(text).map_err(|_| bad())?;
        if sent.format != FORMAT || sent.schema == 0 {
            return Err(bad());
        }
        if sent.schema > SCHEMA_VERSION {
            return Err(Error::Invalid("l'envoi vient d'une version plus récente de l'app : mets d'abord celle-ci à jour".into()));
        }
        // D'abord dans la structure de celui qui envoie, mise à niveau ensuite.
        let mut db = Self { conn: Connection::open_in_memory()?, path: None };
        db.configure()?;
        let tx = db.conn.transaction()?;
        for (i, sql) in MIGRATIONS.iter().enumerate().take(sent.schema as usize) {
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", (i + 1) as u32)?;
        }
        let known: BTreeSet<String> = tables(&tx)?.into_iter().collect();
        for t in sent.tables {
            // Les noms entrent dans la requête : seuls ceux de notre structure passent.
            let ours: BTreeSet<String> = if known.contains(&t.name) { columns(&tx, &t.name)?.into_iter().collect() } else { return Err(bad()) };
            let rows = t.values.first().map_or(0, Vec::len);
            let named: BTreeSet<&String> = t.columns.iter().collect();
            if named.len() != t.columns.len() || t.columns.iter().any(|c| !ours.contains(c)) || t.values.len() != t.columns.len() || t.values.iter().any(|v| v.len() != rows) {
                return Err(bad());
            }
            let marks = vec!["?"; t.columns.len()].join(", ");
            let mut st = tx.prepare(&format!("INSERT INTO {} ({}) VALUES ({marks})", t.name, t.columns.join(", ")))?;
            let mut lists: Vec<_> = t.values.into_iter().map(Vec::into_iter).collect();
            for _ in 0..rows {
                let row = lists.iter_mut().map(|l| l.next().and_then(to_sql)).collect::<Option<Vec<Sql>>>().ok_or_else(bad)?;
                st.execute(rusqlite::params_from_iter(row)).map_err(|_| bad())?;
            }
        }
        tx.commit()?;
        db.migrate()?;

        let used = !self.accounts()?.is_empty();
        let mut st = self.conn.prepare("SELECT key, value FROM meta")?;
        let own = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        for (key, value) in own.collect::<rusqlite::Result<Vec<_>>>()? {
            if matches(LOCAL, &key) || (used && matches(KEPT, &key)) {
                db.set_setting(&key, &value)?;
            }
        }
        Ok(db)
    }

    /// Quelque chose a été noté ici depuis le dernier envoi reçu : le journal
    /// repart de zéro à chaque envoi.
    pub fn touched(&self) -> Result<bool> {
        Ok(self.conn.query_row("SELECT EXISTS (SELECT 1 FROM journal)", [], |r| r.get(0))?)
    }
}
