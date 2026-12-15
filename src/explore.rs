use crate::{Result, check_version, limit, storage_error};
use graph::Data;
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, hash_map::RandomState},
    hash::BuildHasher,
};
use std::{ffi::OsString, io::Read};
use store::Store;

#[derive(Default)]
struct Query {
    from: Option<String>,
    sources: Option<BTreeSet<String>>,
    limit: Option<usize>,
    version: Option<i64>,
}

fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Query> {
    let mut q = Query::default();
    let mut file = None;
    while let Some(flag) = args.next() {
        let value = args.next().ok_or("invalid_request")?;
        let string = || {
            value
                .to_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or("invalid_request")
        };
        match flag.to_str() {
            Some("--from") if q.from.is_none() => q.from = Some(string()?.to_owned()),
            Some("--source") if file.is_none() => {
                q.sources
                    .get_or_insert_with(BTreeSet::new)
                    .insert(string()?.to_owned());
            }
            Some("--sources-from") if q.sources.is_none() && file.is_none() => file = Some(value),
            Some("--limit") if q.limit.is_none() => {
                q.limit = Some(string()?.parse().map_err(|_| "invalid_limit")?)
            }
            Some("--version") if q.version.is_none() => {
                q.version = Some(string()?.parse().map_err(|_| "invalid_request")?)
            }
            _ => return Err("invalid_request"),
        }
    }
    if let Some(path) = file {
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|_| "input_error")?
            .take(1_048_577)
            .read_to_end(&mut bytes)
            .map_err(|_| "input_error")?;
        if bytes.len() > 1_048_576 {
            return Err("input_too_large");
        }
        q.sources = Some(serde_json::from_slice(&bytes).map_err(|_| "invalid_request")?);
    }
    Ok(q)
}

const MAX_BYTES: usize = 16 * 1024;
const PREVIEW: usize = 2048;

pub fn read(args: impl Iterator<Item = OsString>) -> Result<Value> {
    let q = parse(args)?;
    let n = limit(q.limit.or(Some(6)))?;
    let store = Store::open(&crate::root::database()?).map_err(storage_error)?;
    let mut graph = store.load().map_err(storage_error)?;
    check_version(&graph, q.version)?;
    if let Some(scope) = q.sources {
        graph.entries.retain(|_, e| {
            e.source.as_ref().is_some_and(|s| scope.contains(s))
                || e.sources.iter().any(|s| scope.contains(s))
        });
    }
    let mut out = json!({"version":graph.version,"items":[],"links":[],"limited":false});
    let docs = recall::search::Corpus::new(&graph);
    let seed = match q.from {
        Some(id) => docs.position(&id).ok_or("missing_memory")?,
        None => {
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
        if !entry.sources.is_empty() {
            item["sources"] = json!(entry.sources)
        }
        if end < text.len() {
            item["truncated"] = json!(true);
            out["limited"] = json!(true)
        }
        if !append(&mut out["items"], item, &mut remaining) {
            if i == 0 {
                return Err("seed_too_large");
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
