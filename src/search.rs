use crate::{Recall, Result, check_version, limit};
use graph::Graph;
use recall::search::{Corpus, Index};
use serde_json::{Value, json};
#[derive(Default)]
pub struct Search {
    lexical: Option<Index>,
    #[cfg(feature = "local-search")]
    ja: Option<(language::Japanese, Index)>,
    #[cfg(feature = "local-search")]
    dense: Option<(language::Encoder, recall::search::Vectors)>,
}
impl Search {
    #[cfg(feature = "local-search")]
    fn local(&mut self, docs: &Corpus, cue: &str, profile: &str) -> Result<Vec<usize>> {
        let mut ranks = vec![];
        if profile != "dense" {
            if self.ja.is_none() {
                let ja = language::Japanese::open().map_err(|_| "dictionary_error")?;
                let idx = Index::new(&docs.texts, |s| ja.terms(s));
                self.ja = Some((ja, idx));
            }
            let (ja, idx) = self.ja.as_ref().unwrap();
            ranks = idx.rank(ja.terms(cue));
            if profile == "japanese" {
                return Ok(ranks);
            }
        }
        if self.dense.is_none() {
            let mut encoder = language::Encoder::open(crate::root::database()?.parent().unwrap())
                .map_err(|_| "model_error")?;
            let vectors = encoder
                .passages(&docs.texts)
                .map_err(|_| "embedding_error")?;
            self.dense = Some((encoder, recall::search::Vectors::new(vectors)));
        }
        let (encoder, vectors) = self.dense.as_mut().unwrap();
        let query = encoder.query(cue).map_err(|_| "embedding_error")?;
        let dense = vectors.rank(&query);
        if profile == "dense" {
            Ok(dense)
        } else {
            Ok(recall::search::fuse(&ranks, &dense, docs.texts.len()))
        }
    }
    pub fn run(&mut self, graph: &Graph, q: Recall) -> Result<Value> {
        check_version(graph, q.version)?;
        let n = limit(q.limit)?;
        let profile = q.profile.as_deref().unwrap_or("classic");
        let hits = match (q.cue.as_deref(), q.from.as_deref()) {
            (None, Some(id)) if profile == "classic" => {
                recall::recall(graph, recall::Seed::From(id), &q.exclude, n)?
            }
            (Some(cue), None) if profile == "classic" => {
                recall::recall(graph, recall::Seed::Cue(cue), &q.exclude, n)?
            }
            (Some(cue), None) => {
                if cue.trim().is_empty() {
                    return Err("empty_cue");
                }
                let docs = Corpus::new(graph);
                let direct = match profile {
                    "lexical" | "lexical_graph" => self
                        .lexical
                        .get_or_insert_with(|| Index::new(&docs.texts, recall::tokens))
                        .rank(recall::tokens(cue)),
                    #[cfg(feature = "local-search")]
                    "japanese" | "dense" | "hybrid" | "graph" => self.local(&docs, cue, profile)?,
                    #[cfg(not(feature = "local-search"))]
                    "japanese" | "dense" | "hybrid" | "graph" => {
                        return Err("local_search_disabled");
                    }
                    _ => return Err("invalid_request"),
                };
                docs.results(
                    direct,
                    matches!(profile, "graph" | "lexical_graph"),
                    &q.exclude,
                    n,
                )
            }
            _ => return Err("invalid_request"),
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
