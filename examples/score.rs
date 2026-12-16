use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
mod support;
use support::cli;

#[derive(Deserialize)]
struct Case {
    group: String,
    direction: Option<String>,
    anchor: usize,
    decision: usize,
    context: usize,
    foil: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ideal_and_empty_lists() {
        let case = Case {
            group: "sample".into(),
            direction: None,
            anchor: 0,
            decision: 1,
            context: 2,
            foil: 3,
        };
        assert_eq!(measure(&case, &[1, 2]), [1., 1., 1., 1., 0.]);
        assert_eq!(measure(&case, &[]), [0.; 5]);
        let [ndcg, recall, mrr, hit, foil] = measure(&case, &[3, 1]);
        assert!(ndcg > 0.4 && ndcg < 0.63);
        assert_eq!([recall, mrr, hit, foil], [0.5, 0.5, 1., 1.]);
        assert_eq!(measure(&case, &[4, 5, 6, 7, 8, 1]), [0.; 5]);
    }
}
fn measure(c: &Case, hits: &[usize]) -> [f64; 5] {
    let rank = |id| {
        hits.iter()
            .take(5)
            .position(|&x| x == id)
            .map(|i| (i + 1) as f64)
    };
    let gain = |id| rank(id).map_or(0., |r| 1. / (r + 1.).log2());
    let d = rank(c.decision);
    let b = rank(c.context);
    let present = |r: Option<f64>| if r.is_some() { 1. } else { 0. };
    [
        (7. * gain(c.decision) + 3. * gain(c.context)) / (7. + 3. / 3f64.log2()),
        (present(d) + present(b)) / 2.,
        d.into_iter().chain(b).map(|r| 1. / r).fold(0., f64::max),
        present(d),
        present(rank(c.foil)),
    ]
}

fn main() {
    let root = std::env::current_dir().unwrap().join("data");
    assert_eq!(
        std::env::var_os("AKASHA_DATA").as_deref(),
        Some(root.as_os_str())
    );
    assert!(root.join("cortex/graph.sqlite3").is_file());
    let mut args = std::env::args().skip(1).peekable();
    let bilingual = args.next_if(|arg| arg == "--bilingual").is_some();
    let args: Vec<_> = args.collect();
    let score = |views| score(views, bilingual);
    if args.is_empty() {
        score(None);
        return;
    }
    if args == ["labeled"] {
        assert_eq!(
            cli(&["inspect"], r#"{"aggregate":"structure"}"#)[0]["version"],
            2
        );
        score(Some(0));
        let changes: Vec<_> = cases(bilingual).iter().flat_map(labeled_routes).collect();
        cli(
            &["mutate"],
            &json!({"base":2,"changes":changes}).to_string(),
        );
        score(None);
        return;
    }
    assert_eq!(args, ["replay"]);
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    let batches: Vec<serde_json::Value> = input
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let initial = cli(&["inspect"], r#"{"aggregate":"structure"}"#)[0]["version"]
        .as_u64()
        .unwrap();
    assert!(matches!(initial, 1 | 2));
    validate(&batches, initial);
    score(Some(0));
    for (i, batch) in batches.iter().enumerate() {
        if !batch["changes"].as_array().unwrap().is_empty() {
            cli(&["mutate"], &batch.to_string());
        }
        score(Some(10 * (i + 1)));
    }
}

fn validate(batches: &[serde_json::Value], mut expected: u64) {
    assert!(!batches.is_empty());

    for batch in batches {
        assert_eq!(batch["base"], expected);
        let changes = batch["changes"].as_array().unwrap();
        assert!(changes.len() <= 10);
        assert!(
            changes
                .iter()
                .all(|x| x["op"] == "weight" || x["op"] == "link")
        );
        if !changes.is_empty() {
            expected += 1;
        }
    }
}

#[test]
fn skips_are_not_generations() {
    validate(
        &[
            json!({"base":2,"changes":[]}),
            json!({"base":2,"changes":[{"op":"weight"}]}),
            json!({"base":3,"changes":[]}),
        ],
        2,
    );
    validate(&[json!({"base":1,"changes":[]})], 1);
}
#[test]
#[should_panic]
fn cannot_replay_a_fragment_edit() {
    validate(&[json!({"base":2,"changes":[{"op":"remove"}]})], 2);
}

fn cases(bilingual: bool) -> Vec<Case> {
    serde_json::from_str(if bilingual {
        include_str!("../evaluation/bilingual/cases.json")
    } else {
        include_str!("../evaluation/cases.json")
    })
    .unwrap()
}

fn labeled_routes(c: &Case) -> [serde_json::Value; 2] {
    [(c.decision, 1.0), (c.context, 0.9)].map(|(to, weight)| {
        json!({
            "op":"link","id":format!("labeled-{}-{to}",c.anchor),
            "from":format!("m{}",c.anchor),"to":format!("m{to}"),"weight":weight
        })
    })
}

fn score(views: Option<usize>, bilingual: bool) {
    let texts: Vec<_> = if bilingual {
        include_str!("../evaluation/bilingual/memories.md")
    } else {
        include_str!("../evaluation/year.md")
    }
    .trim()
    .split("\n\n")
    .collect();
    let cases = cases(bilingual);
    let snapshot = cli(&["inspect"], r#"{"type":"memory","limit":1000}"#).remove(0);
    let version = &snapshot["version"];
    let items = snapshot["items"].as_array().unwrap();
    assert_eq!(items.len(), texts.len());
    for (i, text) in texts.iter().enumerate() {
        assert!(
            items
                .iter()
                .any(|v| v["id"] == format!("m{i}") && v["text"] == *text),
            "unexpected corpus"
        );
    }
    let ordered: Vec<_> = items.iter().map(|v| v["text"].as_str().unwrap()).collect();
    let control = akasha_cortex_recall::search::Index::new(&ordered, akasha_cortex_recall::tokens);
    for profile in ["lexical", "lexical_graph"] {
        let requests = cases
            .iter()
            .map(|c| {
                json!({
                    "version":version, "limit":5, "ids_only":true,
                    "cue":texts[c.anchor], "exclude":[format!("m{}",c.anchor)]
                })
                .to_string()
            })
            .collect::<Vec<_>>()
            .join("\n");
        let results = if profile == "lexical" {
            cases
                .iter()
                .map(|c| {
                    let anchor = format!("m{}", c.anchor);
                    let ids: Vec<_> = control
                        .rank(akasha_cortex_recall::tokens(texts[c.anchor]))
                        .into_iter()
                        .map(|i| &items[i]["id"])
                        .filter(|id| **id != anchor)
                        .take(5)
                        .collect();
                    json!({"version":version,"ids":ids})
                })
                .collect()
        } else {
            cli(&["recall"], &requests)
        };
        assert_eq!(results.len(), cases.len());
        let mut unique = BTreeSet::new();
        let mut totals = [0.; 5];
        let mut groups = BTreeMap::<&str, (usize, f64)>::new();
        let mut directions = BTreeMap::<&str, (usize, f64, usize)>::new();
        let mut detail = vec![];
        for (c, row) in cases.iter().zip(results) {
            assert_eq!(row["version"], *version);
            let ids: Vec<usize> = row["ids"]
                .as_array()
                .unwrap()
                .iter()
                .map(|id| {
                    id.as_str()
                        .unwrap()
                        .strip_prefix('m')
                        .unwrap()
                        .parse()
                        .unwrap()
                })
                .collect();
            assert!(!ids.contains(&c.anchor));
            unique.extend(ids.iter().copied());
            let scores = measure(c, &ids);
            let group = groups.entry(&c.group).or_default();
            group.0 += 1;
            group.1 += scores[0];
            if let Some(direction) = c.direction.as_deref() {
                let bucket = directions.entry(direction).or_default();
                bucket.0 += 1;
                bucket.1 += scores[0];
                bucket.2 += usize::from(ids.contains(&c.decision));
            }
            for (total, score) in totals.iter_mut().zip(scores) {
                *total += score;
            }
            detail.push(json!({"anchor":c.anchor,"ids":ids,"ndcg":scores[0]}));
        }
        let n = cases.len() as f64;
        let groups: BTreeMap<_, _> = groups
            .into_iter()
            .map(|(g, (k, sum))| (g, sum / k as f64))
            .collect();
        let [ndcg, recall, mrr, decisions, foils] = totals;
        let mut report = json!({"views":views,"profile":profile,"version":version,"cases":cases.len(),"ndcg5":ndcg/n,"recall5":recall/n,"mrr5":mrr/n,"decisions":decisions,"foils":foils,"coverage":unique.len() as f64/texts.len() as f64,"group_ndcg5":groups,"detail":detail});
        if bilingual {
            report["directions"] = json!(
                directions
                    .into_iter()
                    .map(|(key, (count, sum, hits))| (
                        key,
                        json!({"cases":count,"ndcg5":sum/count as f64,"decisions":hits})
                    ))
                    .collect::<BTreeMap<_, _>>()
            );
        }
        println!("{report}");
    }
}
#[test]
fn labeled_routes_prefer_decisions_and_omit_foils() {
    let c = Case {
        group: "test".into(),
        direction: None,
        anchor: 7,
        decision: 3,
        context: 1,
        foil: 2,
    };
    let edits = labeled_routes(&c);
    assert_eq!(edits[0]["from"], "m7");
    assert_eq!(edits[0]["to"], "m3");
    assert_eq!(edits[1]["to"], "m1");
    assert_eq!(edits[0]["weight"], 1.0);
    assert_eq!(edits[1]["weight"], 0.9);
}
#[test]
fn bilingual_cases_keep_topic_and_direction_separate() {
    let mixed = cases(true);
    assert_eq!(mixed.len(), 32);
    assert_eq!(mixed[2].direction.as_deref(), Some("ja-en"));
    assert_eq!(mixed[2].group, "direct");
    assert!(cases(false).iter().all(|c| c.direction.is_none()));
}
