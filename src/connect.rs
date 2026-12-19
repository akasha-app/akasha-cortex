//! Initialize each pending origin once, after the document stream commits.
use crate::{Result, storage_error};
use akasha_cortex_graph::{Data, Entry};
use akasha_cortex_recall::search::{Corpus, Index};
use akasha_cortex_store::Store;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Copy, PartialEq)]
pub enum Method {
    Lexical,
    None,
    Defer,
}
impl Method {
    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "lexical" => Ok(Self::Lexical),
            "none" => Ok(Self::None),
            "defer" => Ok(Self::Defer),
            _ => Err("malformed_request"),
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Lexical => "lexical",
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
    let (base, edges) = if method == Method::None {
        (db.version().map_err(storage_error)?, BTreeMap::new())
    } else {
        let graph = db.load().map_err(storage_error)?;
        (graph.version, suggestions(&graph, &origins)?)
    };
    let version = db.finish(base, &origins, &edges).map_err(storage_error)?;
    Ok(
        json!({"method":method.label(),"version":version,"created":edges.len(),"processed":origins.len(),"pending":0}),
    )
}

fn suggestions(
    graph: &akasha_cortex_graph::Graph,
    origins: &[String],
) -> Result<BTreeMap<String, Entry>> {
    let corpus = Corpus::new(std::slice::from_ref(graph));
    let ids = corpus.ids();
    let index = Index::new(&corpus.texts, akasha_cortex_recall::tokens);
    let mut occupied = HashSet::new();
    for entry in graph.entries.values() {
        if let Data::Link { from, to, kind, .. } = &entry.data
            && kind != "next"
        {
            occupied.insert((from.as_str(), to.as_str()));
        }
    }
    let mut edges = BTreeMap::new();
    let rev = graph.version.checked_add(1).ok_or("version_exhausted")?;
    for from in origins {
        let Some(i) = corpus.position((0, from)) else {
            continue;
        };
        for (rank, to) in index
            .rank(akasha_cortex_recall::tokens(corpus.texts[i]))
            .into_iter()
            .filter(|&j| j != i)
            .map(|j| ids[j].1)
            .filter(|to| !occupied.contains(&(from.as_str(), *to)))
            .take(2)
            .enumerate()
        {
            let id = format!(
                "suggestion:{}",
                akasha_cortex_fragment::fingerprint(&serde_json::to_vec(&(from, to, rev)).unwrap())
            );
            let origin = &graph.entries[from];
            edges.insert(
                id,
                Entry {
                    rev,
                    source: origin.source.clone(),
                    sources: origin.sources.clone(),
                    pinned: false,
                    data: Data::Link {
                        from: from.clone(),
                        to: to.to_owned(),
                        kind: "suggested:lexical".into(),
                        weight: 1.0 / (2 + rank) as f64,
                    },
                },
            );
        }
    }
    Ok(edges)
}
