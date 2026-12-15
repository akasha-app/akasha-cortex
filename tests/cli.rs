use serde_json::{Value, json};
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn run(root: &Path, cmd: &str, input: Value, ok: bool) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_cortex"))
        .arg(cmd)
        .env("AKASHA_DATA", root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.to_string().as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.stderr.is_empty());
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.success(), ok, "{result}");
    result
}
#[test]
fn dream_can_scan_every_record_and_repair_a_miss() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    let result = run(
        path,
        "mutate",
        json!({"changes":[
 {"op":"add","id":"a","text":"Frost exhibit"},
 {"op":"add","id":"b","text":"Allow drying"},
 {"op":"add","id":"c","text":"Isolated"}]}),
        true,
    );
    assert_eq!(result["version"], 1);
    assert!(path.join("cortex/graph.sqlite3").is_file());
    let first = run(path, "inspect", json!({"limit":2}), true);
    assert_eq!(first["next"], "b");
    let rest = run(
        path,
        "inspect",
        json!({"after":first["next"],"version":1}),
        true,
    );
    assert_eq!(rest["items"][0]["id"], "c");
    let q = json!({"cue":"frost"});
    assert_eq!(
        run(path, "recall", q.clone(), true)["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    run(
        path,
        "mutate",
        json!({"base":1,"changes":[{"op":"link","id":"l","from":"a","to":"b"}]}),
        true,
    );
    let recalled = run(path, "recall", q.clone(), true);
    assert_eq!(recalled["items"][1]["via"]["link"], "l");
    assert_eq!(
        run(path, "recall", json!({"from":"a","version":2}), true)["items"][0]["id"],
        "b"
    );
    assert_eq!(
        run(path, "inspect", json!({"incident":"b"}), true)["items"][0]["id"],
        "l"
    );
    assert_eq!(
        run(path, "inspect", json!({"version":1,"after":"b"}), false)["error"],
        "stale_version"
    );
    run(
        path,
        "mutate",
        json!({"base":2,"changes":[{"op":"remove","id":"l"}]}),
        true,
    );
    let history = run(path, "inspect", json!({"history":"l"}), true);
    assert_eq!(history["items"].as_array().unwrap().len(), 2);
    assert!(history["items"][1]["entry"].is_null());
    assert_eq!(
        run(path, "recall", q, true)["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}
#[test]
fn errors_are_atomic_and_do_not_echo_payloads() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let invalid = json!({"changes":[{"op":"add","id":"a","text":"sample"},{"op":"remove","id":"missing"}],"base":0});
    assert_eq!(
        run(p, "mutate", invalid, false),
        json!({"error":"missing_entry"})
    );
    assert_eq!(run(p, "inspect", json!({}), true)["items"], json!([]));
    for op in ["inspect", "mutate", "recall"] {
        assert_eq!(
            run(p, op, json!({"unexpected":"sample"}), false),
            json!({"error":"invalid_request"})
        );
    }
    assert_eq!(
        run(Path::new("relative"), "inspect", json!({}), false)["error"],
        "invalid_root"
    );
}
#[test]
fn only_objects_can_reach_mutation() {
    let dir = tempfile::tempdir().unwrap();
    let positional = json!([null,[{"op":"add","id":"a","text":"sample"}]]);
    run(dir.path(), "mutate", positional, false);
}
#[test]
fn a_late_storage_conflict_rolls_back_the_entire_batch() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    run(
        p,
        "mutate",
        json!({"changes":[{"op":"add","id":"z","text":"old"}]}),
        true,
    );
    run(
        p,
        "mutate",
        json!({"base":1,"changes":[{"op":"remove","id":"z"}]}),
        true,
    );
    let batch = json!({"changes":[{"op":"add","id":"a","text":"first"},{"op":"add","id":"z","text":"second"}]});
    assert_eq!(run(p, "mutate", batch, false)["error"], "retired_id");
    let scan = run(p, "inspect", json!({}), true);
    assert_eq!(scan["version"], 2);
    assert_eq!(scan["items"], json!([]));
}

#[test]
fn documented_exchange_matches_the_executable() {
    let examples: Vec<Value> = include_str!("../docs/spec/memory.md")
        .split("```json\n")
        .skip(1)
        .map(|block| serde_json::from_str(block.split_once("```").unwrap().0).unwrap())
        .collect();
    let [create, cue, first, follow, second, edit] = examples.as_slice() else {
        panic!("update the documented exchange")
    };
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    assert_eq!(run(p, "mutate", create.clone(), true), json!({"version":1}));
    assert_eq!(run(p, "recall", cue.clone(), true), *first);
    assert_eq!(run(p, "recall", follow.clone(), true), *second);
    assert_eq!(run(p, "mutate", edit.clone(), true), json!({"version":2}));
    assert_eq!(
        run(p, "recall", follow.clone(), false)["error"],
        "stale_version"
    );
}

#[test]
fn skill_examples_change_the_path_without_rewriting_the_memory() {
    fn requests(skill: &str) -> Vec<Value> {
        skill
            .split("```json\n")
            .skip(1)
            .map(|s| serde_json::from_str(s.split_once("```").unwrap().0).unwrap())
            .collect()
    }
    let daily = requests(include_str!("../skills/cortex/SKILL.md"));
    let dream = requests(include_str!("../skills/cortex-dream/SKILL.md"));
    let [cue, follow, record] = daily.as_slice() else {
        panic!("update routine skill examples")
    };
    let [repair] = dream.as_slice() else {
        panic!("update dream skill examples")
    };
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    run(
        p,
        "mutate",
        json!({"changes":[
 {"op":"add","id":"proof","text":"PX-17 belongs to Frost."},
 {"op":"add","id":"show","text":"Frost uses reed stock."}]}),
        true,
    );
    assert_eq!(
        run(p, "recall", cue.clone(), true)["items"][1]["id"],
        "show"
    );
    assert_eq!(run(p, "recall", follow.clone(), true)["items"], json!([]));
    run(p, "mutate", record.clone(), true);
    let query = json!({"from":"show","exclude":["proof"]});
    let before = run(p, "recall", query.clone(), true);
    assert!(before["items"][0]["via"]["term"].is_string());
    run(p, "mutate", repair.clone(), true);
    let after = run(p, "recall", query, true);
    assert_eq!(after["items"][0]["via"]["link"], "show-dry");
    assert_eq!(after["items"][0]["id"], "dry");
    assert_eq!(after["items"][0]["rev"], 2);
}

#[test]
fn inspect_filters_before_counting_or_projecting() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    run(
        p,
        "mutate",
        json!({"changes":[{"op":"add","source":"u","text":"月","id":"a"},{"op":"add","source":"v","text":"ink","id":"b"},{"op":"link","id":"l","from":"a","to":"b"},{"op":"link","id":"n","kind":"next","from":"a","to":"b"}]}),
        true,
    );
    assert_eq!(
        run(
            p,
            "inspect",
            json!({"sources":["u","w"],"fields":["id","bytes","outgoing"]}),
            true
        )["items"],
        json!([{"id":"a","bytes":3,"outgoing":1}])
    );
    assert_eq!(
        run(
            p,
            "inspect",
            json!({"sources":[],"aggregate":"count"}),
            true
        )["count"],
        0
    );
    assert_eq!(
        run(
            p,
            "inspect",
            json!({"aggregate":"count","group_by":"type"}),
            true
        )["groups"],
        json!({"memory":2,"link":2})
    );
    run(
        p,
        "mutate",
        json!({"base":1,"changes":[{"op":"remove","id":"l"},{"op":"add","text":"spruce","id":"c"}]}),
        true,
    );
    assert_eq!(
        run(
            p,
            "inspect",
            json!({"since":1,"type":"memory","fields":["id"]}),
            true
        )["items"],
        json!([{"id":"c"}])
    );
    assert_eq!(
        run(
            p,
            "inspect",
            json!({"since":1,"changes":true,"fields":["id","type"]}),
            true
        )["items"],
        json!([{"id":"c","type":"memory"},{"id":"l","type":"retired"}])
    );
    assert_eq!(
        run(
            p,
            "inspect",
            json!({"ids":["a"],"contains":"月","fields":["id"]}),
            true
        )["items"],
        json!([{"id":"a"}])
    );
    run(p, "inspect", json!({"fields":["invalid"]}), false);
}

#[cfg(unix)]
#[test]
fn reject_redirected_store() {
    let dir = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(other.path(), dir.path().join("cortex")).unwrap();
    run(dir.path(), "inspect", json!({}), false);
    assert_eq!(other.path().read_dir().unwrap().count(), 0);
}
