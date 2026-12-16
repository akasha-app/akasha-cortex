use serde_json::Value;

#[test]
fn frozen_cases_cover_four_distinct_blocks_each() {
    let doc = include_str!("../evaluation/year.md");
    let cases: Vec<Value> = serde_json::from_str(include_str!("../evaluation/cases.json")).unwrap();
    check(doc, &cases);
}

#[test]
fn bilingual_directions_are_balanced_within_every_group() {
    let doc = include_str!("../evaluation/bilingual/memories.md");
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../evaluation/bilingual/cases.json")).unwrap();
    check(doc, &cases);
    let texts: Vec<_> = doc.trim().split("\n\n").collect();
    assert_eq!(texts.iter().filter(|t| t.is_ascii()).count(), 64);
    assert_eq!(
        texts
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        128
    );
    let mut strata = std::collections::BTreeSet::new();
    for case in cases {
        let lang = |k: &str| {
            if texts[case[k].as_u64().unwrap() as usize].is_ascii() {
                "en"
            } else {
                "ja"
            }
        };
        assert_eq!(
            case["direction"],
            format!("{}-{}", lang("anchor"), lang("decision"))
        );
        assert!(strata.insert((case["group"].to_string(), case["direction"].to_string())));
    }
}

fn check(doc: &str, cases: &[Value]) {
    let blocks = akasha_cortex_fragment::fragment("year", doc).unwrap();
    let records: Vec<_> = blocks["changes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["op"] == "add")
        .collect();
    assert_eq!(records.len(), 128);
    assert_eq!(cases.len(), 32);
    let mut ids = std::collections::BTreeSet::new();
    let mut groups = std::collections::BTreeMap::new();
    for case in cases {
        *groups
            .entry(case["group"].as_str().unwrap().to_owned())
            .or_insert(0) += 1;
        for field in ["anchor", "decision", "context", "foil"] {
            let i = case[field].as_u64().unwrap() as usize;
            assert!(ids.insert(i));
            assert_eq!(records[i]["text"], doc.trim().split("\n\n").nth(i).unwrap());
        }
    }
    assert_eq!(groups.len(), 8);
    assert!(groups.values().all(|&n| n == 4));
}
#[test]
fn matched_queries_cover_every_cross_language_target_once() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../evaluation/bilingual/cases.json")).unwrap();
    let probes: Vec<Value> =
        serde_json::from_str(include_str!("../evaluation/bilingual/probes.json")).unwrap();
    let doc = include_str!("../evaluation/bilingual/memories.md");
    let mut unique = std::collections::BTreeSet::new();
    let cross = cases
        .iter()
        .filter(|x| matches!(x["direction"].as_str(), Some("ja-en" | "en-ja")))
        .collect::<Vec<_>>();
    assert_eq!(probes.len(), 16);
    assert_eq!(probes.len(), cross.len());
    for (p, c) in probes.iter().zip(cross) {
        assert_eq!(p["anchor"], c["anchor"]);
        assert_eq!(p["target"], c["decision"]);
        for key in ["translation", "paraphrase"] {
            let cue = p[key].as_str().unwrap();
            assert_eq!(cue.is_ascii(), c["direction"] == "en-ja");
            assert!(!cue.is_empty() && !doc.contains(cue) && unique.insert(cue));
        }
    }
}
