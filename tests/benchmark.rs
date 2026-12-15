use serde_json::Value;

#[test]
fn frozen_cases_cover_four_distinct_blocks_each() {
    let doc = include_str!("../evaluation/year.md");
    let cases: Vec<Value> = serde_json::from_str(include_str!("../evaluation/cases.json")).unwrap();
    let blocks = fragment::fragment("year", doc).unwrap();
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
