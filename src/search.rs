use crate::{Result, check_version, limit};
use akasha_cortex_graph::Graph;
#[cfg(feature = "local-search")]
use akasha_cortex_language::{Encoder, Japanese};
#[cfg(feature = "local-search")]
use akasha_cortex_recall::search::Vectors;
use akasha_cortex_recall::search::{Corpus, Index};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recall {
    #[serde(default)]
    ids_only: bool,
    baseline: Option<Vec<String>>,
    cue: Option<String>,
    from: Option<String>,
    version: Option<i64>,
    #[serde(default)]
    exclude: Vec<String>,
    limit: Option<usize>,
}

pub struct Search<'a> {
    docs: Corpus<'a>,
    lexical: Option<Index>,
    #[cfg(feature = "local-search")]
    japanese: Option<Japanese>,
    #[cfg(feature = "local-search")]
    semantic: Option<(Encoder, Vectors)>,
}

pub fn has_model() -> Result<bool> {
    #[cfg(feature = "local-search")]
    {
        Encoder::configured(crate::root::database()?.parent().unwrap()).map_err(|_| "model_error")
    }
    #[cfg(not(feature = "local-search"))]
    Ok(false)
}

#[cfg(feature = "local-search")]
pub fn encode(texts: &[&str]) -> Result<(Encoder, Vectors)> {
    let mut encoder =
        Encoder::open(crate::root::database()?.parent().unwrap()).map_err(|_| "model_error")?;
    let vectors = encoder.index(texts).map_err(|_| "embedding_error")?;
    Ok((encoder, Vectors::new(vectors)))
}

impl<'a> Search<'a> {
    pub fn new(graph: &'a Graph) -> Self {
        Self {
            docs: Corpus::new(graph),
            lexical: None,
            #[cfg(feature = "local-search")]
            japanese: None,
            #[cfg(feature = "local-search")]
            semantic: None,
        }
    }
    fn rank(&mut self, cue: &str) -> Result<Vec<usize>> {
        if cue.trim().is_empty() {
            return Err("empty_cue");
        }
        #[cfg(feature = "local-search")]
        if self.lexical.is_none() && std::env::var_os("CORTEX_IPADIC").is_some() {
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
        let lexical = self
            .lexical
            .get_or_insert_with(|| Index::new(texts, analyze))
            .rank(analyze(cue));
        #[cfg(feature = "local-search")]
        if has_model()? {
            if self.semantic.is_none() {
                self.semantic = Some(encode(texts)?);
            }
            let (enc, idx) = self.semantic.as_mut().unwrap();
            let q = enc.query(cue).map_err(|_| "embedding_error")?;
            return Ok(akasha_cortex_recall::search::fuse(
                &lexical,
                &idx.rank(&q),
                texts.len(),
            ));
        }
        Ok(lexical)
    }
    pub fn run(&mut self, q: Recall) -> Result<Value> {
        let graph = self.docs.graph;
        check_version(graph, q.version)?;
        let n = limit(q.limit)?;
        let hits = match (q.cue.as_deref(), q.from.as_deref()) {
            (None, Some(id)) => akasha_cortex_recall::follow(graph, id, &q.exclude, n)?,
            (Some(cue), None) => {
                let ranked = self.rank(cue)?;
                self.docs.results(ranked, &q.exclude, n)
            }
            _ => return Err("malformed_request"),
        };
        let ids: Vec<_> = hits.items.iter().map(|h| h.id).collect();
        let mut out = if q.ids_only {
            json!({"ids":ids,"limited":hits.limited})
        } else {
            json!(hits)
        };
        out["version"] = json!(graph.version);
        if let Some(old) = q.baseline {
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
