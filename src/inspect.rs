use crate::request::{self, HISTORY, INSPECT, Key, STRUCTURE, USAGE};
use crate::{Answer, limit, mark, report, storage_error, usage};
use akasha_cortex_graph::{Data, Entry, Graph, place};
use akasha_cortex_store::Store;
use serde::{Deserialize, de::DeserializeOwned};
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
pub struct History {
    history: String,
}

fn read<T: DeserializeOwned>(keys: &[Key], request: &Value) -> Answer<T> {
    request::check(keys, request.as_object().unwrap())?;
    T::deserialize(request)
        .map_err(|_| request::malformed("the request does not have the expected form", keys))
}

/// Refuse what each key alone would allow.
fn combine(q: &Query) -> Answer<()> {
    let conflicting = |a, b| Err(request::conflicting(INSPECT, [a, b]));
    if q.id.is_some() && q.ids.is_some() {
        return conflicting("id", "ids");
    }
    if q.id.is_some() && q.incident.is_some() {
        return conflicting("id", "incident");
    }
    if q.after.is_some() && q.version.is_none() {
        return Err(request::missing(INSPECT, "version"));
    }
    if q.aggregate.is_none() {
        return match q.group_by {
            Some(_) => Err(request::missing(INSPECT, "aggregate")),
            None => Ok(()),
        };
    }
    for (given, name) in [
        (q.fields.is_some(), "fields"),
        (q.after.is_some(), "after"),
        (q.limit.is_some(), "limit"),
        (q.stream, "stream"),
    ] {
        if given {
            return conflicting("aggregate", name);
        }
    }
    Ok(())
}

pub fn run(store: &Store, request: &Value, out: &mut impl Write) -> Answer<Value> {
    if request["aggregate"] == "structure" {
        let q: Structure = read(STRUCTURE, request)?;
        let mut graph = store.own();
        crate::check_version(&graph, q.version.as_deref())?;
        if let Some(keys) = q.sources {
            graph.restrict(&keys);
        }
        return Ok(crate::structure::measure(&graph));
    }
    if request["aggregate"] == "usage" {
        request::check(USAGE, request.as_object().unwrap())?;
        return Ok(usage::measure()?);
    }
    if request.get("history").is_some() {
        let q: History = read(HISTORY, request)?;
        return Ok(store.history(&q.history).map_err(storage_error)?);
    }
    let q: Query = read(INSPECT, request)?;
    combine(&q)?;
    let n = limit(q.limit)?;
    let count = q.aggregate.is_some();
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
