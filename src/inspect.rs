use crate::{Result, limit, mark, report, storage_error};
use akasha_cortex_graph::{Data, Entry, Graph, place};
use akasha_cortex_store::Store;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
};

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields, default)]
pub struct Query {
    id: Option<String>,
    ids: Option<BTreeSet<String>>,
    sources: Option<BTreeSet<String>>,
    #[serde(rename = "type")]
    kind: Option<String>,
    contains: Option<String>,
    pinned: Option<bool>,
    fields: Option<BTreeSet<String>>,
    aggregate: Option<String>,
    group_by: Option<String>,
    stream: bool,
    incident: Option<String>,
    after: Option<String>,
    version: Option<String>,
    limit: Option<usize>,
}

const FIELDS: &[&str] = &[
    "bytes", "copy_of", "created", "from", "id", "kind", "outgoing", "pinned", "record", "source",
    "sources", "text", "to", "type", "updated", "weight",
];

impl Query {
    fn selects(&self, id: &str, entry: &Entry) -> bool {
        let text = match &entry.data {
            Data::Memory { text } => Some(text),
            Data::Link { .. } => None,
        };
        self.id.as_ref().is_none_or(|wanted| wanted == id)
            && self.ids.as_ref().is_none_or(|ids| ids.contains(id))
            && self.sources.as_ref().is_none_or(|keys| entry.from(keys))
            && self.kind.as_ref().is_none_or(|k| k == kind(entry))
            && self
                .contains
                .as_ref()
                .is_none_or(|part| text.is_some_and(|text| text.contains(part)))
            && self
                .pinned
                .is_none_or(|pinned| text.is_some() && entry.pinned == pinned)
            && self.incident.as_ref().is_none_or(
                |end| matches!(&entry.data, Data::Link { from, to, .. } if from == end || to == end),
            )
            && self
                .after
                .as_ref()
                .is_none_or(|after| place(id) > place(after))
    }

    fn wants(&self, field: &str) -> bool {
        self.fields.as_ref().is_some_and(|f| f.contains(field))
    }

    fn item(&self, id: &str, entry: &Entry, outgoing: &BTreeMap<&str, usize>) -> Value {
        let mut item = json!(entry);
        item["id"] = json!(id);
        mark(id, &mut item);
        let Some(fields) = &self.fields else {
            return item;
        };
        if let Data::Memory { text } = &entry.data {
            item["bytes"] = json!(text.len());
            for (name, time) in [("created", &entry.created), ("updated", &entry.updated)] {
                if !time.is_empty() {
                    item[name] = json!(time);
                }
            }
        }
        item["outgoing"] = json!(outgoing.get(id).copied().unwrap_or(0));
        item.as_object_mut()
            .unwrap()
            .retain(|k, _| fields.contains(k));
        item
    }
}

fn kind(entry: &Entry) -> &'static str {
    match entry.data {
        Data::Memory { .. } => "memory",
        Data::Link { .. } => "link",
    }
}

/// What can accompany a selector that answers about the store in its own way.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Structure {
    #[serde(rename = "aggregate")]
    _aggregate: String,
    sources: Option<BTreeSet<String>>,
    version: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct History {
    history: String,
}

pub fn run(store: &Store, request: &Value, out: &mut impl Write) -> Result<Value> {
    if request["aggregate"] == "structure" {
        let q = Structure::deserialize(request).map_err(|_| "malformed_request")?;
        let mut graph = store.own();
        crate::check_version(&graph, q.version.as_deref())?;
        if let Some(keys) = q.sources {
            graph.restrict(&keys);
        }
        return Ok(crate::structure::measure(&graph));
    }
    if request.get("history").is_some() {
        let q = History::deserialize(request).map_err(|_| "malformed_request")?;
        return store.history(&q.history).map_err(storage_error);
    }
    let q = Query::deserialize(request).map_err(|_| "malformed_request")?;
    let n = limit(q.limit)?;
    let count = q.aggregate.is_some();
    if (q.after.is_some() && q.version.is_none())
        || q.id.is_some() && (q.ids.is_some() || q.incident.is_some())
        || q.aggregate.as_deref().is_some_and(|a| a != "count")
        || q.group_by.as_deref().is_some_and(|g| !count || g != "type")
        || count && (q.fields.is_some() || q.after.is_some() || q.limit.is_some() || q.stream)
        || q.kind
            .as_deref()
            .is_some_and(|v| !matches!(v, "memory" | "link"))
        || q.fields
            .as_ref()
            .is_some_and(|f| f.is_empty() || f.iter().any(|k| !FIELDS.contains(&k.as_str())))
    {
        return Err("malformed_request");
    }
    let graph = store.all();
    crate::check_version(&graph, q.version.as_deref())?;
    let mut found: Vec<_> = graph
        .entries
        .iter()
        .filter(|(id, entry)| q.selects(id, entry))
        .collect();
    if count {
        let mut result = json!({"version":graph.version,"count":found.len()});
        if q.group_by.is_some() {
            let mut groups = BTreeMap::<_, usize>::new();
            for (_, entry) in found {
                *groups.entry(kind(entry)).or_default() += 1;
            }
            result["groups"] = json!(groups);
        }
        report(store, &mut result);
        return Ok(result);
    }
    found.sort_by_key(|(id, _)| place(id));
    let outgoing = if q.wants("outgoing") {
        outgoing(&graph)
    } else {
        BTreeMap::new()
    };
    let mut pages = found.chunks(n).peekable();
    loop {
        let page = pages.next().unwrap_or_default();
        let items: Vec<_> = page
            .iter()
            .map(|(id, entry)| q.item(id, entry, &outgoing))
            .collect();
        let next = pages.peek().and(page.last()).map(|(id, _)| id);
        let mut answer = json!({"version":graph.version,"items":items,"next":next});
        report(store, &mut answer);
        if !q.stream || next.is_none() {
            return Ok(answer);
        }
        writeln!(out, "{answer}").map_err(|_| "output_error")?;
    }
}

fn outgoing(graph: &Graph) -> BTreeMap<&str, usize> {
    let mut degree = BTreeMap::new();
    for entry in graph.entries.values() {
        if let Data::Link {
            kind, from, weight, ..
        } = &entry.data
            && kind != "next"
            && *weight > 0.0
        {
            *degree.entry(from.as_str()).or_default() += 1;
        }
    }
    degree
}
