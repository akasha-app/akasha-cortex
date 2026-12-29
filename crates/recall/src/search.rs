//! Snapshot-local retrieval. Providers return ranked document indices.
use super::{CORRECTS, Data, Graph, Hit, Results, Via};
use akasha_cortex_graph::{Entry, place};
use std::collections::{BTreeSet, HashMap};
type Adjacency<'a> = HashMap<&'a str, Vec<(&'a str, &'a Entry)>>;
/// The memories of a graph in the order that decides ties: the own ones before
/// those of references.
pub struct Corpus<'a> {
    pub(crate) graph: &'a Graph,
    adjacent: std::cell::OnceCell<Adjacency<'a>>,
    ids: Vec<&'a str>,
    pub texts: Vec<&'a str>,
}
/// What a memory has in common with a query.
#[derive(Clone, Copy, Default)]
pub struct Held {
    pub terms: usize,
    /// From 0 to 1, where a rare term counts for more.
    pub share: f64,
}
/// Whether the other terms already say all of this one. Text without spaces
/// gives its pairs of characters and the whole run, and the run goes on
/// differently in almost every other text.
fn made_of_pairs(term: &str, terms: &BTreeSet<String>) -> bool {
    let chars: Vec<_> = term.chars().collect();
    !term.is_ascii()
        && chars.len() > 2
        && chars
            .windows(2)
            .all(|pair| terms.contains(&pair.iter().collect::<String>()))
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
                let idf = self.rarity(rows.len());
                for &(i, f) in rows {
                    let f = f as f64;
                    scores[i] += idf * f * 2.2
                        / (f + 1.2 * (0.25 + 0.75 * self.lengths[i] as f64 / self.avg));
                }
            }
        }
        order(&scores)
    }
    /// How rare a term is that so many memories hold.
    fn rarity(&self, rows: usize) -> f64 {
        ((self.lengths.len() as f64 + 1.) / (rows as f64 + 0.5)).ln()
    }
    /// What each memory holds of the terms. Scores of BM25 only compare within
    /// one query; this also tells that none of the memories is about it.
    pub fn held(&self, terms: Vec<String>) -> Vec<Held> {
        let mut held = vec![Held::default(); self.lengths.len()];
        let mut all = 0.;
        let terms: BTreeSet<_> = terms.into_iter().collect();
        for term in &terms {
            if made_of_pairs(term, &terms) {
                continue;
            }
            let rows = self.postings.get(term).map_or(&[][..], Vec::as_slice);
            let rarity = self.rarity(rows.len());
            all += rarity;
            for &(i, _) in rows {
                held[i].terms += 1;
                held[i].share += rarity;
            }
        }
        if all > 0. {
            for one in &mut held {
                // Adding up in another order must not make a full match less.
                one.share = (one.share / all * 1000.).round() / 1000.;
            }
        }
        held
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
        let mut memories: Vec<_> = graph
            .entries
            .iter()
            .filter_map(|(id, e)| match &e.data {
                Data::Memory { text } => Some((id.as_str(), text.as_str())),
                _ => None,
            })
            .collect();
        memories.sort_by_key(|(id, _)| place(id));
        let (ids, texts) = memories.into_iter().unzip();
        Self {
            graph,
            ids,
            texts,
            adjacent: Default::default(),
        }
    }
    pub fn ids(&self) -> &[&'a str] {
        &self.ids
    }
    pub fn position(&self, id: &str) -> Option<usize> {
        self.ids
            .binary_search_by_key(&place(id), |id| place(id))
            .ok()
    }

    // Preserve ID order for parallel links. Callers that never follow a link do
    // not build this index.
    pub(crate) fn incident(&self, id: &str) -> impl Iterator<Item = (&'a str, &'a Entry)> + '_ {
        let index = self.adjacent.get_or_init(|| {
            let mut index = Adjacency::new();
            for (key, e) in &self.graph.entries {
                if let Data::Link { from, to, .. } = &e.data {
                    let pair = (key.as_str(), e);
                    index.entry(from).or_default().push(pair);
                    if to != from {
                        index.entry(to).or_default().push(pair);
                    }
                }
            }
            index
        });
        index.get(id).into_iter().flatten().copied()
    }

    /// Interleave current incident edges with a ranking over this corpus.
    pub fn ranked_neighborhood(
        &self,
        seed: usize,
        mut hits: Vec<usize>,
        limit: usize,
    ) -> Vec<(&'a str, Vec<&'a str>)> {
        let id = self.ids[seed];
        let mut edges = std::collections::BTreeMap::<usize, Vec<&str>>::new();
        for (key, entry) in self.incident(id) {
            if let Data::Link { from, to, .. } = &entry.data
                && let Some(i) = self.position(if from == id { to } else { from })
            {
                edges.entry(i).or_default().push(key);
            }
        }
        if limit == 0 {
            return vec![];
        }
        let mut result = vec![(id, edges.remove(&seed).unwrap_or_default())];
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

    pub fn results(&self, direct: Vec<usize>, exclude: &[&str], limit: usize) -> Results<'a> {
        let mut paths = HashMap::new();
        let mut best = vec![0.; self.ids.len()];
        for (rank, &i) in direct.iter().take(20).enumerate() {
            let from = self.ids[i];
            for (link, e) in self.incident(from) {
                if let Data::Link {
                    from: src,
                    to,
                    weight,
                    kind,
                } = &e.data
                    && src == from
                    && to != from
                    && kind != "next"
                    // Nothing gets nearer by having been wrong.
                    && kind != CORRECTS
                    && *weight > 0.
                    && let Some(j) = self.position(to)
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
        self.present(ranked, paths, exclude, limit, limited)
    }

    /// A ranking as it is, without what only a link leads to.
    pub fn direct(&self, mut ranked: Vec<usize>, exclude: &[&str], limit: usize) -> Results<'a> {
        ranked.retain(|&i| !exclude.contains(&self.ids[i]));
        let limited = ranked.len() > limit;
        ranked.truncate(limit);
        self.present(ranked, HashMap::new(), exclude, limit, limited)
    }

    pub(crate) fn present(
        &self,
        mut ranked: Vec<usize>,
        mut paths: HashMap<usize, Via<'a>>,
        exclude: &[&str],
        limit: usize,
        limited: bool,
    ) -> Results<'a> {
        let limited =
            self.lead_with_corrections(&mut ranked, &mut paths, exclude, limit) || limited;
        let items = ranked
            .into_iter()
            .map(|i| Hit {
                id: self.ids[i],
                entry: &self.graph.entries[self.ids[i]],
                via: paths.remove(&i),
            })
            .collect();
        Results { items, limited }
    }

    /// The memories that correct one, each with the link that says so.
    pub fn corrections(&self, id: &str) -> impl Iterator<Item = (&'a str, &'a str)> + '_ {
        let old = self.position(id);
        self.incident(id).filter_map(move |(link, e)| {
            let Data::Link {
                from,
                to,
                kind,
                weight,
            } = &e.data
            else {
                return None;
            };
            let i = self.position(from)?;
            let corrects =
                kind == CORRECTS && *weight > 0. && self.position(to) == old && Some(i) != old;
            corrects.then_some((self.ids[i], link))
        })
    }

    /// Put what corrects a memory directly before it, found or not: whoever
    /// reads the old one has to have read the new one. Tells whether something
    /// had to make room.
    fn lead_with_corrections(
        &self,
        ranked: &mut Vec<usize>,
        paths: &mut HashMap<usize, Via<'a>>,
        exclude: &[&str],
        limit: usize,
    ) -> bool {
        let mut at = 0;
        let mut led = BTreeSet::new();
        while at < ranked.len() {
            let old = ranked[at];
            let newer = self.corrections(self.ids[old]).find_map(|(id, link)| {
                let i = self.position(id)?;
                let leads =
                    !exclude.contains(&id) && !ranked[..at].contains(&i) && !led.contains(&i);
                leads.then_some((i, link))
            });
            let Some((i, link)) = newer else {
                at += 1;
                continue;
            };
            led.insert(i);
            match ranked.iter().position(|&j| j == i) {
                Some(later) => {
                    ranked.remove(later);
                }
                None => {
                    let from = self.ids[old];
                    paths.insert(i, Via::Link { from, link });
                }
            }
            ranked.insert(at, i);
        }
        let over = ranked.len() > limit;
        ranked.truncate(limit);
        over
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
        let mut graph = Graph::default();
        for id in ["a", "b", "c", "d"] {
            let memory = Entry::new(Data::Memory { text: id.into() });
            graph.entries.insert(id.into(), memory);
        }
        let link = Entry::new(Data::Link {
            from: "a".into(),
            to: "b".into(),
            kind: "related".into(),
            weight: 0.5,
        });
        graph.entries.insert("edge".into(), link);
        assert_eq!(
            Corpus::new(&graph).ranked_neighborhood(0, vec![3, 0, 1, 2], 4),
            vec![
                ("a", vec![]),
                ("b", vec!["edge"]),
                ("d", vec![]),
                ("c", vec![])
            ]
        );
    }
}
