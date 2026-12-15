use serde::Deserialize;
use serde_json::json;
use std::time::Instant;

#[derive(Deserialize)]
struct Probe {
    anchor: usize,
    target: usize,
    translation: String,
    paraphrase: String,
}
#[derive(Deserialize)]
struct Case {
    group: String,
    context: usize,
    foil: usize,
    anchor: usize,
    decision: usize,
    direction: String,
}

type V = Vec<f32>;
fn center(v: &[f32], mean: &[f32]) -> V {
    let delta: V = v.iter().zip(mean).map(|(x, y)| x - y).collect();
    let len = delta.iter().map(|x| x * x).sum::<f32>().sqrt();
    assert!(len > 0.);
    delta.iter().map(|x| x / len).collect()
}
fn rank(docs: &[V], query: &[f32], anchor: usize, target: usize) -> usize {
    let dot = |d: &V| d.iter().zip(query).map(|(a, b)| a * b).sum::<f32>();
    let score = dot(&docs[target]);
    1 + docs
        .iter()
        .enumerate()
        .filter(|(id, v)| {
            if *id == anchor {
                return false;
            }
            let s = dot(v);
            s > score || (s == score && *id < target)
        })
        .count()
}
fn means(vectors: &[V], labels: &[usize], split: bool) -> [V; 2] {
    std::array::from_fn(|lang| {
        let mut total = vec![0.; vectors[0].len()];
        let mut n = 0;
        for (v, &l) in vectors.iter().zip(labels) {
            if !split || l == lang {
                for (a, b) in total.iter_mut().zip(v) {
                    *a += b
                }
                n += 1;
            }
        }
        total.iter_mut().for_each(|x| *x /= n as f32);
        total
    })
}
fn encode(model: &mut language::Encoder, prefix: &str, texts: &[&str]) -> Vec<V> {
    let inputs: Vec<_> = texts.iter().map(|t| format!("{prefix}{t}")).collect();
    model
        .encode_uncached(&inputs.iter().map(String::as_str).collect::<Vec<_>>())
        .unwrap()
}

fn held_out(vectors: &[V], labels: &[usize], families: &[&str], omit: &str) -> [V; 2] {
    let (selected, languages): (Vec<_>, Vec<_>) = families
        .iter()
        .enumerate()
        .filter(|(_, g)| **g != omit)
        .map(|(i, _)| (vectors[i].clone(), labels[i]))
        .unzip();
    means(&selected, &languages, true)
}

pub fn run() {
    let mode = std::env::args().nth(1).expect("pp, qp, qq, bare or mini");
    let (q, p) = match mode.as_str() {
        "pp" => ("passage: ", "passage: "),
        "qp" => ("query: ", "passage: "),
        "qq" => ("query: ", "query: "),
        "bare" | "mini" => ("", ""),
        _ => panic!("unknown mode"),
    };
    let path = std::path::PathBuf::from(
        std::env::var_os(if mode == "mini" {
            "CORTEX_MINILM"
        } else {
            "CORTEX_E5"
        })
        .unwrap(),
    );
    let bytes: u64 = ["model.onnx", "tokenizer.json"]
        .iter()
        .map(|name| path.join(name).metadata().unwrap().len())
        .sum();
    let tmp = tempfile::tempdir().unwrap();
    let now = Instant::now();
    let mut model = language::Encoder::open_model(tmp.path(), &path).unwrap();
    let load_ms = now.elapsed().as_secs_f64() * 1000.;
    let texts: Vec<_> = include_str!("../../evaluation/bilingual/memories.md")
        .trim()
        .split("\n\n")
        .collect();
    let probes: Vec<Probe> =
        serde_json::from_str(include_str!("../../evaluation/bilingual/probes.json")).unwrap();
    let cases: Vec<Case> =
        serde_json::from_str(include_str!("../../evaluation/bilingual/cases.json")).unwrap();
    let labels: Vec<_> = texts.iter().map(|s| usize::from(s.is_ascii())).collect();
    let now = Instant::now();
    let docs = encode(&mut model, p, &texts);
    let index_ms = now.elapsed().as_secs_f64() * 1000.;
    let mut latency = vec![];
    for c in &cases {
        let t = Instant::now();
        std::hint::black_box(encode(&mut model, q, &[texts[c.anchor]]));
        latency.push(t.elapsed().as_secs_f64() * 1000.);
    }
    latency.sort_by(f64::total_cmp);
    let queries = if p == q {
        docs.clone()
    } else {
        encode(&mut model, q, &texts)
    };
    let translated = encode(
        &mut model,
        q,
        &probes
            .iter()
            .map(|x| x.translation.as_str())
            .collect::<Vec<_>>(),
    );
    let paraphrased = encode(
        &mut model,
        q,
        &probes
            .iter()
            .map(|x| x.paraphrase.as_str())
            .collect::<Vec<_>>(),
    );
    let mut families = vec![""; texts.len()];
    for c in &cases {
        for id in [c.anchor, c.decision, c.context, c.foil] {
            families[id] = &c.group;
        }
    }
    assert!(!families.contains(&""));
    for method in ["cosine", "global", "language", "holdout"] {
        let d_mean = means(&docs, &labels, method == "language");
        let q_mean = means(&queries, &labels, method == "language");
        let convert = |v: &V, m: &V| {
            if method == "cosine" {
                v.clone()
            } else {
                center(v, m)
            }
        };
        let index: Vec<_> = docs
            .iter()
            .zip(&labels)
            .map(|(v, &l)| convert(v, &d_mean[l]))
            .collect();
        let mut groups = std::collections::BTreeMap::new();
        for kind in ["translation", "paraphrase", "indirect", "same_language"] {
            let mut ranks = vec![];
            let mut evaluate = |a: usize, t: usize, v: &V| {
                let position = if method == "holdout" {
                    let avg = held_out(&docs, &labels, &families, families[a]);
                    let query_avg = held_out(&queries, &labels, &families, families[a]);
                    let candidates: Vec<_> = docs
                        .iter()
                        .zip(&labels)
                        .map(|(row, &l)| center(row, &avg[l]))
                        .collect();
                    rank(&candidates, &center(v, &query_avg[labels[a]]), a, t)
                } else {
                    rank(&index, &convert(v, &q_mean[labels[a]]), a, t)
                };
                ranks.push(position)
            };
            if kind == "same_language" {
                for c in &cases {
                    if matches!(c.direction.as_str(), "ja-ja" | "en-en") {
                        evaluate(c.anchor, c.decision, &queries[c.anchor]);
                    }
                }
            } else {
                for (i, probe) in probes.iter().enumerate() {
                    evaluate(
                        probe.anchor,
                        probe.target,
                        match kind {
                            "translation" => &translated[i],
                            "paraphrase" => &paraphrased[i],
                            _ => &queries[probe.anchor],
                        },
                    );
                }
            }
            assert_eq!(ranks.len(), 16);
            groups.insert(kind,json!({"top1":ranks.iter().filter(|&&r|r==1).count(),"top5":ranks.iter().filter(|&&r|r<=5).count(),"mrr":ranks.iter().map(|&r|1./r as f64).sum::<f64>()/16.,"ranks":ranks}));
        }
        println!(
            "{}",
            json!({"mode":mode,"method":method,"groups":groups,"load_ms":load_ms,"index_ms":index_ms,"single_ms":(latency[15]+latency[16])/2.,"bytes":bytes})
        );
    }
}
#[test]
fn centering_removes_common_offsets_and_renormalizes() {
    let x = center(&[3., 4., 12.], &[0., 0., 12.]);
    assert!((x[0] - 0.6).abs() < 1e-6 && (x[1] - 0.8).abs() < 1e-6 && x[2] == 0.);
}

#[test]
fn rank_excludes_only_the_anchor_and_breaks_ties_by_id() {
    let docs = vec![vec![1., 0.], vec![0., 1.], vec![1., 0.], vec![1., 0.]];
    assert_eq!(rank(&docs, &docs[0], 0, 3), 2);
    assert_eq!(rank(&docs, &docs[0], 0, 1), 3);
}
#[test]
fn holdout_omits_the_whole_family_from_both_languages() {
    let v = vec![vec![1.], vec![2.], vec![30.], vec![40.]];
    assert_eq!(
        held_out(&v, &[0, 1, 0, 1], &["a", "a", "b", "b"], "b"),
        [vec![1.], vec![2.]]
    );
}
