//! Read-only reference retrieval over a single graph snapshot.
use graph::{Data, Entry, Graph};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

pub enum Seed<'a> {
    Cue(&'a str),
    From(&'a str),
}

#[derive(Debug, Serialize)]
pub struct Results<'a> {
    pub items: Vec<Hit<'a>>,
    pub limited: bool,
}

#[derive(Debug, Serialize)]
pub struct Hit<'a> {
    pub id: &'a str,
    #[serde(flatten)]
    pub entry: &'a Entry,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub via: Option<Via<'a>>,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Via<'a> {
    Link { from: &'a str, link: &'a str },
    Term { from: &'a str, term: String },
}

pub mod search;
pub fn tokens(text: &str) -> Vec<String> {
    let mut words = vec![];
    for word in text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
    {
        let word = word.to_lowercase();
        if !word.is_ascii() {
            words.extend(
                word.chars()
                    .collect::<Vec<_>>()
                    .windows(2)
                    .map(|p| p.iter().collect::<String>()),
            );
        }
        words.push(word);
    }
    words
}
fn terms(text: &str) -> BTreeSet<String> {
    tokens(text).into_iter().collect()
}

// Variant order is the initial policy. IDs break ties deterministically.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    SharedTerm(std::cmp::Reverse<usize>),
    Explicit(u64),
    Direct(usize),
}

pub fn recall<'a>(
    g: &'a Graph,
    seed: Seed<'_>,
    exclude: &[String],
    limit: usize,
) -> Result<Results<'a>, &'static str> {
    if limit == 0 {
        return Err("invalid_limit");
    }
    let mut postings = BTreeMap::<String, Vec<&str>>::new();
    let mut words = BTreeMap::new();
    for (id, entry) in &g.entries {
        if let Data::Memory { text } = &entry.data {
            let tokens = terms(text);
            for token in &tokens {
                postings.entry(token.clone()).or_default().push(id.as_str());
            }
            words.insert(id.as_str(), tokens);
        }
    }
    let mut found = BTreeMap::<&str, (Rank, Option<Via>)>::new();
    let mut seeds = Vec::new();
    match seed {
        Seed::Cue(cue) => {
            if cue.trim().is_empty() {
                return Err("empty_cue");
            }
            let tokens = terms(cue);
            let cue = cue.to_lowercase();
            for (&id, words) in &words {
                let Data::Memory { text } = &g.entries[id].data else {
                    unreachable!()
                };
                let exact = text.to_lowercase().contains(&cue);
                let score =
                    words.intersection(&tokens).count() + if exact { tokens.len() + 1 } else { 0 };
                if score > 0 {
                    found.insert(id, (Rank::Direct(score), None));
                    seeds.push(id);
                }
            }
            seeds.sort_by_key(|id| std::cmp::Reverse(found[id].0));
            seeds.truncate(limit);
        }
        Seed::From(id) => {
            let Some((&id, _)) = words.get_key_value(id) else {
                return Err("missing_memory");
            };
            seeds.push(id);
        }
    }
    let mut offer = |id: &'a str, via: Via<'a>, r: Rank| {
        if found.get(id).is_none_or(|(prev, _)| *prev < r) {
            found.insert(id, (r, Some(via)));
        }
    };
    for &from in &seeds {
        for (link, entry) in g.incident(from) {
            if let Data::Link {
                from: src,
                to,
                weight,
                kind,
            } = &entry.data
                && !kind.starts_with("suggested:")
                && src == from
                && to != from
                && *weight > 0.
                && words.contains_key(to.as_str())
            {
                // Positive finite weights sort in the same order as their bits.
                offer(
                    to,
                    Via::Link { from, link },
                    Rank::Explicit(weight.to_bits()),
                );
            }
        }
        for term in &words[from] {
            let ids = &postings[term];
            for &id in ids {
                if id != from {
                    offer(
                        id,
                        Via::Term {
                            from,
                            term: term.clone(),
                        },
                        Rank::SharedTerm(std::cmp::Reverse(ids.len())),
                    );
                }
            }
        }
    }
    let mut ranked: Vec<_> = found
        .into_iter()
        .filter(|(id, _)| !exclude.iter().any(|x| x == id))
        .collect();
    ranked.sort_by_key(|(_, (r, _))| std::cmp::Reverse(*r));
    let limited = ranked.len() > limit;
    let items = ranked
        .into_iter()
        .take(limit)
        .map(|(id, (_, via))| Hit {
            id,
            entry: &g.entries[id],
            via,
        })
        .collect();
    Ok(Results { items, limited })
}

#[cfg(test)]
mod tests {
    use super::*;
    use graph::Entry;
    fn sample() -> Graph {
        let mut g = Graph::default();
        for (id, text) in [
            ("a", "PX-17 Frost"),
            ("b", "Frost exhibit"),
            ("c", "dry overnight"),
            ("d", "出張準備"),
            ("e", "海外出張"),
            ("f", "dispatch"),
        ] {
            g.entries.insert(
                id.into(),
                Entry {
                    sources: vec![],
                    rev: 1,
                    source: None,
                    data: Data::Memory { text: text.into() },
                },
            );
        }
        for (id, from, to, weight) in [
            ("ac", "a", "c", 0.4),
            ("af", "a", "f", 0.9),
            ("af2", "a", "f", 0.1),
            ("bc", "b", "c", 0.5),
        ] {
            g.entries.insert(
                id.into(),
                Entry {
                    sources: vec![],
                    rev: 1,
                    source: None,
                    data: Data::Link {
                        from: from.into(),
                        to: to.into(),
                        kind: "related".into(),
                        weight,
                    },
                },
            );
        }
        g
    }
    #[test]
    fn lexical_seeds_expand_once_and_explain_why() {
        let g = sample();
        let hits = recall(&g, Seed::Cue("exhibit"), &[], 10).unwrap();
        assert_eq!(
            hits.items.iter().map(|h| h.id).collect::<Vec<_>>(),
            ["b", "c", "a"]
        );
        assert!(matches!(
            hits.items[2].via,
            Some(Via::Term { from: "b", .. })
        ));
        assert!(!hits.limited);
    }
    #[test]
    fn directed_parallel_links_keep_the_strongest_path() {
        let g = sample();
        let hits = recall(&g, Seed::From("a"), &[], 1).unwrap();
        assert!(hits.limited);
        assert!(matches!(
            hits.items[0].via,
            Some(Via::Link { link: "af", .. })
        ));
        assert!(
            recall(&g, Seed::From("c"), &[], 10)
                .unwrap()
                .items
                .is_empty()
        );
        let more = recall(&g, Seed::From("a"), &["f".into(), "b".into()], 10).unwrap();
        assert_eq!(more.items.len(), 1);
        assert_eq!(more.items[0].id, "c");
    }
    #[test]
    fn japanese_cues_work_without_whitespace() {
        let g = sample();
        let hits = recall(&g, Seed::Cue("海外"), &[], 10).unwrap();
        assert_eq!(
            hits.items.iter().map(|h| h.id).collect::<Vec<_>>(),
            ["e", "d"]
        );
    }
}
