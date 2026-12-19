use crate::{
    Result, check_version, limit,
    records::{Records, Scope, View},
};
#[cfg(feature = "local-search")]
use akasha_cortex_language::{Centering, Encoder, Japanese};
#[cfg(feature = "local-search")]
use akasha_cortex_recall::search::Vectors;
use akasha_cortex_recall::search::{Corpus, Index};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recall {
    #[serde(default)]
    ids_only: bool,
    baseline: Option<Vec<String>>,
    cue: Option<String>,
    from: Option<String>,
    record: Option<String>,
    version: Option<i64>,
    #[serde(default)]
    exclude: Vec<String>,
    limit: Option<usize>,
}

impl Recall {
    pub fn scope(&self) -> Scope<'_> {
        self.record.as_deref().map_or(Scope::All, Scope::Named)
    }
}

/// The memories of one scope and the indexes over them.
struct Indexed<'a> {
    docs: Corpus<'a>,
    lexical: Option<Index>,
    #[cfg(feature = "local-search")]
    semantic: Option<(Vectors, Centering)>,
}

/// Answers a stream of requests from one snapshot of each scope.
pub struct Search<'a> {
    records: &'a Records,
    views: &'a BTreeMap<Scope<'a>, Result<View>>,
    indexed: BTreeMap<Scope<'a>, Indexed<'a>>,
    #[cfg(feature = "local-search")]
    japanese: Option<Japanese>,
    #[cfg(feature = "local-search")]
    encoder: Option<Encoder>,
}

pub fn has_model() -> Result<bool> {
    #[cfg(feature = "local-search")]
    {
        Encoder::configured(&crate::root::directory()?).map_err(|_| "model_error")
    }
    #[cfg(not(feature = "local-search"))]
    Ok(false)
}

/// The encoder is handed over because a process can open only one.
#[cfg(feature = "local-search")]
pub fn encode(
    encoder: &mut Option<Encoder>,
    view: &View,
    docs: &Corpus,
) -> Result<(Vectors, Centering)> {
    if encoder.is_none() {
        let opened = Encoder::open(&crate::root::directory()?).map_err(|_| "model_error")?;
        *encoder = Some(opened);
    }
    let parts: Vec<_> = view
        .directories
        .iter()
        .enumerate()
        .map(|(i, dir)| (dir.as_path(), docs.texts_of(i)))
        .collect();
    let (vectors, calibration) = encoder
        .as_mut()
        .unwrap()
        .index(&parts)
        .map_err(|_| "embedding_error")?;
    Ok((Vectors::new(vectors), calibration))
}

impl<'a> Search<'a> {
    pub fn new(records: &'a Records, views: &'a BTreeMap<Scope<'a>, Result<View>>) -> Self {
        Self {
            records,
            views,
            indexed: BTreeMap::new(),
            #[cfg(feature = "local-search")]
            japanese: None,
            #[cfg(feature = "local-search")]
            encoder: None,
        }
    }
    fn rank(&mut self, scope: Scope<'a>, cue: &str) -> Result<Vec<usize>> {
        if cue.trim().is_empty() {
            return Err("empty_cue");
        }
        let at = self.indexed.get_mut(&scope).unwrap();
        #[cfg(feature = "local-search")]
        if self.japanese.is_none() && std::env::var_os("CORTEX_IPADIC").is_some() {
            self.japanese = Some(Japanese::open().map_err(|_| "dictionary_error")?);
        }
        let analyze = |text: &str| {
            #[cfg(feature = "local-search")]
            if let Some(ja) = &self.japanese {
                return ja.terms(text);
            }
            akasha_cortex_recall::tokens(text)
        };
        let texts = &at.docs.texts;
        let lexical = at
            .lexical
            .get_or_insert_with(|| Index::new(texts, analyze))
            .rank(analyze(cue));
        #[cfg(feature = "local-search")]
        if has_model()? {
            if at.semantic.is_none() {
                let view = self.views[&scope].as_ref().map_err(|&code| code)?;
                at.semantic = Some(encode(&mut self.encoder, view, &at.docs)?);
            }
            let (vectors, calibration) = at.semantic.as_ref().unwrap();
            let encoder = self.encoder.as_mut().unwrap();
            let q = encoder
                .query(cue, calibration)
                .map_err(|_| "embedding_error")?;
            return Ok(akasha_cortex_recall::search::fuse(
                &lexical,
                &vectors.rank(&q),
                texts.len(),
            ));
        }
        Ok(lexical)
    }
    pub fn run(&mut self, q: &'a Recall) -> Result<Value> {
        let scope = q.scope();
        let view = self.views[&scope].as_ref().map_err(|&code| code)?;
        self.indexed.entry(scope).or_insert_with(|| Indexed {
            docs: Corpus::new(&view.graphs),
            lexical: None,
            #[cfg(feature = "local-search")]
            semantic: None,
        });
        let graph = &view.graphs[0];
        check_version(graph, q.version)?;
        let n = limit(q.limit)?;
        let exclude: Vec<_> = q.exclude.iter().map(|id| view.key(id)).collect();
        let hits = match (q.cue.as_deref(), q.from.as_deref()) {
            (None, Some(id)) => {
                let exclude: Vec<_> = exclude
                    .iter()
                    .filter(|(graph, _)| *graph == 0)
                    .map(|&(_, id)| id)
                    .collect();
                akasha_cortex_recall::follow(graph, id, &exclude, n)?
            }
            (Some(cue), None) => {
                let ranked = self.rank(scope, cue)?;
                self.indexed[&scope].docs.results(ranked, &exclude, n)
            }
            _ => return Err("malformed_request"),
        };
        let ids: Vec<_> = hits
            .items
            .iter()
            .map(|h| view.cite((h.graph, h.id)))
            .collect();
        let mut out = if q.ids_only {
            json!({"ids":ids,"limited":hits.limited})
        } else {
            let mut out = json!(hits);
            for (i, hit) in hits.items.iter().enumerate() {
                view.mark(hit.graph, &mut out["items"][i]);
            }
            out
        };
        out["version"] = json!(graph.version);
        if q.cue.is_some() {
            self.records.report(scope, &mut out);
        }
        if let Some(old) = &q.baseline {
            let mut moved = vec![];
            let mut added = vec![];
            for (i, id) in ids.iter().enumerate() {
                match old.iter().position(|s| s == id) {
                    None => added.push(id),
                    Some(j) if j != i => moved.push(json!({"id":id,"from":j+1,"to":i+1})),
                    _ => {}
                }
            }
            out["moved"] = json!(moved);
            out["added"] = json!(added);
            out["removed"] = json!(
                old.iter()
                    .filter(|id| !ids.contains(id))
                    .collect::<Vec<_>>()
            );
        }
        Ok(out)
    }
}
