use graph::Graph;
use recall::search::{Corpus, Index};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Serialize, Deserialize)]
pub struct Plan {
    fingerprint: String,
    mix: bool,
    ranks: Vec<Vec<usize>>,
}

fn draw(n: usize, label: &str) -> u64 {
    let digest = fragment::fingerprint(format!("{n}:{label}").as_bytes());
    u64::from_str_radix(&digest[..16], 16).unwrap()
}

fn snapshot() -> Graph {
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

fn fingerprint(docs: &Corpus) -> String {
    fragment::fingerprint(&serde_json::to_vec(&(docs.ids(), &docs.texts)).unwrap())
}

pub fn prepare(method: &str) {
    let graph = snapshot();
    assert_eq!(graph.version, 1);
    let docs = Corpus::new(&graph);
    let size = docs.texts.len();
    assert_eq!(size, 128);
    let lexical = matches!(method, "lexical" | "current" | "hybrid" | "mixed")
        .then(|| Index::new(&docs.texts, recall::tokens));
    let dense: Option<recall::search::Vectors> =
        if matches!(method, "dense" | "centered" | "hybrid" | "mixed") {
            #[cfg(feature = "local-search")]
            {
                let mut enc = language::Encoder::open(std::path::Path::new("data/cortex")).unwrap();
                Some(recall::search::Vectors::new(if method == "centered" {
                    let inputs: Vec<_> = docs.texts.iter().map(|t| format!("query: {t}")).collect();
                    let vectors = enc
                        .encode_uncached(&inputs.iter().map(String::as_str).collect::<Vec<_>>())
                        .unwrap();
                    language_centered(&docs.texts, vectors)
                } else {
                    enc.passages(&docs.texts).unwrap()
                }))
            }
            #[cfg(not(feature = "local-search"))]
            panic!("build with local-search")
        } else {
            None
        };
    let ranks = (1..=50)
        .map(|n| {
            let seed = draw(n, "start") as usize % size;
            let words = lexical
                .as_ref()
                .map(|x| x.rank(recall::tokens(docs.texts[seed])));
            let vectors = dense.as_ref().map(|x| x.rank(x.get(seed)));
            match (words, vectors) {
                (Some(a), Some(b)) => recall::search::fuse(&a, &b, size),
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => {
                    assert_eq!(method, "random");
                    let mut ids: Vec<_> = (0..size).collect();
                    ids.sort_by_cached_key(|&i| draw(n, &format!("neighbor:{}", docs.ids()[i])));
                    ids
                }
            }
        })
        .collect();
    let plan = Plan {
        fingerprint: fingerprint(&docs),
        mix: matches!(method, "current" | "mixed"),
        ranks,
    };
    println!("{}", serde_json::to_string(&plan).unwrap());
}

pub fn batch(start: usize) -> Vec<Value> {
    let plan: Plan = serde_json::from_slice(&std::fs::read("views.json").unwrap()).unwrap();
    let graph = snapshot();
    let docs = Corpus::new(&graph);
    assert_eq!(plan.fingerprint, fingerprint(&docs));
    (start..start + 10)
        .map(|n| {
            let seed = draw(n, "start") as usize % docs.texts.len();
            let mut items = docs.ranked_neighborhood(seed, plan.ranks[n - 1].clone());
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
                    .min_by_key(|id| draw(n, &format!("neighbor:{id}")));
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
                .map(|(id, _)| json!({"id":id,"text":docs.texts[docs.position(id).unwrap()]}))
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
#[cfg(feature = "local-search")]
mod centering;

#[cfg(feature = "local-search")]
fn language_centered(texts: &[&str], vectors: Vec<Vec<f32>>) -> Vec<Vec<f32>> {
    // Only the bilingual fixture separates its languages by ASCII.
    let labels: Vec<_> = texts.iter().map(|s| usize::from(s.is_ascii())).collect();
    let means = centering::means(&vectors, &labels, true);
    vectors
        .iter()
        .zip(labels)
        .map(|(v, l)| centering::center(v, &means[l]))
        .collect()
}

#[cfg(all(test, feature = "local-search"))]
#[test]
fn remove_only_the_language_mean() {
    let v = language_centered(
        &["a", "b", "あ", "い"],
        vec![vec![2., 1.], vec![0., 1.], vec![2., 9.], vec![0., 9.]],
    );
    assert_eq!(
        v,
        vec![vec![1., 0.], vec![-1., 0.], vec![1., 0.], vec![-1., 0.]]
    );
}
