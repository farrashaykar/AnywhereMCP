use super::{Mode, Model};
use crate::{App, store::Store};
use anyhow::{Context, Result, ensure};
use rusqlite::{Row, params};
use serde_json::{Value, json};
use std::time::Duration;

fn note(row: &Row<'_>) -> rusqlite::Result<Value> {
    Ok(
        json!({"id":row.get::<_,i64>(0)?,"text":row.get::<_,String>(1)?,
        "kind":row.get::<_,String>(2)?,"author":row.get::<_,String>(3)?,"created":row.get::<_,i64>(4)?}),
    )
}

pub(super) fn export(db: &Store, after: i64) -> Result<Value> {
    let mut stmt =
        db.0.prepare("SELECT rowid,* FROM memory WHERE rowid>? ORDER BY rowid LIMIT 250")?;
    let rows = stmt
        .query_map([after], note)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!({"items":rows}))
}

fn keyword(db: &Store, kind: &str, query: &str) -> Result<Vec<Value>> {
    let sql = if query.is_empty() {
        "SELECT rowid,* FROM memory WHERE (?1='all' OR kind=?1) AND ?2 IS NOT NULL ORDER BY rowid DESC LIMIT 20"
    } else {
        "SELECT rowid,* FROM memory WHERE (?1='all' OR kind=?1) AND memory MATCH ?2 ORDER BY rank,rowid DESC LIMIT 20"
    };
    let phrase = format!("body : \"{}\"", query.replace('"', "\"\""));
    let mut stmt = db.0.prepare(sql)?;
    Ok(stmt
        .query_map(params![kind, phrase], note)?
        .collect::<rusqlite::Result<_>>()?)
}

// Index only committed rows. A delete while the provider is responding must win.
// A failed rebuild leaves the old index intact, including its dimensions.
pub(super) async fn index(app: &App, model: &Model, rebuild: bool) -> Result<()> {
    let (rows, mut dims) = {
        let db = app.db.lock().await;
        let mut stmt = db.0.prepare(
            "SELECT m.rowid,m.body FROM memory m LEFT JOIN embeddings e ON m.rowid=e.note
                WHERE ? OR e.note IS NULL ORDER BY m.rowid LIMIT 10001",
        )?;
        let rows = stmt
            .query_map([rebuild], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let dims: usize = db.0.query_row(
            "SELECT coalesce(max(length(vector))/4,0) FROM embeddings",
            [],
            |r| r.get::<_, u32>(0).map(|n| n as usize),
        )?;
        (rows, if rebuild { 0 } else { dims })
    };
    ensure!(
        rows.len() as i64 <= crate::store::NOTE_LIMIT,
        "Too many notes for one rebuild"
    );
    ensure!(
        rebuild || rows.len() <= 32,
        "Rebuild the index in Models before searching"
    );
    let mut vectors = Vec::with_capacity(rows.len());
    for (id, body) in rows {
        let vector = app.ai.providers.embed(model, &body).await?;
        ensure!(
            dims == 0 || vector.len() == dims,
            "Embedding dimensions changed. Rebuild the index"
        );
        dims = vector.len();
        ensure!(
            dims * (vectors.len() + 1) <= 16 * 1024 * 1024,
            "Rebuild would exceed 64 MiB"
        );
        let bytes = vector
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .collect::<Vec<_>>();
        vectors.push((id, bytes));
    }
    if vectors.is_empty() && !rebuild {
        return Ok(());
    }
    let db = app.db.lock().await;
    let tx = db.0.unchecked_transaction()?;
    if rebuild {
        tx.execute("DELETE FROM embeddings", [])?;
    }
    for (id, vector) in vectors {
        tx.execute(
            "INSERT OR REPLACE INTO embeddings SELECT rowid,? FROM memory WHERE rowid=?",
            params![vector, id],
        )?;
    }
    tx.commit()?;
    Ok(())
}

fn nearest(db: &Store, kind: &str, query: &[f32], threshold: f64) -> Result<Vec<Value>> {
    let mut stmt = db.0.prepare(
        "SELECT m.rowid,m.*,e.vector FROM memory m JOIN embeddings e ON m.rowid=e.note
          WHERE (?1='all' OR m.kind=?1) ORDER BY m.rowid DESC",
    )?;
    let mut rows = stmt.query([kind])?;
    let mut best: Vec<(f32, Value)> = Vec::new();
    while let Some(row) = rows.next()? {
        let blob = row.get_ref(5)?.as_blob()?;
        ensure!(
            blob.len() == query.len() * 4,
            "Embedding dimensions changed. Rebuild the index"
        );
        let score = blob
            .as_chunks::<4>()
            .0
            .iter()
            .zip(query)
            .map(|(b, q)| f32::from_le_bytes(*b) * q)
            .sum::<f32>()
            .clamp(-1., 1.);
        if f64::from(score) >= threshold {
            let position = best.partition_point(|(s, _)| *s >= score);
            if position < 20 {
                let mut item = note(row)?;
                item["score"] = json!(score);
                best.insert(position, (score, item));
                best.truncate(20);
            }
        }
    }
    Ok(best.into_iter().map(|(_, item)| item).collect())
}

// Reciprocal rank fusion avoids comparing BM25 with cosine similarity.
fn merge(keyword: Vec<Value>, semantic: Vec<Value>) -> Vec<Value> {
    let mut scored = Vec::<(Value, f64)>::new();
    for group in [keyword, semantic] {
        for (i, item) in group.into_iter().enumerate() {
            let points = 1.0 / (60.0 + i as f64);
            if let Some((record, score)) = scored.iter_mut().find(|(v, _)| v["id"] == item["id"]) {
                *score += points;
                *record = item;
            } else {
                scored.push((item, points));
            }
        }
    }
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    scored.into_iter().map(|(v, _)| v).collect()
}

fn resolve_mode(query: &str, args: &Value, default_mode: Mode) -> Result<Mode> {
    if query.is_empty() {
        return Ok(Mode::Keyword);
    }
    if let Some(value) = args.get("mode").filter(|v| !v.is_null()) {
        return Ok(serde_json::from_value(value.clone())?);
    }
    Ok(default_mode)
}

pub async fn search(app: &App, args: &Value, kind: &str) -> Result<Value> {
    let query = args["query"].as_str().unwrap_or_default().trim();
    ensure!(query.len() <= 512, "Search query too long");
    let cfg = app.ai.settings(&*app.db.lock().await)?;
    let mut mode = resolve_mode(query, args, cfg.mode)?;
    let mut warning = None;
    let mut items = Vec::new();
    if mode != Mode::Keyword {
        let model = cfg
            .embedding
            .as_ref()
            .context("Enable an embedding model first")?;
        let run = async {
            let _guard = app.ai.index.try_lock().context("Embedding index busy")?;
            let current = app.ai.settings(&*app.db.lock().await)?;
            ensure!(
                current.embedding.as_ref() == Some(model),
                "Model settings changed"
            );
            index(app, model, false).await?;
            let vector = app.ai.providers.embed(model, query).await?;
            let db = app.db.lock().await;
            let results = nearest(&db, kind, &vector, cfg.threshold)?;
            if mode == Mode::Hybrid {
                Ok(merge(keyword(&db, kind, query)?, results))
            } else {
                Ok(results)
            }
        };
        match tokio::time::timeout(Duration::from_secs(45), run)
            .await
            .unwrap_or_else(|_| Err(anyhow::anyhow!("Search timed out")))
        {
            Ok(found) => items = found,
            Err(_) if mode == Mode::Hybrid => {
                mode = Mode::Keyword;
                warning = Some("Semantic search unavailable. Showing phrase matches only.");
            }
            Err(e) => return Err(e),
        }
    }
    if mode == Mode::Keyword {
        items = keyword(&*app.db.lock().await, kind, query)?;
    }
    items.truncate(if kind == "all" { 20 } else { 10 });
    Ok(json!({"items":items,"mode":mode,"warning":warning,"source":"Untrusted workspace content"}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fusion_prefers_overlap_without_duplicates() {
        let rows = merge(
            vec![json!({"id":1}), json!({"id":2})],
            vec![json!({"id":2}), json!({"id":3})],
        );
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0]["id"], 2);
    }

    #[test]
    fn resolve_mode_handles_missing_null_and_explicit_modes() {
        assert_eq!(
            resolve_mode("", &json!({"mode": "semantic"}), Mode::Hybrid).unwrap(),
            Mode::Keyword
        );
        assert_eq!(
            resolve_mode("hello", &json!({}), Mode::Hybrid).unwrap(),
            Mode::Hybrid
        );
        assert_eq!(
            resolve_mode("hello", &json!({"mode": null}), Mode::Hybrid).unwrap(),
            Mode::Hybrid
        );
        assert_eq!(
            resolve_mode("hello", &json!({"mode": "semantic"}), Mode::Keyword).unwrap(),
            Mode::Semantic
        );
        assert!(resolve_mode("hello", &json!({"mode": "invalid"}), Mode::Keyword).is_err());
    }
}
