use crate::{Answer, Result, check_version, limit, mark, report, request, usage};
use akasha_cortex_graph::Graph;
#[cfg(feature = "local-search")]
use akasha_cortex_language::{Centering, Encoder, Japanese};
#[cfg(feature = "local-search")]
use akasha_cortex_recall::search::Vectors;
use akasha_cortex_recall::search::{Corpus, Index};
use akasha_cortex_store::Store;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recall {
    #[serde(default)]
    ids_only: bool,
    baseline: Option<Vec<String>>,
    query: Option<String>,
    from: Option<String>,
    version: Option<String>,
    #[serde(default)]
    exclude: Vec<String>,
    limit: Option<usize>,
}

/// Answers a stream of requests from one snapshot.
pub struct Search<'a> {
    store: &'a Store,
    graph: &'a Graph,
    docs: Corpus<'a>,
    lexical: Option<Index>,
    #[cfg(feature = "local-search")]
    semantic: Option<(Vectors, Centering)>,
    #[cfg(feature = "local-search")]
    japanese: Option<Japanese>,
    #[cfg(feature = "local-search")]
    encoder: Option<Encoder>,
}

pub fn has_model() -> Result<bool> {
    #[cfg(feature = "local-search")]
    {
        Encoder::configured(&crate::root::cache()?).map_err(|_| "model_error")
    }
    #[cfg(not(feature = "local-search"))]
    Ok(false)
}

/// The encoder is handed over because a process can open only one.
#[cfg(feature = "local-search")]
pub fn encode(encoder: &mut Option<Encoder>, docs: &Corpus) -> Result<(Vectors, Centering)> {
    if encoder.is_none() {
        let opened = Encoder::open(&crate::root::cache()?).map_err(|_| "model_error")?;
        *encoder = Some(opened);
    }
    let (vectors, calibration) = encoder
        .as_mut()
        .unwrap()
        .index(&docs.texts)
        .map_err(|_| "embedding_error")?;
    Ok((Vectors::new(vectors), calibration))
}

impl<'a> Search<'a> {
    pub fn new(store: &'a Store, graph: &'a Graph) -> Self {
        Self {
            store,
            graph,
            docs: Corpus::new(graph),
            lexical: None,
            #[cfg(feature = "local-search")]
            semantic: None,
            #[cfg(feature = "local-search")]
            japanese: None,
            #[cfg(feature = "local-search")]
            encoder: None,
        }
    }
    /// The memories in their order, and how much of the query each one holds.
    fn rank(&mut self, query: &str) -> Result<(Vec<usize>, Vec<f64>)> {
        if query.trim().is_empty() {
            return Err("empty_cue");
        }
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
        let texts = &self.docs.texts;
        let index = self
            .lexical
            .get_or_insert_with(|| Index::new(texts, analyze));
        let terms = analyze(query);
        let coverage = index.coverage(terms.clone());
        let lexical = index.rank(terms);
        #[cfg(feature = "local-search")]
        if has_model()? {
            if self.semantic.is_none() {
                self.semantic = Some(encode(&mut self.encoder, &self.docs)?);
                // Vectors of what was corrected, or of a reference that is no
                // longer named, have no use left.
                if self.store.complete() {
                    let encoder = self.encoder.as_mut().unwrap();
                    encoder
                        .keep_only(&self.docs.texts)
                        .map_err(|_| "embedding_error")?;
                }
            }
            let (vectors, calibration) = self.semantic.as_ref().unwrap();
            let encoder = self.encoder.as_mut().unwrap();
            let q = encoder
                .query(query, calibration)
                .map_err(|_| "embedding_error")?;
            let fused =
                akasha_cortex_recall::search::fuse(&lexical, &vectors.rank(&q), texts.len());
            return Ok((fused, coverage));
        }
        Ok((lexical, coverage))
    }
    pub fn run(&mut self, q: &Recall, log: &usage::Log) -> Answer<Value> {
        check_version(self.graph, q.version.as_deref())?;
        let n = limit(q.limit)?;
        let exclude: Vec<_> = q.exclude.iter().map(String::as_str).collect();
        let mut coverage = None;
        let hits = match (q.query.as_deref(), q.from.as_deref()) {
            (None, Some(id)) => akasha_cortex_recall::follow(&self.docs, id, &exclude, n)?,
            (Some(query), None) => {
                let (ranked, held) = self.rank(query)?;
                coverage = Some(held);
                self.docs.results(ranked, &exclude, n)
            }
            (None, None) => {
                return Err(request::neither(request::RECALL, ["query", "from"]));
            }
            (Some(_), Some(_)) => {
                return Err(request::conflicting(request::RECALL, ["query", "from"]));
            }
        };
        let ids: Vec<_> = hits.items.iter().map(|h| h.id).collect();
        log.note(match &q.query {
            Some(query) => json!({"query":query,"ids":ids}),
            None => json!({"from":q.from,"ids":ids}),
        });
        let mut out = if q.ids_only {
            json!({"ids":ids,"limited":hits.limited})
        } else {
            let mut out = json!(hits);
            for (i, id) in ids.iter().enumerate() {
                let item = &mut out["items"][i];
                mark(id, item);
                if let (Some(held), Some(at)) = (&coverage, self.docs.position(id)) {
                    item["coverage"] = json!(held[at]);
                }
            }
            out
        };
        out["memories"] = json!(self.docs.ids().len());
        out["version"] = json!(self.graph.version);
        report(self.store, &mut out);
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
                    .filter(|id| !ids.contains(&id.as_str()))
                    .collect::<Vec<_>>()
            );
        }
        Ok(out)
    }
}
