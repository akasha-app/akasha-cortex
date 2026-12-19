use crate::{
    Result, limit,
    records::{self, Records, Scope},
    storage_error,
};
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
    record: Option<String>,
}

impl Query {
    /// IDs, versions and measures mean something in one record only.
    fn scope(&self) -> Scope<'_> {
        if let Some(name) = &self.record {
            Scope::Named(name)
        } else if self.id.is_some()
            || self.ids.is_some()
            || self.incident.is_some()
            || self.history.is_some()
            || self.since.is_some()
            || self.aggregate.is_some()
        {
            Scope::Own
        } else {
            Scope::All
        }
    }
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

pub fn inspect(own: &Store, records: &Records, q: Query, out: &mut impl Write) -> Result<Value> {
    let scope = q.scope();
    let sources = records.select(own, scope)?;
    let store = sources[0].store;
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
                            | "record"
                    )
                })
        })
    {
        return Err("malformed_request");
    }
    // The record and the ID that the page before ended with.
    let after = q
        .after
        .as_deref()
        .map(|after| match records.resolve(after) {
            (None, id) => (sources[0].name, id),
            place => place,
        });
    let mut filter = Selection {
        ids: q.ids.clone().or_else(|| q.id.clone().map(|id| vec![id])),
        sources: q.sources.clone(),
        kind: q.kind.clone(),
        since: q.since,
        contains: q.contains.clone(),
        pinned: q.pinned,
        after: None,
        incident: q.incident.clone(),
        changes: q.changes,
        degree: q
            .fields
            .as_ref()
            .is_some_and(|f| f.iter().any(|k| k == "outgoing")),
    };
    let page = |version: i64, items: Vec<Value>, next: Value| {
        let mut result = json!({"version":version});
        result["items"] = Value::Array(items);
        result["next"] = next;
        records.report(scope, &mut result);
        result
    };
    let mut items = Vec::new();
    let mut last = Value::Null;
    let mut next = Value::Null;
    let mut groups = std::collections::BTreeMap::new();
    let mut total = 0usize;
    let mut written = Ok(());
    // Every page carries the version of the first record, also when an earlier
    // page already went past it.
    let mut first = None;
    for source in &sources {
        filter.after = match after {
            // Records are read in the order of their names, the own one first.
            Some((name, _)) if source.name < name => {
                if first.is_none() {
                    let version = source.store.version().map_err(storage_error)?;
                    if q.version.is_some_and(|expected| expected != version) {
                        return Err("stale_version");
                    }
                    first = Some(version);
                }
                continue;
            }
            Some((name, id)) if source.name == name => Some(id.to_owned()),
            _ => None,
        };
        let expected = q.version.filter(|_| first.is_none());
        let mut more = true;
        let version = source
            .store
            .scan(&filter, expected, |version, mut item| {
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
                        more = false;
                        return Ok(false);
                    }
                    let version = first.unwrap_or(version);
                    let page = page(version, std::mem::take(&mut items), last.take());
                    if writeln!(out, "{page}").is_err() {
                        written = Err("output_error");
                        more = false;
                        return Ok(false);
                    }
                }
                last = match (source.name, item["id"].as_str()) {
                    (Some(name), Some(id)) => json!(records::cite(name, id)),
                    _ => item["id"].clone(),
                };
                item = project(item, &q.fields);
                records::mark(source.name, &mut item);
                items.push(item);
                Ok(true)
            })
            .map_err(storage_error)?;
        first.get_or_insert(version);
        if !more {
            break;
        }
    }
    written?;
    let version = first.unwrap_or_default();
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

        assert_eq!(
            inspect(&store, &Records::default(), query, &mut Closed),
            Err("output_error")
        );
    }
}
