use crate::{Result, check_version, limit, storage_error};
use graph::Data;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, hash_map::RandomState},
    hash::BuildHasher,
};
use store::Store;

#[derive(Deserialize)]
#[serde(untagged)]
enum Seed {
    Id(String),
    Sample(bool),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    focus: Seed,
    sources: Option<BTreeSet<String>>,
    limit: Option<usize>,
    version: Option<i64>,
}

const MAX_BYTES: usize = 16 * 1024;
const PREVIEW: usize = 2048;

pub fn read(store: &Store, q: Query) -> Result<Value> {
    let n = limit(q.limit.or(Some(6)))?;
    if matches!(q.focus, Seed::Sample(false)) {
        return Err("invalid_request");
    }
    let mut graph = store.load().map_err(storage_error)?;
    check_version(&graph, q.version)?;
    if let Some(scope) = q.sources {
        graph
            .entries
            .retain(|_, e| e.source.as_ref().is_some_and(|s| scope.contains(s)));
    }
    let mut out = json!({"version":graph.version,"items":[],"links":[],"limited":false});
    let docs = recall::search::Corpus::new(&graph);
    let seed = match q.focus {
        Seed::Id(id) => docs.position(&id).ok_or("missing_memory")?,
        Seed::Sample(_) => {
            if docs.texts.is_empty() {
                return Ok(out);
            }
            // A new randomized hash key per invocation gives isolated memories a turn.
            RandomState::new().hash_one(graph.version) as usize % docs.texts.len()
        }
    };
    let neighbors = docs.neighborhood(seed);
    let mut remaining = MAX_BYTES - out.to_string().len() - 1;
    for (i, (id, edges)) in neighbors.into_iter().enumerate() {
        if i == n {
            out["limited"] = json!(true);
            break;
        }
        let entry = &graph.entries[id];
        let Data::Memory { text } = &entry.data else {
            unreachable!()
        };
        let end = text.floor_char_boundary(PREVIEW);
        let mut item = json!({"id":id,"rev":entry.rev,"type":"memory","text":&text[..end]});
        if let Some(source) = &entry.source {
            item["source"] = json!(source)
        }
        if end < text.len() {
            item["truncated"] = json!(true);
            out["limited"] = json!(true)
        }
        if !append(&mut out["items"], item, &mut remaining) {
            if i == 0 {
                return Err("focus_too_large");
            }
            out["limited"] = json!(true);
            break;
        }
        for edge in edges {
            let mut link = json!(graph.entries[edge]);
            link["id"] = json!(edge);
            if !append(&mut out["links"], link, &mut remaining) {
                out["limited"] = json!(true);
                break;
            }
        }
    }
    Ok(out)
}

fn append(list: &mut Value, value: Value, remaining: &mut usize) -> bool {
    let list = list.as_array_mut().unwrap();
    let bytes = value.to_string().len() + usize::from(!list.is_empty());
    if bytes > *remaining {
        return false;
    }
    *remaining -= bytes;
    list.push(value);
    true
}
