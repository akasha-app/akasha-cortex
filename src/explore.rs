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
    no_random: bool,
    dense: bool,
    batch: bool,
    offset: Option<usize>,
    seed: Option<u64>,
    sources: Option<BTreeSet<String>>,
    limit: Option<usize>,
    version: Option<i64>,
}

fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Query> {
    let mut q = Query::default();
    let mut file = None;
    while let Some(flag) = args.next() {
        if flag == "--batch" && !q.batch {
            q.batch = true;
            continue;
        }
        if flag == "--dense" && !q.dense {
            q.dense = true;
            continue;
        }
        if flag == "--no-random" && !q.no_random {
            q.no_random = true;
            continue;
        }
        let value = args.next().ok_or("invalid_request")?;
        let string = || {
            value
                .to_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or("invalid_request")
        };
        match flag.to_str() {
            Some("--offset") if q.offset.is_none() => {
                q.offset = Some(string()?.parse().map_err(|_| "invalid_request")?)
            }
            Some("--seed") if q.seed.is_none() => {
                q.seed = Some(string()?.parse().map_err(|_| "invalid_request")?)
            }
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
    if (q.batch && q.from.is_some()) || (q.offset.is_some() && (!q.batch || q.seed.is_none())) {
        return Err("invalid_request");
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

fn starts(size: usize, seed: u64, offset: usize) -> Vec<usize> {
    if offset >= size {
        return vec![];
    }
    let mut used = BTreeSet::new();
    (0..u64::MAX)
        .map(|i| {
            let hash = fragment::fingerprint(format!("{}:start", seed.wrapping_add(i)).as_bytes());
            (u64::from_str_radix(&hash[..16], 16).unwrap() % size as u64) as usize
        })
        .filter(|&i| used.insert(i))
        .skip(offset)
        .take(10.min(size - offset))
        .collect()
}

pub fn read(args: impl Iterator<Item = OsString>) -> Result<Value> {
    let q = parse(args)?;
    let n = limit(q.limit.or(Some(6)))?;
    let store = Store::open(&crate::root::database()?).map_err(storage_error)?;
    let mut graph = store.load().map_err(storage_error)?;
    check_version(&graph, q.version)?;
    if let Some(scope) = q.sources {
        graph.restrict(&scope);
    }
    let mut out = json!({"version":graph.version,"items":[],"links":[],"limited":false});
    let docs = recall::search::Corpus::new(&graph);
    let state = RandomState::new();
    let draw = |label: &str| match q.seed {
        None => state.hash_one(label),
        Some(seed) => {
            let hash = fragment::fingerprint(format!("{seed}:{label}").as_bytes());
            u64::from_str_radix(&hash[..16], 16).unwrap()
        }
    };
    let seeds = if q.batch {
        starts(
            docs.texts.len(),
            q.seed.unwrap_or_else(|| draw("batch")),
            q.offset.unwrap_or_default(),
        )
    } else {
        vec![match q.from {
            Some(id) => docs.position(&id).ok_or("missing_memory")?,
            None => {
                if docs.texts.is_empty() {
                    return Ok(out);
                }
                (draw("start") % docs.texts.len() as u64) as usize
            }
        }]
    };
    if seeds.is_empty() {
        return Ok(out);
    }
    let mut groups: Vec<_> = if q.dense {
        #[cfg(not(feature = "local-search"))]
        return Err("local_search_disabled");
        #[cfg(feature = "local-search")]
        {
            let mut encoder = language::Encoder::open(crate::root::database()?.parent().unwrap())
                .map_err(|_| "model_error")?;
            let vectors = recall::search::Vectors::new(
                encoder.index(&docs.texts).map_err(|_| "embedding_error")?,
            );
            seeds
                .iter()
                .map(|&seed| docs.ranked_neighborhood(seed, vectors.rank(vectors.get(seed))))
                .collect()
        }
    } else {
        let index = recall::search::Index::new(&docs.texts, recall::tokens);
        seeds
            .iter()
            .map(|&seed| {
                docs.ranked_neighborhood(seed, index.rank(recall::tokens(docs.texts[seed])))
            })
            .collect()
    };
    let mut neighbors = if q.batch {
        let mut seen = BTreeSet::new();
        let mut merged = vec![];
        for i in 0..n {
            for group in &groups {
                if let Some(&(id, _)) = group.get(i)
                    && seen.insert(id)
                {
                    merged.push((id, vec![]));
                }
            }
        }
        if groups.iter().any(|g| g.len() > n) {
            out["limited"] = json!(true);
        }
        merged
    } else {
        groups.pop().unwrap()
    };
    let mut random = None;
    if !q.batch && n > 1 && !q.no_random {
        let seen: BTreeSet<_> = neighbors.iter().take(n).map(|(id, _)| *id).collect();
        let linked: BTreeSet<_> = neighbors
            .iter()
            .filter(|(_, links)| !links.is_empty())
            .map(|(id, _)| *id)
            .collect();
        random = docs
            .ids()
            .iter()
            .copied()
            .filter(|id| !seen.contains(id) && !linked.contains(id))
            .min_by_key(|id| draw(&format!("neighbor:{id}")));
        if let Some(id) = random {
            if neighbors.len() < n {
                neighbors.push((id, vec![]))
            } else if let Some(j) = (1..n).filter(|&j| neighbors[j].1.is_empty()).skip(1).last() {
                neighbors[j] = (id, vec![]);
                out["limited"] = json!(true);
            } else {
                random = None
            }
        }
    }
    let mut visible = BTreeSet::new();
    let budget = if q.batch { 10 * MAX_BYTES } else { MAX_BYTES };
    let mut remaining = budget - out.to_string().len() - 1;
    for (i, (id, edges)) in neighbors.into_iter().enumerate() {
        if !q.batch && i == n {
            out["limited"] = json!(true);
            break;
        }
        let entry = &graph.entries[id];
        let Data::Memory { text } = &entry.data else {
            unreachable!()
        };
        let end = text.floor_char_boundary(PREVIEW);
        let mut item = json!({"id":id,"rev":entry.rev,"type":"memory","text":&text[..end]});
        if random == Some(id) {
            item["discovery"] = json!("random");
        }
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
        if q.batch {
            visible.insert(id);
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
    if q.batch {
        for (id, entry) in &graph.entries {
            if let Data::Link { from, to, .. } = &entry.data
                && visible.contains(from.as_str())
                && visible.contains(to.as_str())
            {
                let mut link = json!(entry);
                link["id"] = json!(id);
                if !append(&mut out["links"], link, &mut remaining) {
                    out["limited"] = json!(true);
                    break;
                }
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
