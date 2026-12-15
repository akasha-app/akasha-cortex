//! Snapshot-local retrieval. Providers return ranked document indices.
use super::{Data, Graph, Hit, Results, Via};
use std::collections::{BTreeSet, HashMap};
pub struct Corpus<'a> {
    graph: &'a Graph,
    ids: Vec<&'a str>,
    pub texts: Vec<&'a str>,
}
pub struct Index {
    postings: HashMap<String, Vec<(usize, usize)>>,
    lengths: Vec<usize>,
    avg: f64,
}
fn order(scores: &[f64]) -> Vec<usize> {
    let mut ids: Vec<_> = (0..scores.len())
        .filter(|&i| scores[i].is_finite() && scores[i] > 0.)
        .collect();
    ids.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]));
    ids
}
impl Index {
    pub fn new(texts: &[&str], analyze: impl Fn(&str) -> Vec<String>) -> Self {
        let mut postings = HashMap::<String, Vec<(usize, usize)>>::new();
        let mut lengths = vec![];
        for (i, text) in texts.iter().enumerate() {
            let terms = analyze(text);
            lengths.push(terms.len());
            for t in terms {
                let p = postings.entry(t).or_default();
                if let Some((id, n)) = p.last_mut()
                    && *id == i
                {
                    *n += 1
                } else {
                    p.push((i, 1))
                }
            }
        }
        let avg = lengths.iter().sum::<usize>().max(1) as f64 / lengths.len().max(1) as f64;
        Self {
            postings,
            lengths,
            avg,
        }
    }
    pub fn rank(&self, terms: Vec<String>) -> Vec<usize> {
        let n = self.lengths.len();
        let mut scores = vec![0.; n];
        for term in terms.into_iter().collect::<BTreeSet<_>>() {
            if let Some(rows) = self.postings.get(&term) {
                let idf = ((n as f64 + 1.) / (rows.len() as f64 + 0.5)).ln();
                for &(i, f) in rows {
                    let f = f as f64;
                    scores[i] += idf * f * 2.2
                        / (f + 1.2 * (0.25 + 0.75 * self.lengths[i] as f64 / self.avg));
                }
            }
        }
        order(&scores)
    }
}
pub struct Vectors {
    unique: Vec<Vec<f32>>,
    members: Vec<usize>,
}
impl Vectors {
    pub fn new(vectors: Vec<Vec<f32>>) -> Self {
        let mut groups = HashMap::new();
        let mut unique = Vec::new();
        let mut members = Vec::with_capacity(vectors.len());
        for vector in vectors {
            let bits: Vec<_> = vector.iter().map(|f| f.to_bits()).collect();
            members.push(*groups.entry(bits).or_insert_with(|| {
                unique.push(vector);
                unique.len() - 1
            }));
        }
        Self { unique, members }
    }
    pub fn get(&self, i: usize) -> &[f32] {
        &self.unique[self.members[i]]
    }
    pub fn rank(&self, query: &[f32]) -> Vec<usize> {
        let scores: Vec<_> = self
            .unique
            .iter()
            .map(|v| 1. + f64::from(v.iter().zip(query).map(|(a, b)| a * b).sum::<f32>()))
            .collect();
        order(&self.members.iter().map(|&i| scores[i]).collect::<Vec<_>>())
    }
}
pub fn fuse(left: &[usize], right: &[usize], size: usize) -> Vec<usize> {
    let mut scores = vec![0.; size];
    for list in [left, right] {
        for (i, &id) in list.iter().take(1000).enumerate() {
            scores[id] += 1. / (61. + i as f64);
        }
    }
    order(&scores)
}
impl<'a> Corpus<'a> {
    pub fn new(graph: &'a Graph) -> Self {
        let (ids, texts) = graph
            .entries
            .iter()
            .filter_map(|(id, e)| match &e.data {
                Data::Memory { text } => Some((id.as_str(), text.as_str())),
                _ => None,
            })
            .unzip();
        Self { graph, ids, texts }
    }
    pub fn ids(&self) -> &[&'a str] {
        &self.ids
    }
    pub fn position(&self, id: &str) -> Option<usize> {
        self.ids.binary_search(&id).ok()
    }

    /// Return the seed, then alternate linked and unlinked lexical neighbors.
    pub fn neighborhood(&self, seed: usize) -> Vec<(&'a str, Vec<&'a str>)> {
        let hits = Index::new(&self.texts, crate::tokens).rank(crate::tokens(self.texts[seed]));
        self.ranked_neighborhood(seed, hits)
    }

    /// Interleave current incident edges with a ranking over this corpus.
    pub fn ranked_neighborhood(
        &self,
        seed: usize,
        hits: Vec<usize>,
    ) -> Vec<(&'a str, Vec<&'a str>)> {
        let id = self.ids[seed];
        let mut edges = std::collections::BTreeMap::<usize, Vec<&str>>::new();
        for (key, entry) in self.graph.incident(id) {
            if let Data::Link { from, to, .. } = &entry.data
                && let Some(i) = self.position(if from == id { to } else { from })
            {
                edges.entry(i).or_default().push(key);
            }
        }
        let mut result = vec![(id, edges.remove(&seed).unwrap_or_default())];
        let mut similar = hits
            .into_iter()
            .filter(|&i| i != seed && !edges.contains_key(&i));
        for (&i, links) in &edges {
            result.push((self.ids[i], links.clone()));
            if let Some(j) = similar.next() {
                result.push((self.ids[j], vec![]))
            }
        }
        result.extend(similar.map(|i| (self.ids[i], vec![])));
        result
    }

    pub fn results(
        &self,
        direct: Vec<usize>,
        expand: bool,
        exclude: &[String],
        limit: usize,
    ) -> Results<'a> {
        let mut candidates = vec![];
        let mut paths = HashMap::new();
        if expand {
            let mut best = vec![0.; self.ids.len()];
            for (rank, &i) in direct.iter().take(20).enumerate() {
                let from = self.ids[i];
                for (link, e) in self.graph.incident(from) {
                    if let Data::Link {
                        from: src,
                        to,
                        weight,
                        kind,
                    } = &e.data
                        && src == from
                        && to != from
                        && kind != "next"
                        && *weight > 0.
                        && let Ok(j) = self.ids.binary_search(&to.as_str())
                    {
                        let s = weight / (rank + 1) as f64;
                        if s > best[j] {
                            best[j] = s;
                            paths.insert(j, Via::Link { from, link });
                        }
                    }
                }
            }
            for (rank, i) in order(&best).into_iter().enumerate() {
                candidates.push((i, best[i] / (rank + 1) as f64));
            }
        }
        let mut score = vec![0.; self.ids.len()];
        let mut tie = vec![usize::MAX; self.ids.len()];
        for (rank, i) in direct.into_iter().enumerate() {
            score[i] = 1. / (rank + 1) as f64;
            tie[i] = rank;
        }
        for (i, s) in candidates {
            if s > score[i] {
                score[i] = s;
                tie[i] = usize::MAX;
            } else {
                paths.remove(&i);
            }
        }
        let mut ranked: Vec<_> = (0..score.len()).filter(|&i| score[i] > 0.).collect();
        ranked.sort_by(|&a, &b| score[b].total_cmp(&score[a]).then(tie[a].cmp(&tie[b])));
        ranked.retain(|&i| !exclude.iter().any(|x| x == self.ids[i]));
        let limited = ranked.len() > limit;
        let items = ranked
            .into_iter()
            .take(limit)
            .map(|i| {
                let id = self.ids[i];
                Hit {
                    id,
                    entry: &self.graph.entries[id],
                    via: paths.remove(&i),
                }
            })
            .collect();
        Results { items, limited }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identical_vectors_share_work_but_keep_both_ids() {
        let index = Vectors::new(vec![vec![0., 1.], vec![1., 0.], vec![0., 1.]]);
        assert_eq!(index.unique.len(), 2);
        assert_eq!(index.rank(index.get(2)), [0, 2, 1]);
    }
    #[test]
    fn ranked_neighbors_preserve_links_and_exclude_the_seed() {
        let graph: Graph = Graph {
            version: 1,
            entries: ["a", "b", "c", "d"]
                .into_iter()
                .map(|id| {
                    (
                        id.to_string(),
                        graph::Entry {
                            rev: 1,
                            source: None,
                            sources: vec![],
                            data: Data::Memory { text: id.into() },
                        },
                    )
                })
                .chain([(
                    "edge".into(),
                    graph::Entry {
                        rev: 1,
                        source: None,
                        sources: vec![],
                        data: Data::Link {
                            from: "a".into(),
                            to: "b".into(),
                            kind: "related".into(),
                            weight: 0.5,
                        },
                    },
                )])
                .collect(),
        };
        assert_eq!(
            Corpus::new(&graph).ranked_neighborhood(0, vec![3, 0, 1, 2]),
            vec![
                ("a", vec![]),
                ("b", vec!["edge"]),
                ("d", vec![]),
                ("c", vec![])
            ]
        );
    }
}
