//! Snapshot-local retrieval. Providers return ranked document indices.
use super::{Data, Graph, Hit, Results, Via};
use std::collections::{BTreeSet, HashMap};
/// An ID together with the position of its graph, since two graphs can use the
/// same ID. The order of keys puts an earlier graph first on ties.
pub type Key<'a> = (usize, &'a str);
type Adjacency<'a> = HashMap<Key<'a>, Vec<(&'a str, &'a akasha_cortex_graph::Entry)>>;
/// The memories of several graphs, ranked together. Links stay within a graph.
pub struct Corpus<'a> {
    pub graphs: &'a [Graph],
    adjacent: std::cell::OnceCell<Adjacency<'a>>,
    ids: Vec<Key<'a>>,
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
    pub fn new(graphs: &'a [Graph]) -> Self {
        let (ids, texts) = graphs
            .iter()
            .enumerate()
            .flat_map(|(g, graph)| graph.entries.iter().map(move |(id, e)| ((g, id), e)))
            .filter_map(|((g, id), e)| match &e.data {
                Data::Memory { text } => Some(((g, id.as_str()), text.as_str())),
                _ => None,
            })
            .unzip();
        Self {
            graphs,
            ids,
            texts,
            adjacent: Default::default(),
        }
    }
    pub fn ids(&self) -> &[Key<'a>] {
        &self.ids
    }
    pub fn position(&self, key: Key) -> Option<usize> {
        self.ids.binary_search(&key).ok()
    }
    /// The texts of one graph. Together they are `texts`, in order.
    pub fn texts_of(&self, graph: usize) -> &[&'a str] {
        let from = self.ids.partition_point(|&(g, _)| g < graph);
        let to = self.ids.partition_point(|&(g, _)| g <= graph);
        &self.texts[from..to]
    }

    // Preserve ID order for parallel links. Import-only callers never build this index.
    fn incident(
        &self,
        key: Key<'a>,
    ) -> impl Iterator<Item = (&'a str, &'a akasha_cortex_graph::Entry)> + '_ {
        let index = self.adjacent.get_or_init(|| {
            let mut index = Adjacency::new();
            for (g, graph) in self.graphs.iter().enumerate() {
                for (key, e) in &graph.entries {
                    if let Data::Link { from, to, .. } = &e.data {
                        let pair = (key.as_str(), e);
                        index.entry((g, from)).or_default().push(pair);
                        if to != from {
                            index.entry((g, to)).or_default().push(pair);
                        }
                    }
                }
            }
            index
        });
        index.get(&key).into_iter().flatten().copied()
    }

    /// Interleave current incident edges with a ranking over this corpus.
    pub fn ranked_neighborhood(
        &self,
        seed: usize,
        mut hits: Vec<usize>,
        limit: usize,
    ) -> Vec<(Key<'a>, Vec<&'a str>)> {
        let (graph, id) = self.ids[seed];
        let mut edges = std::collections::BTreeMap::<usize, Vec<&str>>::new();
        for (key, entry) in self.incident((graph, id)) {
            if let Data::Link { from, to, .. } = &entry.data
                && let Some(i) = self.position((graph, if from == id { to } else { from }))
            {
                edges.entry(i).or_default().push(key);
            }
        }
        if limit == 0 {
            return vec![];
        }
        let mut result = vec![((graph, id), edges.remove(&seed).unwrap_or_default())];
        hits.retain(|&i| i != seed && !edges.contains_key(&i));
        let mut similar = hits.into_iter();
        for (i, links) in edges {
            if result.len() >= limit {
                break;
            }
            result.push((self.ids[i], links));
            if result.len() < limit
                && let Some(j) = similar.next()
            {
                result.push((self.ids[j], vec![]))
            }
        }
        result.extend(
            similar
                .take(limit.saturating_sub(result.len()))
                .map(|i| (self.ids[i], vec![])),
        );
        result
    }

    pub fn results(&self, direct: Vec<usize>, exclude: &[Key], limit: usize) -> Results<'a> {
        let mut paths = HashMap::new();
        let mut best = vec![0.; self.ids.len()];
        for (rank, &i) in direct.iter().take(20).enumerate() {
            let (graph, from) = self.ids[i];
            for (link, e) in self.incident((graph, from)) {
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
                    && let Ok(j) = self.ids.binary_search(&(graph, to.as_str()))
                {
                    let s = weight / (rank + 1) as f64;
                    if s > best[j] {
                        best[j] = s;
                        paths.insert(j, Via::Link { from, link });
                    }
                }
            }
        }
        let mut score = vec![0.; self.ids.len()];
        let mut tie = vec![usize::MAX; self.ids.len()];
        for (rank, i) in direct.into_iter().enumerate() {
            score[i] = 1. / (rank + 1) as f64;
            tie[i] = rank;
        }
        for (rank, i) in order(&best).into_iter().enumerate() {
            let s = best[i] / (rank + 1) as f64;
            if s > score[i] {
                score[i] = s;
                tie[i] = usize::MAX;
            } else {
                paths.remove(&i);
            }
        }
        let mut ranked: Vec<_> = (0..score.len()).filter(|&i| score[i] > 0.).collect();
        ranked.retain(|&i| !exclude.contains(&self.ids[i]));
        let compare = |&a: &usize, &b: &usize| {
            score[b]
                .total_cmp(&score[a])
                .then(tie[a].cmp(&tie[b]))
                .then(a.cmp(&b))
        };
        let limited = ranked.len() > limit;
        if limited {
            ranked.select_nth_unstable_by(limit, compare);
            ranked.truncate(limit);
        }
        ranked.sort_unstable_by(compare);
        let items = ranked
            .into_iter()
            .map(|i| {
                let (graph, id) = self.ids[i];
                Hit {
                    graph,
                    id,
                    entry: &self.graphs[graph].entries[id],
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
                        akasha_cortex_graph::Entry {
                            rev: 1,
                            source: None,
                            sources: vec![],
                            pinned: false,
                            data: Data::Memory { text: id.into() },
                        },
                    )
                })
                .chain([(
                    "edge".into(),
                    akasha_cortex_graph::Entry {
                        rev: 1,
                        source: None,
                        sources: vec![],
                        pinned: false,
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
            Corpus::new(&[graph]).ranked_neighborhood(0, vec![3, 0, 1, 2], 4),
            vec![
                ((0, "a"), vec![]),
                ((0, "b"), vec!["edge"]),
                ((0, "d"), vec![]),
                ((0, "c"), vec![])
            ]
        );
    }
}
