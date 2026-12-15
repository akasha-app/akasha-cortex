use crate::{Result, limit};
use graph::Graph;
use serde::Deserialize;
use serde_json::{Value, json};
use store::Store;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    id: Option<String>,
    incident: Option<String>,
    history: Option<String>,
    after: Option<String>,
    after_rev: Option<i64>,
    version: Option<i64>,
    limit: Option<usize>,
}

pub fn inspect(store: &Store, g: &Graph, q: Query) -> Result<Value> {
    let n = limit(q.limit)?;
    if let Some(id) = q.history {
        if q.id.is_some() || q.incident.is_some() || q.after.is_some() || q.version.is_some() {
            return Err("invalid_request");
        }
        let mut rows = store
            .history(&id, q.after_rev.unwrap_or(0), (n + 1) as u32)
            .map_err(crate::storage_error)?;
        let next = (rows.len() > n).then(|| rows[n - 1].0);
        rows.truncate(n);
        let items: Vec<_> = rows
            .into_iter()
            .map(|(rev, entry)| json!({"rev":rev,"entry":entry}))
            .collect();
        return Ok(json!({"items":items,"next_rev":next}));
    }
    if q.after_rev.is_some() || (q.after.is_some() && q.version.is_none()) {
        return Err("invalid_request");
    }
    crate::check_version(g, q.version)?;
    let mut rows: Box<dyn Iterator<Item = (&str, &graph::Entry)>> = match (&q.id, &q.incident) {
        (None, None) => Box::new(g.entries.iter().map(|(k, v)| (k.as_str(), v))),
        (Some(id), None) => Box::new(
            g.entries
                .get_key_value(id)
                .map(|(k, v)| (k.as_str(), v))
                .into_iter(),
        ),
        (None, Some(id)) => Box::new(g.incident(id)),
        _ => return Err("invalid_request"),
    };
    let mut items = Vec::new();
    let mut next = None;
    for (id, entry) in rows
        .by_ref()
        .filter(|(id, _)| q.after.as_deref().is_none_or(|after| *id > after))
    {
        if items.len() == n {
            next = items.last().map(|item: &Value| item["id"].clone());
            break;
        }
        let mut item = json!(entry);
        item["id"] = json!(id);
        items.push(item);
    }
    Ok(json!({"items":items,"version":g.version,"next":next}))
}
