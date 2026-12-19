use akasha_cortex_graph::Graph;
use akasha_cortex_recall::search::{Corpus, Index};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Serialize, Deserialize)]
pub struct Plan {
    fingerprint: String,
    mix: bool,
    #[serde(default)]
    starts: Vec<usize>,
    ranks: Vec<Vec<usize>>,
}

fn draw(n: usize, label: &str) -> u64 {
    let digest = akasha_cortex_fragment::fingerprint(format!("{n}:{label}").as_bytes());
    u64::from_str_radix(&digest[..16], 16).unwrap()
}

pub fn snapshot() -> Graph {
    let response = super::cli(&["inspect"], r#"{"limit":1000}"#).remove(0);
    assert!(response["next"].is_null());
    let entries = response["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["id"].as_str().unwrap().to_string(),
                serde_json::from_value(e.clone()).unwrap(),
            )
        })
        .collect();
    Graph {
        entries,
        version: response["version"].as_i64().unwrap(),
    }
}

fn ids<'a>(docs: &Corpus<'a>) -> Vec<&'a str> {
    docs.ids().iter().map(|&(_, id)| id).collect()
}

fn fingerprint(docs: &Corpus) -> String {
    akasha_cortex_fragment::fingerprint(&serde_json::to_vec(&(ids(docs), &docs.texts)).unwrap())
}

fn starts(size: usize, distinct: bool) -> Vec<usize> {
    let mut seen = std::collections::BTreeSet::new();
    (1..)
        .map(|n| draw(n, "start") as usize % size)
        .filter(|&i| !distinct || seen.insert(i))
        .take(100.min(size))
        .collect()
}
pub fn prepare(method: &str) {
    let distinct = method == "coverage";
    let method = if distinct { "centered" } else { method };
    let graph = snapshot();
    assert_eq!(graph.version, 1);
    let docs = Corpus::new(std::slice::from_ref(&graph));
    let size = docs.texts.len();
    assert_eq!(size, 128);
    let lexical = matches!(method, "lexical" | "current" | "hybrid" | "mixed")
        .then(|| Index::new(&docs.texts, akasha_cortex_recall::tokens));
    let dense: Option<akasha_cortex_recall::search::Vectors> =
        if matches!(method, "dense" | "centered" | "hybrid" | "mixed") {
            #[cfg(feature = "local-search")]
            {
                let data = std::path::Path::new("data/cortex");
                let mut enc = akasha_cortex_language::Encoder::open(data).unwrap();
                Some(akasha_cortex_recall::search::Vectors::new(
                    if method == "centered" {
                        enc.index(&[(data, &docs.texts)]).unwrap().0
                    } else {
                        enc.passages(&docs.texts).unwrap()
                    },
                ))
            }
            #[cfg(not(feature = "local-search"))]
            panic!("build with local-search")
        } else {
            None
        };
    let starts = starts(size, distinct);
    let ranks = starts
        .iter()
        .enumerate()
        .map(|(i, &seed)| {
            let n = i + 1;
            let words = lexical
                .as_ref()
                .map(|x| x.rank(akasha_cortex_recall::tokens(docs.texts[seed])));
            let vectors = dense.as_ref().map(|x| x.rank(x.get(seed)));
            match (words, vectors) {
                (Some(a), Some(b)) => akasha_cortex_recall::search::fuse(&a, &b, size),
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => {
                    assert_eq!(method, "random");
                    let mut ids: Vec<_> = (0..size).collect();
                    ids.sort_by_cached_key(|&i| draw(n, &format!("neighbor:{}", docs.ids()[i].1)));
                    ids
                }
            }
        })
        .collect();
    let plan = Plan {
        starts,
        fingerprint: fingerprint(&docs),
        mix: matches!(method, "current" | "mixed"),
        ranks,
    };
    println!("{}", serde_json::to_string(&plan).unwrap());
}

pub fn batch(start: usize) -> Vec<Value> {
    let plan: Plan = serde_json::from_slice(&std::fs::read("views.json").unwrap()).unwrap();
    let graph = snapshot();
    let docs = Corpus::new(std::slice::from_ref(&graph));
    assert_eq!(plan.fingerprint, fingerprint(&docs));
    (start..start + 10)
        .map(|n| {
            let seed = plan
                .starts
                .get(n - 1)
                .copied()
                .unwrap_or_else(|| draw(n, "start") as usize % docs.texts.len());
            let mut items = docs.ranked_neighborhood(
                seed,
                plan.ranks[n - 1].clone(),
                if plan.mix { usize::MAX } else { 6 },
            );
            if plan.mix {
                let extra = docs
                    .ids()
                    .iter()
                    .copied()
                    .filter(|id| {
                        !items
                            .iter()
                            .enumerate()
                            .any(|(i, (key, edges))| key == id && (i < 6 || !edges.is_empty()))
                    })
                    .min_by_key(|(_, id)| draw(n, &format!("neighbor:{id}")));
                if let Some(id) = extra {
                    if items.len() < 6 {
                        items.push((id, vec![]));
                    } else if let Some(i) = (1..6).filter(|&i| items[i].1.is_empty()).skip(1).last()
                    {
                        items[i] = (id, vec![]);
                    }
                }
            }
            items.truncate(6);
            let records: Vec<_> = items
                .iter()
                .map(|(key, _)| json!({"id":key.1,"text":docs.texts[docs.position(*key).unwrap()]}))
                .collect();
            let links: Vec<_> = items
                .iter()
                .flat_map(|(_, keys)| keys)
                .map(|id| {
                    let mut entry = json!(graph.entries[*id]);
                    entry["id"] = json!(id);
                    entry
                })
                .collect();
            json!({"version":graph.version,"items":records,"links":links})
        })
        .collect()
}
#[test]
fn coverage_preserves_first_occurrences() {
    let raw = starts(128, false);
    let distinct = starts(128, true);
    assert_eq!(distinct.len(), 100);
    assert_eq!(
        distinct
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        100
    );
    let mut seen = std::collections::BTreeSet::new();
    let first: Vec<_> = raw.into_iter().filter(|id| seen.insert(*id)).collect();
    assert!(distinct.starts_with(&first));
}
