use serde_json::{Value, json};
use std::{
    io::{self, Write},
    process::{Command, Stdio},
};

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
fn cli(args: &[&str], input: &str) -> Vec<Value> {
    let mut child = Command::new("./cortex")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success(), "{text}");
    text.lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect()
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
    if args == ["init"] {
        assert!(!root.exists());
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
        for line in cli(
            &["mutate", "--connect", "lexical"],
            &json!({"changes":changes}).to_string(),
        ) {
            println!("{line}");
        }
        return;
    }
    let start: usize = args[0].parse().unwrap();
    assert!(
        start > 0 && (args.len() == 1 || args.len() == 12),
        "START [VERSION EDIT ... x10]"
    );
    let mut changes = vec![];
    let mut seen = std::collections::BTreeSet::new();
    let mut base = None;
    for i in 0..10 {
        let n = start + i;
        let v = cli(&["explore", "--seed", &n.to_string()], "").remove(0);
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
