use serde_json::{Value, json};
mod support;
#[path = "support/views.rs"]
mod views;
use std::io;
use support::cli;

#[test]
fn update_only_visible_routes() {
    let view =
        json!({"items":[{"id":"m1"},{"id":"m2"}],"links":[{"id":"old","from":"m1","to":"m2"}]});
    assert_eq!(
        edit(&view, "1>2=0", 1),
        json!({"op":"weight","id":"old","weight":0.0})
    );
    assert_eq!(edit(&view, "2>1=0.7", 1)["op"], "link");
}
#[test]
#[should_panic]
fn unrelated_edit_fails() {
    edit(
        &json!({"items":[{"id":"m1"},{"id":"m2"}],"links":[]}),
        "1>3=1",
        1,
    );
}

fn edit(view: &Value, s: &str, round: usize) -> Value {
    let (pair, w) = s.split_once('=').unwrap();
    let (a, b) = pair.split_once('>').unwrap();
    let (from, to) = (format!("m{a}"), format!("m{b}"));
    let weight: f64 = w.parse().unwrap();
    let items = view["items"].as_array().unwrap();
    assert!(from != to && (items[0]["id"] == from || items[0]["id"] == to));
    for id in [&from, &to] {
        assert!(items.iter().any(|x| x["id"] == *id));
    }
    assert!((0.0..=1.0).contains(&weight));
    if let Some(link) = view["links"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["from"] == from && x["to"] == to)
    {
        json!({"op":"weight","id":link["id"],"weight":weight})
    } else {
        assert!(weight > 0.);
        json!({"op":"link","id":format!("r{round}"),"from":from,"to":to,"weight":weight})
    }
}
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let root = std::env::current_dir().unwrap().join("data");
    assert_eq!(
        std::env::var_os("AKASHA_DATA").as_deref(),
        Some(root.as_os_str())
    );
    if args.first().is_some_and(|s| s == "init") || args == ["batch"] {
        assert!(args.len() <= 2);
        let method = args.get(1).map(String::as_str).unwrap_or("lexical");
        assert!(matches!(method, "none" | "lexical" | "hybrid" | "random"));
        let mut options = vec!["mutate", "--connect", method];
        if method == "random" {
            options.extend(["--seed", "1"]);
        }
        assert!(args == ["batch"] || !root.exists());
        let text = io::read_to_string(io::stdin()).unwrap();
        let doc = fragment::fragment("year", &text).unwrap();
        let changes: Vec<_> = doc["changes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v["op"] == "add")
            .enumerate()
            .map(|(i, x)| json!({"op":"add","id":format!("m{i}"),"text":x["text"]}))
            .collect();
        assert_eq!(changes.len(), 128);
        let batch = json!({"changes":changes}).to_string();
        if args == ["batch"] {
            println!("{batch}");
            return;
        }
        for line in cli(&options, &batch) {
            println!("{line}");
        }
        return;
    }
    if let [cmd, method] = args.as_slice()
        && cmd == "prepare"
    {
        views::prepare(method);
        return;
    }
    if let [cmd, scope] = args.as_slice()
        && cmd == "schedule"
    {
        schedule(scope);
        return;
    }
    if args.first().is_some_and(|x| x == "review") {
        review(&args[1..]);
        return;
    }
    let start: usize = args[0].parse().unwrap();
    assert!(
        start > 0 && (args.len() == 1 || args.len() == 12),
        "START [VERSION EDIT ... x10]"
    );
    let prepared = std::path::Path::new("views.json")
        .exists()
        .then(|| views::batch(start));
    let mut changes = vec![];
    let mut seen = std::collections::BTreeSet::new();
    let mut base = None;
    for i in 0..10 {
        let n = start + i;
        let v = match &prepared {
            Some(batch) => batch[i].clone(),
            None => cli(&["explore", "--seed", &n.to_string()], "").remove(0),
        };
        let version = v["version"].as_u64().unwrap();
        assert_eq!(*base.get_or_insert(version), version);
        if args.len() > 1 {
            assert_eq!(version, args[1].parse::<u64>().unwrap());
            if args[i + 2] != "-" {
                let op = edit(&v, &args[i + 2], n);
                assert!(
                    seen.insert(args[i + 2].split_once('=').unwrap().0),
                    "duplicate route"
                );
                changes.push(op);
            }
        } else {
            println!("{n} v{version}");
            for x in v["items"].as_array().unwrap() {
                println!(
                    "{} {}",
                    x["id"].as_str().unwrap(),
                    x["text"].as_str().unwrap()
                );
            }
            for x in v["links"].as_array().unwrap() {
                print!(
                    "{}>{}={:.2} ",
                    x["from"].as_str().unwrap(),
                    x["to"].as_str().unwrap(),
                    x["weight"].as_f64().unwrap()
                );
            }
            println!();
        }
    }
    if args.len() > 1 {
        let batch = json!({"base":base,"changes":changes});
        if !changes.is_empty() {
            cli(&["mutate"], &batch.to_string());
        }
        println!("{batch}");
    }
}
#[test]
fn review_window_controls_eligible_pairs() {
    let rows = vec![vec!["a", "b"], vec!["c", "d"]];
    let prior = std::collections::BTreeSet::from(["e".to_owned()]);
    assert!(eligible("view", "b", "a", &rows, &prior));
    assert!(!eligible("view", "a", "d", &rows, &prior));
    assert!(eligible("batch", "a", "d", &rows, &prior));
    assert!(!eligible("batch", "e", "a", &rows, &prior));
    assert!(eligible("history", "e", "a", &rows, &prior));
    assert!(!eligible("history", "e", "f", &rows, &prior));
}
fn eligible(
    scope: &str,
    a: &str,
    b: &str,
    rows: &[Vec<&str>],
    prior: &std::collections::BTreeSet<String>,
) -> bool {
    if scope == "view" {
        return rows
            .iter()
            .any(|row| (row[0] == a || row[0] == b) && row.contains(&a) && row.contains(&b));
    }
    [a, b].into_iter().all(|id| {
        rows.iter().any(|row| row.contains(&id)) || (scope == "history" && prior.contains(id))
    })
}

fn schedule(scope: &str) {
    assert!(matches!(scope, "view" | "batch" | "history"));
    let proposals: Vec<(String, String, f64)> = io::read_to_string(io::stdin())
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let mut prior = std::collections::BTreeSet::new();
    let mut used = std::collections::BTreeSet::new();
    for start in (1..=100).step_by(10) {
        let views = views::batch(start);
        let rows: Vec<Vec<_>> = views
            .iter()
            .map(|v| {
                v["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|item| item["id"].as_str().unwrap())
                    .collect()
            })
            .collect();
        let mut changes = vec![];
        for i in 0..10 {
            let window = if scope == "view" {
                &rows[i..=i]
            } else {
                &rows[..]
            };
            if let Some((a, b, w)) = proposals
                .iter()
                .find(|(a, b, _)| !used.contains(&(a, b)) && eligible(scope, a, b, window, &prior))
            {
                used.insert((a, b));
                changes.push(
                    json!({"op":"link","id":format!("r{}",start+i),"from":a,"to":b,"weight":w}),
                );
            }
        }
        prior.extend(rows.into_iter().flatten().map(str::to_owned));
        let batch = json!({"base":views[0]["version"],"changes":changes});
        if !changes.is_empty() {
            cli(&["mutate"], &batch.to_string());
        }
        println!("{batch}");
    }
}
#[test]
fn joint_edits_require_two_visible_endpoints_and_unique_pairs() {
    let visible = std::collections::BTreeSet::from(["m1", "m2", "m3"]);
    let links = std::collections::BTreeMap::from([(("m1", "m2"), "old")]);
    let change = joint(&visible, &links, 11, &["1>2=0", "2>3=0.9"]).unwrap();
    assert_eq!(change[0], json!({"op":"weight","id":"old","weight":0.0}));
    assert_eq!(change[1]["id"], "r12");
    for bad in [
        vec!["1>4=1"],
        vec!["1>1=1"],
        vec!["2>1=0"],
        vec!["2>1=1", "2>1=0.1"],
        vec!["1>2=NaN"],
        vec!["1>2=1"; 11],
    ] {
        assert!(joint(&visible, &links, 11, &bad).is_none());
    }
}
use std::collections::{BTreeMap, BTreeSet};
fn joint(
    visible: &BTreeSet<&str>,
    links: &BTreeMap<(&str, &str), &str>,
    start: usize,
    edits: &[&str],
) -> Option<Vec<Value>> {
    if edits.len() > 10 {
        return None;
    }
    let mut seen = BTreeSet::new();
    edits.iter().enumerate().map(|(i,edit)|{
        let (pair,w)=edit.split_once('=')?;
        let (a,b)=pair.split_once('>')?;
        let (a,b)=(format!("m{a}"),format!("m{b}"));
        let weight=w.parse::<f64>().ok()?;
        if a==b||!visible.contains(a.as_str())||!visible.contains(b.as_str())||!seen.insert(pair)||!(0.0..=1.0).contains(&weight){return None;}
        if let Some(id)=links.get(&(a.as_str(),b.as_str())){
            Some(json!({"op":"weight","id":id,"weight":weight}))
        }else{
            (weight>0.).then(||json!({"op":"link","id":format!("r{}",start+i),"from":a,"to":b,"weight":weight}))
        }
    }).collect()
}

fn review(args: &[String]) {
    let start = args[0].parse::<usize>().unwrap();
    assert!((1..=91).step_by(10).any(|n| n == start));
    let batch = views::batch(start);
    let graph = views::snapshot();
    assert_eq!(batch[0]["version"], graph.version);
    let visible: BTreeSet<_> = batch
        .iter()
        .flat_map(|v| v["items"].as_array().unwrap())
        .map(|v| v["id"].as_str().unwrap())
        .collect();
    let mut links = BTreeMap::new();
    for (id, e) in &graph.entries {
        if let graph::Data::Link {
            from, to, weight, ..
        } = &e.data
            && visible.contains(from.as_str())
            && visible.contains(to.as_str())
        {
            assert!(
                links
                    .insert((from.as_str(), to.as_str()), id.as_str())
                    .is_none()
            );
            if args.len() == 1 {
                println!("{from}>{to}={weight}");
            }
        }
    }
    if args.len() == 1 {
        println!("version {}", graph.version);
        for id in visible {
            let graph::Data::Memory { text } = &graph.entries[id].data else {
                unreachable!()
            };
            println!("{id} {text}");
        }
        return;
    }
    assert_eq!(args[1].parse::<i64>().unwrap(), graph.version);
    let changes = joint(
        &visible,
        &links,
        start,
        &args[2..].iter().map(String::as_str).collect::<Vec<_>>(),
    )
    .expect("invalid batch edits");
    let request = json!({"base":graph.version,"changes":changes});
    if !changes.is_empty() {
        cli(&["mutate"], &request.to_string());
    }
    println!("{request}");
}
