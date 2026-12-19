use crate::{Result, limit, storage_error};
use akasha_cortex_store::{Selection, Store};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::Write;

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields, default)]
pub struct Query {
    id: Option<String>,
    ids: Option<Vec<String>>,
    sources: Option<Vec<String>>,
    #[serde(rename = "type")]
    kind: Option<String>,
    since: Option<i64>,
    contains: Option<String>,
    pinned: Option<bool>,
    changes: bool,
    fields: Option<Vec<String>>,
    aggregate: Option<String>,
    group_by: Option<String>,
    stream: bool,
    incident: Option<String>,
    history: Option<String>,
    after: Option<String>,
    after_rev: Option<i64>,
    version: Option<i64>,
    limit: Option<usize>,
}

fn project(mut item: Value, fields: &Option<Vec<String>>) -> Value {
    if let Some(fields) = fields {
        if let Some(text) = item["text"].as_str() {
            item["bytes"] = json!(text.len());
        }
        item.as_object_mut()
            .unwrap()
            .retain(|k, _| fields.contains(k));
    }
    item
}

pub fn inspect(store: &Store, q: Query, out: &mut impl Write) -> Result<Value> {
    if q.aggregate.as_deref() == Some("structure") {
        if q.id.is_some()
            || q.ids.is_some()
            || q.kind.is_some()
            || q.since.is_some()
            || q.contains.is_some()
            || q.pinned.is_some()
            || q.changes
            || q.fields.is_some()
            || q.group_by.is_some()
            || q.stream
            || q.incident.is_some()
            || q.history.is_some()
            || q.after.is_some()
            || q.after_rev.is_some()
            || q.limit.is_some()
        {
            return Err("malformed_request");
        }
        let mut graph = store.load().map_err(storage_error)?;
        crate::check_version(&graph, q.version)?;
        if let Some(keys) = q.sources {
            graph.restrict(&keys.into_iter().collect());
        }
        return Ok(crate::structure::measure(&graph));
    }
    let n = limit(q.limit)?;
    if let Some(id) = q.history {
        if q.id.is_some()
            || q.ids.is_some()
            || q.sources.is_some()
            || q.incident.is_some()
            || q.after.is_some()
            || q.version.is_some()
            || q.since.is_some()
            || q.contains.is_some()
            || q.pinned.is_some()
            || q.kind.is_some()
            || q.fields.is_some()
            || q.aggregate.is_some()
            || q.group_by.is_some()
            || q.stream
            || q.changes
        {
            return Err("malformed_request");
        }
        let mut rows = store
            .history(&id, q.after_rev.unwrap_or(0), (n + 1) as u32)
            .map_err(storage_error)?;
        let next = (rows.len() > n).then(|| rows[n - 1].0);
        rows.truncate(n);
        let items: Vec<_> = rows
            .into_iter()
            .map(|(rev, entry)| json!({"rev":rev,"entry":entry}))
            .collect();
        return Ok(json!({"items":items,"next_rev":next}));
    }
    let count = q.aggregate.is_some();
    if q.after_rev.is_some()
        || (q.after.is_some() && q.version.is_none())
        || q.id.is_some() && (q.ids.is_some() || q.incident.is_some())
        || q.aggregate.as_deref().is_some_and(|a| a != "count")
        || q.group_by.as_deref().is_some_and(|g| !count || g != "type")
        || count && (q.fields.is_some() || q.after.is_some() || q.limit.is_some() || q.stream)
        || q.changes && q.since.is_none()
        || q.kind
            .as_deref()
            .is_some_and(|v| !matches!(v, "memory" | "link" | "retired"))
        || q.fields.as_ref().is_some_and(|f| {
            f.is_empty()
                || f.iter().any(|k| {
                    !matches!(
                        k.as_str(),
                        "id" | "type"
                            | "source"
                            | "sources"
                            | "rev"
                            | "bytes"
                            | "text"
                            | "from"
                            | "to"
                            | "weight"
                            | "kind"
                            | "outgoing"
                            | "pinned"
                    )
                })
        })
    {
        return Err("malformed_request");
    }
    let filter = Selection {
        ids: q.ids.or_else(|| q.id.map(|id| vec![id])),
        sources: q.sources,
        kind: q.kind,
        since: q.since,
        contains: q.contains,
        pinned: q.pinned,
        after: q.after,
        incident: q.incident,
        changes: q.changes,
        degree: q
            .fields
            .as_ref()
            .is_some_and(|f| f.iter().any(|k| k == "outgoing")),
    };
    fn page(version: i64, items: Vec<Value>, next: Value) -> Value {
        let mut result = json!({"version":version});
        result["items"] = Value::Array(items);
        result["next"] = next;
        result
    }
    let mut items = Vec::new();
    let mut last = Value::Null;
    let mut next = Value::Null;
    let mut groups = std::collections::BTreeMap::new();
    let mut total = 0usize;
    let mut written = Ok(());
    let version = store
        .scan(&filter, q.version, |version, item| {
            if count {
                total += 1;
                *groups
                    .entry(item["type"].as_str().unwrap_or("unknown").to_owned())
                    .or_insert(0usize) += 1;
                return Ok(true);
            }
            if items.len() == n {
                if !q.stream {
                    next = last.take();
                    return Ok(false);
                }
                let page = page(version, std::mem::take(&mut items), last.take());
                if writeln!(out, "{page}").is_err() {
                    written = Err("output_error");
                    return Ok(false);
                }
            }
            last = item["id"].clone();
            items.push(project(item, &q.fields));
            Ok(true)
        })
        .map_err(storage_error)?;
    written?;
    if count {
        let mut result = json!({"version":version,"count":total});
        if q.group_by.is_some() {
            result["groups"] = json!(groups);
        }
        return Ok(result);
    }
    Ok(page(version, items, next))
}

#[cfg(test)]
mod tests {
    use super::*;
    use akasha_cortex_graph::{Data, Entry, Graph};
    use std::{io, path::Path};

    struct Closed;

    impl Write for Closed {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_page_that_cannot_be_written_is_not_a_failure_of_the_store() {
        let mut store = Store::open(Path::new(":memory:")).unwrap();
        let mut batch = Graph::default();
        for id in ["a", "b"] {
            batch.entries.insert(
                id.into(),
                Entry {
                    rev: 1,
                    source: None,
                    sources: vec![],
                    pinned: false,
                    data: Data::Memory { text: id.into() },
                },
            );
        }
        store.append("key", "digest", &batch).unwrap();
        let query = serde_json::from_value(json!({"stream":true,"limit":1})).unwrap();

        assert_eq!(inspect(&store, query, &mut Closed), Err("output_error"));
    }
}
