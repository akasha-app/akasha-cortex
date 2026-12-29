//! Read-only reference retrieval over a single graph snapshot.
use akasha_cortex_graph::{Data, Entry, Graph};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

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
use search::Corpus;

/// The kind of a link from a memory to the one it corrects.
pub const CORRECTS: &str = "corrects";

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
/// Whether a term is about something. A pair of only hiragana is mostly grammar.
pub fn telling(term: &str) -> bool {
    !term.chars().all(|c| ('\u{3040}'..='\u{309f}').contains(&c))
}
fn terms(text: &str) -> BTreeSet<String> {
    tokens(text).into_iter().collect()
}

// Variant order is the initial policy. IDs break ties deterministically.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    SharedTerm(std::cmp::Reverse<usize>),
    Explicit(u64),
}

pub fn follow<'a>(
    docs: &Corpus<'a>,
    id: &str,
    exclude: &[&str],
    limit: usize,
) -> Result<Results<'a>, &'static str> {
    if limit == 0 {
        return Err("invalid_limit");
    }
    let g = docs.graph;
    let Some((
        key,
        Entry {
            data: Data::Memory { text },
            ..
        },
    )) = g.entries.get_key_value(id)
    else {
        return Err("missing_memory");
    };
    let from = key.as_str();
    // Only terms in the starting memory can supply an implicit route.
    let mut postings: BTreeMap<_, Vec<&str>> =
        terms(text).into_iter().map(|t| (t, Vec::new())).collect();
    for (key, entry) in &g.entries {
        if let Data::Memory { text } = &entry.data {
            for t in terms(text) {
                if let Some(ids) = postings.get_mut(&t) {
                    ids.push(key);
                }
            }
        }
    }
    let mut found = BTreeMap::<&str, (Rank, Option<Via>)>::new();
    let mut offer = |id: &'a str, via: Via<'a>, r: Rank| {
        if found.get(id).is_none_or(|(prev, _)| *prev < r) {
            found.insert(id, (r, Some(via)));
        }
    };
    for (link, entry) in docs.incident(from) {
        if let Data::Link {
            from: src,
            to,
            weight,
            kind,
        } = &entry.data
            && !kind.starts_with("suggested:")
            && to != src
            && *weight > 0.
            // What corrects a memory is the next thing to know about it.
            && let Some(to) = match kind.as_str() {
                CORRECTS if to == from => Some(src),
                _ if src == from => Some(to),
                _ => None,
            }
            && matches!(
                g.entries.get(to).map(|e| &e.data),
                Some(Data::Memory { .. })
            )
        {
            // Positive finite weights sort in the same order as their bits.
            offer(
                to,
                Via::Link { from, link },
                Rank::Explicit(weight.to_bits()),
            );
        }
    }
    for (term, ids) in &postings {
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
    let mut ranked: Vec<_> = found
        .into_iter()
        .filter(|(id, _)| !exclude.contains(id))
        .collect();
    ranked.sort_by_key(|(_, (r, _))| std::cmp::Reverse(*r));
    let limited = ranked.len() > limit;
    ranked.truncate(limit);
    let mut order = vec![];
    let mut paths = HashMap::new();
    for (id, (_, via)) in ranked {
        let i = docs.position(id).ok_or("missing_memory")?;
        order.push(i);
        paths.extend(via.map(|via| (i, via)));
    }
    // Whoever asks has read the memory they start from.
    let read: Vec<_> = exclude.iter().copied().chain([from]).collect();
    Ok(docs.present(order, paths, &read, limit, limited))
}

#[cfg(test)]
mod tests {
    use super::*;
    use akasha_cortex_graph::Entry;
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
            g.entries
                .insert(id.into(), Entry::new(Data::Memory { text: text.into() }));
        }
        for (id, from, to, weight) in [
            ("ac", "a", "c", 0.4),
            ("af", "a", "f", 0.9),
            ("af2", "a", "f", 0.1),
            ("bc", "b", "c", 0.5),
        ] {
            g.entries.insert(
                id.into(),
                Entry::new(Data::Link {
                    from: from.into(),
                    to: to.into(),
                    kind: "related".into(),
                    weight,
                }),
            );
        }
        g
    }
    #[test]
    fn following_an_id_explains_shared_terms() {
        let g = sample();
        let hits = follow(&Corpus::new(&g), "b", &[], 10).unwrap();
        assert_eq!(
            hits.items.iter().map(|h| h.id).collect::<Vec<_>>(),
            ["c", "a"]
        );
        assert!(matches!(
            hits.items[1].via,
            Some(Via::Term { from: "b", .. })
        ));
        assert!(!hits.limited);
    }
    #[test]
    fn directed_parallel_links_keep_the_strongest_path() {
        let g = sample();
        let hits = follow(&Corpus::new(&g), "a", &[], 1).unwrap();
        assert!(hits.limited);
        assert!(matches!(
            hits.items[0].via,
            Some(Via::Link { link: "af", .. })
        ));
        assert!(
            follow(&Corpus::new(&g), "c", &[], 10)
                .unwrap()
                .items
                .is_empty()
        );
        let more = follow(&Corpus::new(&g), "a", &["f", "b"], 10).unwrap();
        assert_eq!(more.items.len(), 1);
        assert_eq!(more.items[0].id, "c");
    }
    #[test]
    fn japanese_cues_work_without_whitespace() {
        let g = sample();
        let hits = follow(&Corpus::new(&g), "e", &[], 10).unwrap();
        assert_eq!(hits.items.iter().map(|h| h.id).collect::<Vec<_>>(), ["d"]);
    }
}
