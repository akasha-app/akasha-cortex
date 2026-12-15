//! Initialize each pending origin once, after the document stream commits.
use crate::{Result, storage_error};
use graph::{Data, Entry};
use recall::search::{Corpus, Index};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet, hash_map::RandomState};
use std::hash::BuildHasher;
use store::Store;

#[derive(Clone, Copy, PartialEq)]
pub enum Method {
    Lexical,
    Hybrid,
    Random(Option<u64>),
    None,
    Defer,
}
impl Method {
    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "lexical" => Ok(Self::Lexical),
            "random" => Ok(Self::Random(None)),
            "none" => Ok(Self::None),
            "defer" => Ok(Self::Defer),
            "hybrid" if cfg!(feature = "local-search") => Ok(Self::Hybrid),
            "hybrid" => Err("local_search_disabled"),
            _ => Err("invalid_request"),
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Lexical => "lexical",
            Self::Hybrid => "hybrid",
            Self::Random(_) => "random",
            Self::None => "none",
            Self::Defer => "defer",
        }
    }
}

pub fn run(db: &mut Store, method: Method) -> Result<Value> {
    let origins = db.pending().map_err(storage_error)?;
    if origins.is_empty() || method == Method::Defer {
        return Ok(
            json!({"method":method.label(),"pending":origins.len(),"created":0,"version":db.version().map_err(storage_error)?}),
        );
    }
    let graph = db.load().map_err(storage_error)?;
    let corpus = Corpus::new(&graph);
    let ids = corpus.ids();
    let index = matches!(method, Method::Lexical | Method::Hybrid)
        .then(|| Index::new(&corpus.texts, recall::tokens));
    #[cfg(not(feature = "local-search"))]
    let vectors: Option<recall::search::Vectors> = None;
    #[cfg(feature = "local-search")]
    let vectors = if method == Method::Hybrid {
        let path = crate::root::database()?;
        let mut encoder =
            language::Encoder::open(path.parent().unwrap()).map_err(|_| "model_error")?;
        Some(recall::search::Vectors::new(
            encoder
                .passages(&corpus.texts)
                .map_err(|_| "embedding_error")?,
        ))
    } else {
        None
    };
    let mut occupied = HashSet::new();
    for entry in graph.entries.values() {
        if let Data::Link { from, to, kind, .. } = &entry.data
            && kind != "next"
        {
            occupied.insert((from.as_str(), to.as_str()));
        }
    }
    let mut edges = BTreeMap::new();
    let rng = RandomState::new();
    let rev = graph.version.checked_add(1).ok_or("version_exhausted")?;
    for from in &origins {
        let Some(i) = corpus.position(from) else {
            continue;
        };
        let mut candidates = if let Some(idx) = &index {
            idx.rank(recall::tokens(corpus.texts[i]))
        } else if let Method::Random(seed) = method {
            let mut v: Vec<_> = (0..ids.len()).collect();
            for j in 0..v.len() {
                let draw = match seed {
                    None => rng.hash_one((i, j)),
                    Some(key) => {
                        let digest = fragment::fingerprint(format!("{key}:{i}:{j}").as_bytes());
                        u64::from_str_radix(&digest[..16], 16).unwrap()
                    }
                };
                let k = j + (draw % (v.len() - j) as u64) as usize;
                v.swap(j, k);
            }
            v
        } else {
            continue;
        };
        if let Some(v) = &vectors {
            let dense = v.rank(v.get(i));
            candidates = recall::search::fuse(&candidates, &dense, ids.len());
        }
        for (rank, to) in candidates
            .into_iter()
            .filter(|&j| j != i)
            .map(|j| ids[j])
            .filter(|to| !occupied.contains(&(from.as_str(), *to)))
            .take(2)
            .enumerate()
        {
            let id = format!(
                "suggestion:{}",
                fragment::fingerprint(&serde_json::to_vec(&(from, to, rev)).unwrap())
            );
            let origin = &graph.entries[from];
            edges.insert(
                id,
                Entry {
                    rev,
                    source: origin.source.clone(),
                    sources: origin.sources.clone(),
                    data: Data::Link {
                        from: from.clone(),
                        to: to.to_owned(),
                        kind: format!("suggested:{}", method.label()),
                        weight: 1.0 / (2 + rank) as f64,
                    },
                },
            );
        }
    }
    let version = db
        .finish(graph.version, &origins, &edges)
        .map_err(storage_error)?;
    Ok(
        json!({"method":method.label(),"version":version,"created":edges.len(),"processed":origins.len(),"pending":0}),
    )
}
