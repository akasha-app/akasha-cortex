use crate::{Result, check_version, limit, report};
use akasha_cortex_graph::{Data, fingerprint};
use akasha_cortex_store::Access;
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, hash_map::RandomState},
    hash::BuildHasher,
};
use std::{ffi::OsString, io::Read};

#[derive(Default)]
struct Query {
    from: Option<String>,
    batch: bool,
    offset: Option<usize>,
    seed: Option<u64>,
    sources: Option<BTreeSet<String>>,
    limit: Option<usize>,
    version: Option<String>,
}

fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Query> {
    let mut q = Query::default();
    let mut file = None;
    while let Some(flag) = args.next() {
        if flag == "--batch" && !q.batch {
            q.batch = true;
            continue;
        }
        let value = args.next().ok_or("malformed_request")?;
        let string = || {
            value
                .to_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or("malformed_request")
        };
        match flag.to_str() {
            Some("--offset") if q.offset.is_none() => {
                q.offset = Some(string()?.parse().map_err(|_| "malformed_request")?)
            }
            Some("--seed") if q.seed.is_none() => {
                q.seed = Some(string()?.parse().map_err(|_| "malformed_request")?)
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
            Some("--version") if q.version.is_none() => q.version = Some(string()?.to_owned()),
            _ => return Err("malformed_request"),
        }
    }
    if (q.batch && q.from.is_some()) || (q.offset.is_some() && (!q.batch || q.seed.is_none())) {
        return Err("malformed_request");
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
        q.sources = Some(serde_json::from_slice(&bytes).map_err(|_| "malformed_request")?);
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
            let hash = fingerprint(format!("{}:start", seed.wrapping_add(i)).as_bytes());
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
    let store = crate::root::open(Access::Read)?;
    // What comes from a reference cannot be reorganized, so it is not shown.
    let mut graph = store.own();
    check_version(&graph, q.version.as_deref())?;
    if let Some(keys) = q.sources {
        graph.restrict(&keys);
    }
    let mut out = json!({"version":graph.version,"items":[],"links":[],"limited":false});
    report(&store, &mut out);
    let docs = akasha_cortex_recall::search::Corpus::new(&graph);
    let state = RandomState::new();
    let draw = |label: &str| match q.seed {
        None => state.hash_one(label),
        Some(seed) => {
            let hash = fingerprint(format!("{seed}:{label}").as_bytes());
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
    let cap = n + 1;
    let mut groups: Vec<_> = if crate::search::has_model()? {
        #[cfg(not(feature = "local-search"))]
        return Err("local_search_disabled");
        #[cfg(feature = "local-search")]
        {
            let (vectors, _) = crate::search::encode(&mut None, &docs)?;
            seeds
                .iter()
                .map(|&seed| docs.ranked_neighborhood(seed, vectors.rank(vectors.get(seed)), cap))
                .collect()
        }
    } else {
        let index =
            akasha_cortex_recall::search::Index::new(&docs.texts, akasha_cortex_recall::tokens);
        seeds
            .iter()
            .map(|&seed| {
                docs.ranked_neighborhood(
                    seed,
                    index.rank(akasha_cortex_recall::tokens(docs.texts[seed])),
                    cap,
                )
            })
            .collect()
    };
    let neighbors = if q.batch {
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
    let mut visible = BTreeSet::new();
    let budget = if q.batch { 10 * MAX_BYTES } else { MAX_BYTES };
    let mut remaining = budget.saturating_sub(out.to_string().len() + 1);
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
        let mut item = json!({"id":id,"type":"memory","text":&text[..end]});
        if let Some(source) = &entry.source {
            item["source"] = json!(source)
        }
        if !entry.sources.is_empty() {
            item["sources"] = json!(entry.sources)
        }
        if entry.pinned {
            item["pinned"] = json!(true)
        }
        if let Some(original) = &entry.copy_of {
            item["copy_of"] = json!(original)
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
