use serde_json::{Value, json};
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

#[test]
fn compare_rank_changes_without_disclosing_text() {
    let d = tempfile::tempdir().unwrap();
    run(
        d.path(),
        "mutate",
        json!({"changes":[{"op":"add","id":"a","text":"reef reef"},{"op":"add","id":"b","text":"reef dive ocean"},{"op":"add","id":"c","text":"dry"},{"op":"link","id":"l","from":"a","to":"c"}]}),
        true,
    );
    let q = json!({"query":"reef","limit":2,"ids_only":true,"baseline":["b","a"]});
    let r = run(d.path(), "recall", q, true);
    assert_eq!(r["ids"], json!(["a", "c"]));
    assert_eq!(r["removed"], json!(["b"]));
    assert_eq!(r["moved"][0]["to"], 1);
    assert!(r.get("items").is_none());
}

fn run(root: &Path, cmd: &str, input: Value, ok: bool) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_akasha-cortex"))
        .arg(cmd)
        .env("AKASHA_DIR", root)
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
/// The version a change or a further page is based on.
fn now(root: &Path) -> Value {
    run(root, "inspect", json!({"ids":[]}), true)["version"].clone()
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
    assert_eq!(result["version"], now(path));
    let first = run(path, "inspect", json!({"limit":2}), true);
    assert_eq!(first["next"], "b");
    let rest = run(
        path,
        "inspect",
        json!({"after":first["next"],"version":now(path)}),
        true,
    );
    assert_eq!(rest["items"][0]["id"], "c");
    let q = json!({"query":"frost"});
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
        json!({"base":now(path),"changes":[{"op":"link","id":"l","from":"a","to":"b"}]}),
        true,
    );
    let recalled = run(path, "recall", q.clone(), true);
    assert_eq!(recalled["items"][1]["via"]["link"], "l");
    assert_eq!(
        run(
            path,
            "recall",
            json!({"from":"a","version":now(path)}),
            true
        )["items"][0]["id"],
        "b"
    );
    assert_eq!(
        run(path, "inspect", json!({"incident":"b"}), true)["items"][0]["id"],
        "l"
    );
    assert_eq!(
        run(
            path,
            "inspect",
            json!({"version":first["version"],"after":"b"}),
            false
        )["error"]["code"],
        "stale_version"
    );
    run(
        path,
        "mutate",
        json!({"base":now(path),"changes":[{"op":"remove","id":"l"}]}),
        true,
    );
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
    let invalid = json!({"changes":[{"op":"add","id":"a","text":"sample"},{"op":"remove","id":"missing"}],"base":now(p)});
    assert_eq!(
        run(p, "mutate", invalid, false)["error"]["code"],
        "missing_entry"
    );
    assert_eq!(run(p, "inspect", json!({}), true)["items"], json!([]));
    for op in ["inspect", "mutate", "recall"] {
        assert_eq!(
            run(p, op, json!({"unexpected":"sample"}), false)["error"]["code"],
            "malformed_request"
        );
    }
    assert_eq!(
        run(Path::new("relative"), "inspect", json!({}), false)["error"]["code"],
        "invalid_configuration"
    );
}
#[test]
fn only_objects_can_reach_mutation() {
    let dir = tempfile::tempdir().unwrap();
    let positional = json!([null,[{"op":"add","id":"a","text":"sample"}]]);
    run(dir.path(), "mutate", positional, false);
}
#[test]
fn a_retired_id_refuses_the_entire_batch() {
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
        json!({"base":now(p),"changes":[{"op":"remove","id":"z"}]}),
        true,
    );
    let batch = json!({"changes":[{"op":"add","id":"a","text":"first"},{"op":"add","id":"z","text":"second"}]});
    assert_eq!(
        run(p, "mutate", batch, false)["error"]["code"],
        "retired_id"
    );
    let scan = run(p, "inspect", json!({}), true);
    assert_eq!(scan["items"], json!([]));
}

#[test]
fn documented_exchange_matches_the_executable() {
    let examples: Vec<Value> = include_str!("../docs/spec/memory.md")
        .split("```json\n")
        .skip(1)
        .map(|block| serde_json::from_str(block.split_once("```").unwrap().0).unwrap())
        .collect();
    let [
        create,
        cue,
        first,
        follow,
        second,
        pinned,
        edit,
        find,
        found,
        erase,
        erased,
    ] = examples.as_slice()
    else {
        panic!("update the documented exchange")
    };
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    // The document shows invented versions. Put the real one in their place.
    let shown = |documented: &Value, example: &Value, real: &Value| -> Value {
        let text = example.to_string();
        let version = documented["version"].to_string();
        serde_json::from_str(&text.replace(&version, &real.to_string())).unwrap()
    };
    let version = run(p, "mutate", create.clone(), true)["version"].clone();
    let before = |example: &Value| shown(first, example, &version);
    assert_eq!(run(p, "recall", cue.clone(), true), before(first));
    let follow = before(follow);
    assert_eq!(run(p, "recall", follow.clone(), true), before(second));
    assert_eq!(run(p, "inspect", pinned.clone(), true)["items"], json!([]));
    let version = run(p, "mutate", before(edit), true)["version"].clone();
    assert_eq!(
        run(p, "recall", follow, false)["error"]["code"],
        "stale_version"
    );
    assert_eq!(
        run(p, "erase", find.clone(), true),
        shown(found, found, &version)
    );
    let gone = run(p, "erase", erase.clone(), true);
    assert_eq!(gone, shown(erased, erased, &gone["version"]));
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
    let daily = requests(include_str!("../skills/akasha-cortex/SKILL.md"));
    let dream = requests(include_str!("../skills/akasha-cortex-dream/SKILL.md"));
    let [cue, follow, pinned, record] = daily.as_slice() else {
        panic!("update routine skill examples")
    };
    let [repair, tidy] = dream.as_slice() else {
        panic!("update dream skill examples")
    };
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let current = |request: &Value, field: &str| {
        let mut request = request.clone();
        assert!(request[field].is_string());
        request[field] = now(p);
        request
    };
    run(
        p,
        "mutate",
        json!({"changes":[
 {"op":"add","id":"proof","text":"PX-17 belongs to Frost."},
 {"op":"add","id":"show","text":"Frost uses reed stock."}]}),
        true,
    );
    assert_eq!(
        run(p, "recall", cue.clone(), true)["items"][0]["id"],
        "proof"
    );
    assert_eq!(
        run(p, "recall", current(follow, "version"), true)["items"],
        json!([])
    );
    assert_eq!(run(p, "inspect", pinned.clone(), true)["items"], json!([]));
    run(p, "mutate", record.clone(), true);
    let query = json!({"from":"show","exclude":["proof"]});
    let before = run(p, "recall", query.clone(), true);
    assert!(before["items"][0]["via"]["term"].is_string());
    run(p, "mutate", current(repair, "base"), true);
    let after = run(p, "recall", query, true);
    assert_eq!(after["items"][0]["via"]["link"], "show-dry");
    assert_eq!(after["items"][0]["id"], "dry");
    run(
        p,
        "mutate",
        json!({"changes":[
 {"op":"add","id":"dry-again","text":"Reed stock with two coats needs two nights."},
 {"op":"link","id":"proof-dry","from":"proof","to":"dry-again"}]}),
        true,
    );
    run(p, "mutate", current(tidy, "base"), true);
    let kept = run(p, "inspect", json!({"incident":"dry"}), true);
    assert_eq!(
        kept["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| &l["id"])
            .collect::<Vec<_>>(),
        ["proof-dry", "show-dry"]
    );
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
fn lines(p: &Path, cmd: &str, qs: Vec<Value>) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_akasha-cortex"))
        .arg(cmd)
        .env("AKASHA_DIR", p)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for q in qs {
        writeln!(stdin, "{q}").unwrap();
    }
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    serde_json::Deserializer::from_slice(&output.stdout)
        .into_iter()
        .collect::<Result<_, _>>()
        .unwrap()
}
#[test]
fn stream_pages_and_compare_associations() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    run(
        p,
        "mutate",
        json!({"changes":[
        {"op":"add","id":"a","text":"Frost"},
        {"op":"add","id":"b","text":"Frost catalog"},
        {"op":"add","id":"c","text":"Dry overnight"},
        {"op":"add","id":"d","text":"unrelated"},
        {"op":"link","from":"a","to":"c","weight":0.1,"id":"l1"},
        {"op":"link","from":"a","to":"c","id":"l2"},
        {"op":"link","from":"a","to":"d","id":"l3","kind":"next"},
        {"op":"link","from":"a","to":"d","id":"l4","weight":0.0},
        {"op":"link","from":"d","to":"a","id":"l5"}
        ]}),
        true,
    );
    let pages = lines(
        p,
        "inspect",
        vec![json!({"stream":true,"limit":2,"type":"memory","fields":["id"]})],
    );
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0]["next"], "b");
    assert!(pages[1]["next"].is_null());
    let rs = lines(
        p,
        "recall",
        vec![
            json!({"query":"Frost","ids_only":true}),
            json!({"query":"Frost"}),
            json!({"query":"Frost","exclude":["a"],"ids_only":true}),
        ],
    );
    assert_eq!(rs[0]["ids"], json!(["a", "c", "b"]));
    assert_eq!(rs[1]["items"][1]["via"]["link"], "l2");
    assert_eq!(rs[2]["ids"], json!(["c", "b"]));
}
#[cfg(feature = "local-search")]
#[test]
#[ignore = "requires IPADIC, multilingual E5 and ONNX Runtime"]
fn recall_with_local_resources() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    run(
        p,
        "mutate",
        json!({"changes":[
        {"op":"add","id":"shipping","text":"配送コストを削減する"},
        {"op":"add","id":"rush","text":"特急配送は費用より速度を優先"},
        {"op":"add","id":"job","text":"PX-17 Frost"},
        {"op":"add","id":"catalog","text":"Frost catalog"},
        {"op":"add","id":"dry","text":"Allow overnight drying."},
        {"op":"add","id":"parcel","text":"先週荷物を送った"},
        {"op":"link","id":"edge","from":"job","to":"dry"}
        ]}),
        true,
    );
    let joint = explore(p, &["--batch", "--seed", "1"], true);
    let mut ids: Vec<_> = joint["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_str().unwrap())
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, ["catalog", "dry", "job", "parcel", "rush", "shipping"]);
    assert_eq!(joint["links"].as_array().unwrap().len(), 1);
    let neighbors = explore(p, &["--from", "shipping"], true);
    assert_eq!(neighbors["items"][0]["id"], "shipping");
    assert!(neighbors["items"].as_array().unwrap().len() > 1);
    let qs = ["送料を抑えたい", "PX-17 Frost", "lower shipping expenses"]
        .map(|cue| json!({"query":cue,"limit":2,"ids_only":true}));
    let rs = lines(p, "recall", qs.into());
    assert_eq!(rs[0]["ids"][0], "shipping");
    assert_eq!(rs[1]["ids"], json!(["job", "dry"]));
    assert_eq!(rs[2]["ids"][0], "shipping");
}
fn explore(p: &Path, args: &[&str], ok: bool) -> Value {
    let o = Command::new(env!("CARGO_BIN_EXE_akasha-cortex"))
        .env("AKASHA_DIR", p)
        .arg("explore")
        .args(args)
        .output()
        .unwrap();
    let result: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.success(), ok, "{result}");
    result
}
#[test]
fn explore_mixes_incident_edges_and_unconnected_hits_in_scope() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let empty = explore(p, &[], true);
    assert_eq!(
        empty,
        json!({"version":now(p),"items":[],"links":[],"limited":false})
    );
    run(
        p,
        "mutate",
        json!({"changes":[
        {"op":"add","id":"job","text":"Frost proofs","source":"s"},
        {"op":"add","id":"dry","text":"Wait overnight","source":"s"},
        {"op":"add","id":"other","text":"Frost catalog","source":"s"},
        {"op":"add","id":"hidden","text":"Frost proofs","source":"t"},
        {"op":"link","id":"in","from":"dry","to":"job","source":"s"},
        {"op":"link","id":"out","from":"job","to":"dry","source":"s","weight":0.2},
        {"op":"link","id":"secret","from":"hidden","to":"job","source":"t"}
        ]}),
        true,
    );
    let r = explore(
        p,
        &[
            "--from",
            "job",
            "--source",
            "s",
            "--limit",
            "3",
            "--version",
            now(p).as_str().unwrap(),
        ],
        true,
    );
    assert_eq!(r["version"], now(p));
    assert_eq!(r["limited"], false);
    assert_eq!(
        r["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["job", "dry", "other"]
    );
    assert_eq!(r["links"].as_array().unwrap().len(), 2);
    assert_eq!(r["links"][0]["from"], "dry");
    assert_eq!(r["links"][1]["weight"], 0.2);
    let r = explore(p, &["--from", "job", "--limit", "1"], true);
    assert_eq!(r["items"].as_array().unwrap().len(), 1);
    assert_eq!(r["links"], json!([]));
    assert_eq!(r["limited"], true);
    assert_eq!(
        explore(p, &["--source", "t"], true)["items"][0]["id"],
        "hidden"
    );
    run(p, "inspect", json!({"focus":true}), false);
    let file = p.join("scope.json");
    std::fs::write(&file, r#"["s","t"]"#).unwrap();
    assert_eq!(
        explore(
            p,
            &["--from", "job", "--sources-from", file.to_str().unwrap()],
            true
        )["items"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    std::fs::write(&file, "[]").unwrap();
    assert_eq!(
        explore(p, &["--sources-from", file.to_str().unwrap()], true)["items"],
        json!([])
    );
    for args in [
        &["--from", "in"][..],
        &["--from", "job", "--version", "0"],
        &["--from", "job", "--source", "t"],
        &["--limit", "0"],
        &["--from"],
        &["--limit", "2", "--limit", "3"],
        &["--unknown"],
        &["--from", "--limit", "3"],
    ] {
        explore(p, args, false);
    }
}
#[test]
fn explore_bounds_serialized_output_even_for_large_unicode_and_parallel_edges() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    run(
        p,
        "mutate",
        json!({"changes":[{"op":"add","id":"a","text":"雪\n".repeat(20000)},{"op":"add","id":"b","text":"snow"},{"op":"link","id":"l","kind":"n".repeat(20000),"from":"a","to":"b"}]}),
        true,
    );
    let r = explore(p, &["--from", "a"], true);
    assert!(r.to_string().len() < 16384);
    assert_eq!(r["items"][0]["id"], "a");
    assert_eq!(r["items"][0]["truncated"], true);
    assert_eq!(r["limited"], true);
    assert_eq!(r["links"], json!([]));
}
#[test]
fn repeated_explore_observes_new_edges_without_replaying_the_previous_pass() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    run(
        p,
        "mutate",
        json!({"changes":[
        {"op":"add","id":"job","source":"paper","text":"Frost coated proofs"},
        {"op":"add","id":"dry","source":"paper","text":"Dry coated proofs overnight"},
        {"op":"add","id":"note","source":"paper","text":"Frost gallery"},
        {"op":"add","id":"draft","source":"paper","text":"Only a draft"},
        {"op":"link","id":"order","source":"paper","kind":"next","from":"job","to":"draft"}
        ]}),
        true,
    );
    let first = explore(
        p,
        &["--from", "job", "--source", "paper", "--limit", "3"],
        true,
    );
    assert_eq!(first["items"][1]["id"], "draft");
    assert_eq!(first["items"][2]["id"], "dry");
    let edit = json!({"base":first["version"],"changes":[{"op":"link","id":"rule","source":"paper","from":"job","to":"dry"}]});
    run(p, "mutate", edit.clone(), true);
    assert_eq!(
        run(p, "mutate", edit, false)["error"]["code"],
        "stale_version"
    );
    let second = explore(p, &["--from", "dry", "--source", "paper"], true);
    assert_eq!(second["links"][0]["id"], "rule");
    run(
        p,
        "mutate",
        json!({"base":second["version"],"changes":[{"op":"weight","id":"rule","weight":0.0}]}),
        true,
    );
    let third = explore(p, &["--from", "dry", "--source", "paper"], true);
    assert_eq!(third["links"][0]["weight"], 0.0);
    assert_eq!(third["items"][0], second["items"][0]);
}
#[test]
fn dream_checkpoints_surface_both_recoveries_and_regressions() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let cases = [
        ("Frost dispatch", "dry"),
        ("Frost index", "catalog"),
        ("Reed", "reed"),
    ];
    let evaluate = || {
        let requests = cases
            .iter()
            .map(|(cue, _)| json!({"query":cue,"limit":2,"ids_only":true}))
            .collect();
        let rows = lines(p, "recall", requests);
        assert_eq!(rows.len(), cases.len());
        rows.iter()
            .zip(cases)
            .map(|(row, (_, expected))| {
                row["ids"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|id| id == expected)
            })
            .collect::<Vec<_>>()
    };
    run(
        p,
        "mutate",
        json!({"changes":[
        {"op":"add","id":"job","text":"Frost"},
        {"op":"add","id":"catalog","text":"Frost catalog"},
        {"op":"add","id":"dry","text":"Allow overnight drying."},
        {"op":"add","id":"reed","text":"Reed stock"}
        ]}),
        true,
    );
    let baseline = evaluate();
    assert_eq!(baseline, [false, true, true]);
    run(
        p,
        "mutate",
        json!({"base":now(p),"changes":[{"op":"link","id":"broad","from":"job","to":"dry"}]}),
        true,
    );
    let broad = evaluate();
    assert_eq!(broad, [true, false, true]);
    run(
        p,
        "mutate",
        json!({"base":now(p),"changes":[
        {"op":"remove","id":"broad"},
        {"op":"add","id":"handover","text":"Frost dispatch"},
        {"op":"link","id":"specific","from":"handover","to":"dry"}
        ]}),
        true,
    );
    assert_eq!(evaluate(), [true, true, true]);
}
#[test]
fn structure_distinguishes_selective_routes_from_a_shared_hub() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let q = json!({"aggregate":"structure"});
    let empty = run(p, "inspect", q.clone(), true);
    assert!(empty["effective_bits"].is_null() && empty["mean_disparity"].is_null());
    run(
        p,
        "mutate",
        json!({"changes":[
        {"op":"add","id":"a","text":"Ink"},{"op":"add","id":"b","text":"Paper"},{"op":"add","id":"x","text":"Sample"},{"op":"add","id":"y","text":"Show"},{"op":"add","id":"z","text":"Proof"},
        {"op":"link","id":"ax","from":"a","to":"x","weight":0.9},
        {"op":"link","id":"ax2","from":"a","to":"x","weight":0.1},
        {"op":"link","id":"ay","from":"a","to":"y","weight":0.1},
        {"op":"link","id":"bx","from":"b","to":"x","weight":0.9},
        {"op":"link","id":"by","from":"b","to":"y","weight":0.1},
        {"op":"link","id":"zz","from":"z","to":"z"},
        {"op":"link","id":"xy","from":"x","to":"y","kind":"next"},
        {"op":"link","id":"yz","from":"y","to":"z","weight":0.0}
        ]}),
        true,
    );
    let hub = run(p, "inspect", q.clone(), true);
    assert_eq!(hub["pairs"], 4);
    assert_eq!(hub["isolated"], 1);
    assert_eq!(hub["branching"], 2);
    assert!(hub["effective_bits"].as_f64().unwrap().abs() < 1e-10);
    run(
        p,
        "mutate",
        json!({"base":now(p),"changes":[{"op":"weight","id":"bx","weight":0.1},{"op":"weight","id":"by","weight":0.9}]}),
        true,
    );
    let r = run(p, "inspect", q, true);
    assert!((r["effective_bits"].as_f64().unwrap() - 0.531).abs() < 0.001);
    assert!((r["mean_disparity"].as_f64().unwrap() - 0.82).abs() < 1e-10);
    assert_eq!(r["mean_disparity"], hub["mean_disparity"]);
    assert_eq!(r["max_destination_share"], 0.5);
    assert!(!r.to_string().contains("Ink"));
    run(
        p,
        "inspect",
        json!({"aggregate":"structure","limit":3}),
        false,
    );
}
#[test]
fn joint_exploration_is_scoped_repeatable_and_includes_cross_links() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let mut changes: Vec<_> = (0..13)
        .map(|i| json!({"op":"add","id":format!("n{i}"),"source":"s","text":"shared"}))
        .collect();
    changes.extend([
        json!({"op":"add","id":"hidden","text":"shared","source":"t"}),
        json!({"op":"link","id":"edge","from":"n1","to":"n2","source":"s"}),
        json!({"op":"link","id":"secret","from":"n2","to":"n1","source":"t"}),
    ]);
    run(p, "mutate", json!({"changes":changes}), true);
    let args = ["--batch", "--source", "s", "--seed", "1", "--limit", "1"];
    let a = explore(p, &args, true);
    assert_eq!(a, explore(p, &args, true));
    assert_eq!(a["items"].as_array().unwrap().len(), 10);
    let b = explore(p, &[&args[..], &["--offset", "10"]].concat(), true);
    assert_eq!(b["items"].as_array().unwrap().len(), 3);
    let ids: std::collections::BTreeSet<_> = [&a, &b]
        .into_iter()
        .flat_map(|x| x["items"].as_array().unwrap())
        .map(|x| x["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids.len(), 13);
    assert!(!ids.contains("hidden"));
    let all = explore(
        p,
        &["--batch", "--source", "s", "--seed", "1", "--limit", "13"],
        true,
    );
    assert_eq!(all["items"].as_array().unwrap().len(), 13);
    assert_eq!(all["links"].as_array().unwrap().len(), 1);
    assert_eq!(all["links"][0]["id"], "edge");
    for bad in [
        vec!["--batch", "--from", "n1"],
        vec!["--offset", "1"],
        vec!["--batch", "--offset", "10"],
        vec!["--batch", "--batch"],
    ] {
        explore(p, &bad, false);
    }
    explore(p, &["--batch", "--version", "2"], false);
}
#[test]
fn joint_exploration_bounds_long_text_and_returns_only_visible_links() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let mut changes: Vec<_> = (0..100)
        .map(|i| json!({"op":"add","id":format!("n{i}"),"text":"日".repeat(800)}))
        .collect();
    changes.extend(
        (1..100)
            .map(|i| json!({"op":"link","id":format!("e{i}"),"from":"n0","to":format!("n{i}")})),
    );
    run(p, "mutate", json!({"changes":changes}), true);
    let r = explore(p, &["--batch", "--seed", "1", "--limit", "100"], true);
    assert!(r.to_string().len() < 160 * 1024);
    assert_eq!(r["limited"], true);
    let ids: std::collections::BTreeSet<_> = r["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["id"].as_str().unwrap())
        .collect();
    assert!(ids.len() >= 10 && ids.len() < 100);
    assert!(r["links"].as_array().unwrap().iter().all(|e| {
        ["from", "to"]
            .iter()
            .all(|k| ids.contains(e[*k].as_str().unwrap_or("")))
    }));
    assert_eq!(
        explore(p, &["--batch", "--seed", "1", "--offset", "100"], true)["items"],
        json!([])
    );
}
#[test]
fn retrieval_names_and_exploration_options_are_unambiguous() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    run(
        p,
        "mutate",
        json!({"changes":[{"op":"add","id":"a","text":"reef"}]}),
        true,
    );
    for profile in ["classic", "lexical_graph", "semantic", "dense", "graph"] {
        assert_eq!(
            run(
                p,
                "recall",
                json!({"query":"reef","profile":profile}),
                false
            )["error"]["code"],
            "malformed_request"
        );
    }
    for args in [vec!["--no-random"], vec!["--dense"], vec!["--semantic"]] {
        assert_eq!(
            explore(p, &args, false)["error"]["code"],
            "malformed_request"
        );
    }
}

#[test]
fn version_does_not_require_a_store() {
    let output = Command::new(env!("CARGO_BIN_EXE_akasha-cortex"))
        .env("AKASHA_DIR", "relative")
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        output.stdout,
        concat!("akasha-cortex ", env!("CARGO_PKG_VERSION"), "\n").as_bytes()
    );
}

#[cfg(feature = "local-search")]
#[test]
fn installed_model_is_detected_without_a_runtime_path() {
    let d = tempfile::tempdir().unwrap();
    let model = d
        .path()
        .join("cortex/cache/models/multilingual-e5-small-int8");
    let query = || {
        let mut child = Command::new(env!("CARGO_BIN_EXE_akasha-cortex"))
            .env("AKASHA_DIR", d.path())
            .env_remove("CORTEX_MODEL")
            .env_remove("ORT_DYLIB_PATH")
            .env_remove("CORTEX_IPADIC")
            .arg("recall")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(br#"{"query":"Frost"}"#)
            .unwrap();
        child.wait_with_output().unwrap()
    };
    assert!(query().status.success());
    std::fs::create_dir_all(model).unwrap();
    let result = query();
    assert!(!result.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&result.stdout).unwrap()["error"]["code"],
        "model_error"
    );
}

#[test]
fn pinned_memories_are_read_without_a_cue() {
    let d = tempfile::tempdir().unwrap();
    run(
        d.path(),
        "mutate",
        json!({"changes":[
 {"op":"add","id":"rule","text":"Answer briefly.","pinned":true},
 {"op":"add","id":"dry","text":"Allow drying."},
 {"op":"link","id":"l","from":"rule","to":"dry"}]}),
        true,
    );
    let pinned = |fields: Value| {
        run(
            d.path(),
            "inspect",
            json!({"pinned":true,"fields":fields}),
            true,
        )["items"]
            .clone()
    };
    assert_eq!(
        pinned(json!(["id", "text"])),
        json!([{"id":"rule","text":"Answer briefly."}])
    );
    run(
        d.path(),
        "mutate",
        json!({"base":now(d.path()),"changes":[{"op":"pin","id":"rule","pinned":false},{"op":"pin","id":"dry","pinned":true}]}),
        true,
    );
    assert_eq!(pinned(json!(["id"])), json!([{"id":"dry"}]));
    let links = run(d.path(), "inspect", json!({"incident":"rule"}), true);
    assert_eq!(links["items"][0]["id"], "l");
}

#[test]
fn correcting_a_pinned_memory_keeps_it_pinned() {
    let d = tempfile::tempdir().unwrap();
    run(
        d.path(),
        "mutate",
        json!({"changes":[{"op":"add","id":"rule","text":"Answer briefly.","pinned":true}]}),
        true,
    );
    run(
        d.path(),
        "mutate",
        json!({"base":now(d.path()),"changes":[{"op":"replace","id":"rule","text":"Answer in one line."}]}),
        true,
    );
    let read = run(d.path(), "inspect", json!({"pinned":true}), true);
    assert_eq!(read["items"][0]["text"], "Answer in one line.");
    run(
        d.path(),
        "mutate",
        json!({"base":now(d.path()),"changes":[{"op":"replace","id":"rule","text":"Whatever.","pinned":false}]}),
        true,
    );
    let read = run(d.path(), "inspect", json!({"pinned":true}), true);
    assert_eq!(read["items"], json!([]));
}

#[test]
fn only_a_current_memory_can_be_pinned() {
    let d = tempfile::tempdir().unwrap();
    run(
        d.path(),
        "mutate",
        json!({"changes":[
 {"op":"add","id":"a","text":"Frost"},
 {"op":"add","id":"b","text":"Paper"},
 {"op":"link","id":"l","from":"a","to":"b"}]}),
        true,
    );
    for id in ["l", "missing"] {
        let failed = run(
            d.path(),
            "mutate",
            json!({"base":now(d.path()),"changes":[{"op":"pin","id":id,"pinned":true}]}),
            false,
        );
        assert_eq!(failed["error"]["code"], "missing_memory");
    }
}

#[test]
fn explore_tells_which_memories_are_pinned() {
    let d = tempfile::tempdir().unwrap();
    run(
        d.path(),
        "mutate",
        json!({"changes":[
 {"op":"add","id":"rule","text":"Answer briefly.","pinned":true},
 {"op":"add","id":"dry","text":"Reed stock dries overnight."},
 {"op":"link","id":"l","from":"dry","to":"rule"}]}),
        true,
    );
    for args in [&["--batch"][..], &["--from", "dry"]] {
        let seen = explore(d.path(), args, true);
        let pinned: std::collections::BTreeMap<_, _> = seen["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| (item["id"].as_str().unwrap(), item.get("pinned")))
            .collect();
        assert_eq!(pinned, [("dry", None), ("rule", Some(&json!(true)))].into());
    }
}

#[test]
fn rewording_a_memory_keeps_its_source_pin_and_links() {
    let d = tempfile::tempdir().unwrap();
    run(
        d.path(),
        "mutate",
        json!({"changes":[
 {"op":"add","id":"dry","text":"Reed dry overnight","source":"s1","pinned":true},
 {"op":"add","id":"show","text":"Frost"},
 {"op":"link","id":"in","from":"show","to":"dry","weight":0.5},
 {"op":"link","id":"out","from":"dry","to":"show"}]}),
        true,
    );
    let links = || run(d.path(), "inspect", json!({"incident":"dry"}), true)["items"].clone();
    let before = links();
    run(
        d.path(),
        "mutate",
        json!({"base":now(d.path()),"changes":[{"op":"reword","id":"dry","text":"Reed stock needs overnight drying."}]}),
        true,
    );
    assert_eq!(
        run(d.path(), "inspect", json!({"id":"dry"}), true)["items"],
        json!([{"id":"dry","type":"memory","source":"s1","pinned":true,
 "text":"Reed stock needs overnight drying."}])
    );
    assert_eq!(links(), before);
}

#[test]
fn merging_a_duplicate_moves_its_links_to_the_memory_that_stays() {
    let d = tempfile::tempdir().unwrap();
    run(
        d.path(),
        "mutate",
        json!({"changes":[
 {"op":"add","id":"dry","text":"Reed stock dries overnight.","source":"s1"},
 {"op":"add","id":"copy","text":"Reed dries overnight","source":"s2"},
 {"op":"add","id":"show","text":"Frost"},
 {"op":"add","id":"ship","text":"Shipping"},
 {"op":"link","id":"in","from":"show","to":"copy","weight":0.5},
 {"op":"link","id":"out","from":"copy","to":"ship","kind":"affects"},
 {"op":"link","id":"between","from":"dry","to":"copy"},
 {"op":"link","id":"order","from":"copy","to":"show","kind":"next"}]}),
        true,
    );
    run(
        d.path(),
        "mutate",
        json!({"base":now(d.path()),"changes":[{"op":"merge","id":"copy","into":"dry"}]}),
        true,
    );
    assert_eq!(
        run(
            d.path(),
            "inspect",
            json!({"type":"memory","fields":["id","text","source"]}),
            true
        )["items"],
        json!([{"id":"dry","text":"Reed stock dries overnight.","source":"s1"},
 {"id":"ship","text":"Shipping"},{"id":"show","text":"Frost"}])
    );
    assert_eq!(
        run(d.path(), "inspect", json!({"type":"link"}), true)["items"],
        json!([
 {"id":"in","type":"link","from":"show","to":"dry","kind":"related","weight":0.5},
 {"id":"out","type":"link","from":"dry","to":"ship","kind":"affects","weight":1.0}])
    );
}

#[test]
fn merging_keeps_the_stronger_of_two_equal_links() {
    for (kept, moved) in [(0.2, 0.9), (0.9, 0.2)] {
        let d = tempfile::tempdir().unwrap();
        run(
            d.path(),
            "mutate",
            json!({"changes":[
 {"op":"add","id":"dry","text":"Reed"},
 {"op":"add","id":"copy","text":"Reed"},
 {"op":"add","id":"show","text":"Frost"},
 {"op":"link","id":"a","from":"show","to":"dry","weight":kept},
 {"op":"link","id":"b","from":"show","to":"copy","weight":moved},
 {"op":"link","id":"c","from":"show","to":"copy","kind":"affects","weight":0.1}]}),
            true,
        );
        run(
            d.path(),
            "mutate",
            json!({"base":now(d.path()),"changes":[{"op":"merge","id":"copy","into":"dry"}]}),
            true,
        );
        let links = run(
            d.path(),
            "inspect",
            json!({"type":"link","fields":["kind","weight","to"]}),
            true,
        )["items"]
            .clone();
        let mut links = links.as_array().unwrap().clone();
        links.sort_by_key(|l| l["kind"].to_string());
        assert_eq!(
            json!(links),
            json!([{"kind":"affects","weight":0.1,"to":"dry"},{"kind":"related","weight":0.9,"to":"dry"}])
        );
    }
}

#[test]
fn merging_keeps_the_sources_of_both_memories() {
    for (kept, duplicate, source, sources) in [
        (Some("s1"), Some("s2"), json!("s1"), json!(["s1", "s2"])),
        (Some("s2"), Some("s1"), json!("s2"), json!(["s1", "s2"])),
        (Some("s1"), Some("s1"), json!("s1"), Value::Null),
        (None, Some("s2"), json!("s2"), Value::Null),
        (Some("s1"), None, json!("s1"), Value::Null),
        (None, None, Value::Null, Value::Null),
    ] {
        let d = tempfile::tempdir().unwrap();
        run(
            d.path(),
            "mutate",
            json!({"changes":[
 {"op":"add","id":"dry","text":"Reed","source":kept},
 {"op":"add","id":"copy","text":"Reed","source":duplicate}]}),
            true,
        );
        run(
            d.path(),
            "mutate",
            json!({"base":now(d.path()),"changes":[{"op":"merge","id":"copy","into":"dry"}]}),
            true,
        );
        let entry = run(d.path(), "inspect", json!({"id":"dry"}), true)["items"][0].clone();
        assert_eq!((&entry["source"], &entry["sources"]), (&source, &sources));
        if let Some(scope) = duplicate {
            let scoped = run(d.path(), "inspect", json!({"sources":[scope]}), true);
            assert_eq!(scoped["items"][0]["id"], "dry");
        }
    }
}

#[test]
fn a_link_that_stands_for_two_is_found_from_the_source_of_either() {
    for (kept, moved) in [(0.9, 0.5), (0.5, 0.9)] {
        let d = tempfile::tempdir().unwrap();
        run(
            d.path(),
            "mutate",
            json!({"changes":[
 {"op":"add","id":"keep","text":"Reed","source":"s1"},
 {"op":"add","id":"copy","text":"Reed","source":"s2"},
 {"op":"add","id":"show","text":"Frost","source":"s1"},
 {"op":"link","id":"a","from":"show","to":"keep","weight":kept,"source":"s1"},
 {"op":"link","id":"b","from":"show","to":"copy","weight":moved,"source":"s2"}]}),
            true,
        );
        run(
            d.path(),
            "mutate",
            json!({"base":now(d.path()),"changes":[{"op":"merge","id":"copy","into":"keep"}]}),
            true,
        );
        for scope in ["s1", "s2"] {
            let links = run(
                d.path(),
                "inspect",
                json!({"type":"link","sources":[scope],"fields":["weight"]}),
                true,
            );
            assert_eq!(links["items"], json!([{"weight":0.9}]));
        }
    }
}

#[test]
fn several_duplicates_can_be_merged_in_one_batch() {
    for merges in [
        json!([{"op":"merge","id":"a","into":"keep"},{"op":"merge","id":"b","into":"keep"}]),
        json!([{"op":"merge","id":"a","into":"b"},{"op":"merge","id":"b","into":"keep"}]),
    ] {
        let d = tempfile::tempdir().unwrap();
        run(
            d.path(),
            "mutate",
            json!({"changes":[
 {"op":"add","id":"keep","text":"Reed"},
 {"op":"add","id":"a","text":"Reed"},
 {"op":"add","id":"b","text":"Reed"},
 {"op":"add","id":"show","text":"Frost"},
 {"op":"link","id":"ab","from":"a","to":"b","kind":"equivalent"},
 {"op":"link","id":"la","from":"show","to":"a","weight":0.2},
 {"op":"link","id":"lb","from":"show","to":"b","weight":0.9}]}),
            true,
        );
        run(
            d.path(),
            "mutate",
            json!({"base":now(d.path()),"changes":merges}),
            true,
        );
        assert_eq!(
            run(
                d.path(),
                "inspect",
                json!({"type":"link","fields":["id","from","to","weight"]}),
                true
            )["items"],
            json!([{"id":"lb","from":"show","to":"keep","weight":0.9}])
        );
    }
}

#[test]
fn merging_never_loses_a_pin() {
    let d = tempfile::tempdir().unwrap();
    run(
        d.path(),
        "mutate",
        json!({"changes":[
 {"op":"add","id":"rule","text":"Answer briefly."},
 {"op":"add","id":"copy","text":"Be brief.","pinned":true}]}),
        true,
    );
    run(
        d.path(),
        "mutate",
        json!({"base":now(d.path()),"changes":[{"op":"merge","id":"copy","into":"rule"}]}),
        true,
    );
    let pinned = run(d.path(), "inspect", json!({"pinned":true}), true);
    assert_eq!(pinned["items"][0]["id"], "rule");
}

#[test]
fn the_memory_that_stays_can_take_in_what_the_duplicate_knew() {
    let d = tempfile::tempdir().unwrap();
    run(
        d.path(),
        "mutate",
        json!({"changes":[
 {"op":"add","id":"dry","text":"Reed dries overnight."},
 {"op":"add","id":"copy","text":"Coated reed dries slowly."},
 {"op":"add","id":"show","text":"Frost"},
 {"op":"link","id":"l","from":"show","to":"copy"}]}),
        true,
    );
    run(
        d.path(),
        "mutate",
        json!({"base":now(d.path()),"changes":[
 {"op":"reword","id":"dry","text":"Reed dries overnight once coated."},
 {"op":"merge","id":"copy","into":"dry"}]}),
        true,
    );
    let found = run(d.path(), "recall", json!({"from":"show"}), true);
    assert_eq!(
        found["items"][0]["text"],
        "Reed dries overnight once coated."
    );
    assert_eq!(found["items"][0]["via"]["link"], "l");
}

#[test]
fn reword_and_merge_refuse_what_they_cannot_do_safely() {
    let d = tempfile::tempdir().unwrap();
    run(
        d.path(),
        "mutate",
        json!({"changes":[
 {"op":"add","id":"a","text":"Frost"},
 {"op":"add","id":"b","text":"Paper"},
 {"op":"link","id":"l","from":"a","to":"b"}]}),
        true,
    );
    for (request, code) in [
        (
            json!({"changes":[{"op":"reword","id":"a","text":"Ink"}]}),
            "base_required",
        ),
        (
            json!({"changes":[{"op":"merge","id":"a","into":"b"}]}),
            "base_required",
        ),
        (
            json!({"base":now(d.path()),"changes":[{"op":"reword","id":"a","text":" "}]}),
            "empty_text",
        ),
        (
            json!({"base":now(d.path()),"changes":[{"op":"reword","id":"l","text":"Ink"}]}),
            "missing_memory",
        ),
        (
            json!({"base":now(d.path()),"changes":[{"op":"merge","id":"l","into":"a"}]}),
            "missing_memory",
        ),
        (
            json!({"base":now(d.path()),"changes":[{"op":"merge","id":"a","into":"l"}]}),
            "missing_memory",
        ),
        (
            json!({"base":now(d.path()),"changes":[{"op":"merge","id":"a","into":"gone"}]}),
            "missing_memory",
        ),
        (
            json!({"base":now(d.path()),"changes":[{"op":"merge","id":"a","into":"a"}]}),
            "conflicting_changes",
        ),
        (
            json!({"base":now(d.path()),"changes":[
 {"op":"weight","id":"l","weight":0.5},{"op":"merge","id":"a","into":"b"}]}),
            "conflicting_changes",
        ),
        (
            json!({"base":now(d.path()),"changes":[
 {"op":"reword","id":"a","text":"Ink"},{"op":"merge","id":"a","into":"b"}]}),
            "invalid_id",
        ),
    ] {
        let failed = run(d.path(), "mutate", request.clone(), false);
        assert_eq!(failed["error"]["code"], code, "{request}");
    }
    let count = run(d.path(), "inspect", json!({"aggregate":"count"}), true);
    assert_eq!(count, json!({"version":now(d.path()),"count":3}));
}

#[test]
fn a_recall_tells_how_much_of_the_query_each_memory_holds() {
    let d = tempfile::tempdir().unwrap();
    run(
        d.path(),
        "mutate",
        json!({"changes":[
 {"op":"add","id":"all","text":"Frost uses reed stock."},
 {"op":"add","id":"rare","text":"Reed bends."},
 {"op":"add","id":"common","text":"The stock room is cold."},
 {"op":"add","id":"other","text":"Order more stock."},
 {"op":"add","id":"linked","text":"Allow drying."},
 {"op":"link","id":"l","from":"all","to":"linked"}]}),
        true,
    );
    let answer = run(d.path(), "recall", json!({"query":"reed stock"}), true);
    let coverage = |id: &str| {
        let items = answer["items"].as_array().unwrap();
        let item = items.iter().find(|item| item["id"] == id).unwrap();
        item["coverage"].as_f64().unwrap()
    };
    assert_eq!(coverage("all"), 1.);
    // The rarer word says more about what was asked for.
    assert!(coverage("rare") > 0.5 && coverage("rare") < 1.);
    assert!(coverage("common") > 0. && coverage("common") < 0.5);
    assert_eq!(coverage("linked"), 0.);
}

#[test]
fn a_word_no_memory_holds_lowers_the_coverage() {
    let d = tempfile::tempdir().unwrap();
    run(
        d.path(),
        "mutate",
        json!({"changes":[{"op":"add","id":"a","text":"校正の下処理は試し刷りの乾燥と裁断を指す。"},{"op":"add","id":"b","text":"Frost"}]}),
        true,
    );
    let coverage = |query: &str| {
        let answer = run(d.path(), "recall", json!({"query":query}), true);
        answer["items"][0]["coverage"].as_f64().unwrap()
    };
    assert!(coverage("Rust のエラー処理") < 0.25);
    assert!(coverage("校正の下処理") > 0.8);
}

#[test]
fn a_recall_tells_an_empty_store_from_one_without_a_match() {
    let d = tempfile::tempdir().unwrap();
    let ask = |request: Value| run(d.path(), "recall", request, true);
    let empty = ask(json!({"query":"Frost"}));
    assert_eq!(empty["items"], json!([]));
    assert_eq!(empty["memories"], 0);
    run(
        d.path(),
        "mutate",
        json!({"changes":[{"op":"add","id":"a","text":"reed"},{"op":"add","id":"b","text":"stock"},{"op":"link","id":"l","from":"a","to":"b"}]}),
        true,
    );
    let missed = ask(json!({"query":"Frost"}));
    assert_eq!(missed["items"], json!([]));
    assert_eq!(missed["memories"], 2);
    assert_eq!(ask(json!({"query":"Frost","ids_only":true}))["memories"], 2);
    let followed = ask(json!({"from":"a"}));
    assert_eq!(followed["memories"], 2);
    assert!(followed["items"][0].get("coverage").is_none());
}
