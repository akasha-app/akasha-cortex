use serde_json::{Value, json};
use std::{
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

fn run(root: &Path, args: &[&str], data: &[u8]) -> Output {
    let mut p = Command::new(env!("CARGO_BIN_EXE_akasha-cortex"))
        .current_dir(root)
        .env("AKASHA_DATA", root)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = p.stdin.take().unwrap().write_all(data);
    p.wait_with_output().unwrap()
}
fn lines(o: &Output) -> Vec<Value> {
    std::str::from_utf8(&o.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect()
}
#[test]
fn a_pipe_commits_and_connects_complete_documents_and_both_ends_report_the_failed_operand() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    std::fs::write(path.join("paper.md"), "# Paper\n\nFirst\n\nSecond").unwrap();
    let mut upstream = Command::new(env!("CARGO_BIN_EXE_akasha-cortex"))
        .current_dir(path)
        .env("AKASHA_DATA", "invalid")
        .args(["fragment", "paper.md", "missing.md", "paper.md"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let downstream = Command::new(env!("CARGO_BIN_EXE_akasha-cortex"))
        .arg("mutate")
        .env("AKASHA_DATA", path)
        .stdin(upstream.stdout.take().unwrap())
        .output()
        .unwrap();
    let error = upstream.wait_with_output().unwrap();
    assert!(!error.status.success());
    assert!(!downstream.status.success());
    assert_eq!(lines(&downstream).len(), 3);
    assert_eq!(lines(&downstream)[0]["applied"], true);
    assert_eq!(lines(&downstream)[1]["created"], 2);
    let items = &lines(&run(path, &["inspect"], b"{}"))[0]["items"];
    assert_eq!(items.as_array().unwrap().len(), 5);
    let failure = &lines(&downstream)[2]["error"];
    assert_eq!(failure["code"], "input_error");
    assert_eq!(failure["input"], 2);
}
#[test]
fn fragment_answers_a_failure_on_stdout_after_the_documents_before_it() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    std::fs::write(p.join("paper.md"), "First").unwrap();
    let o = run(p, &["fragment", "paper.md", "missing.md", "paper.md"], b"");
    assert!(!o.status.success());
    assert!(o.stderr.is_empty());
    let answers = lines(&o);
    assert_eq!(answers.len(), 2);
    assert_eq!(answers[0]["changes"][0]["text"], "First");
    assert_eq!(answers[1]["error"]["code"], "input_error");
    assert_eq!(answers[1]["error"]["input"], 2);
}
#[test]
fn mutate_passes_on_only_a_failure_cortex_could_have_answered() {
    let d = tempfile::tempdir().unwrap();
    let relay = |line: &str| {
        let o = run(d.path(), &["mutate"], line.as_bytes());
        assert!(!o.status.success());
        assert_eq!(lines(&o).len(), 1);
        lines(&o).remove(0)["error"].clone()
    };
    let known = relay(r#"{"error":{"code":"empty_document","message":"secret frost","input":3}}"#);
    assert_eq!(known["code"], "empty_document");
    assert_eq!(known["input"], 3);
    assert!(!known.to_string().contains("secret"));
    for line in [
        r#"{"error":{"code":"secret_frost","message":"secret"}}"#,
        r#"{"error":"empty_document"}"#,
        r#"{"error":{"code":"empty_document"},"changes":[]}"#,
    ] {
        let error = relay(line);
        assert_eq!(error["code"], "malformed_request");
        assert!(!error.to_string().contains("secret"));
    }
}

#[test]
fn only_a_single_explicit_dash_reads_stdin() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    for args in [&["fragment"][..], &["fragment", "-", "-"]] {
        let o = run(p, args, b"ignored");
        assert!(!o.status.success());
        assert!(o.stderr.is_empty());
        assert_eq!(lines(&o).len(), 1);
        assert_eq!(lines(&o)[0]["error"]["code"], "invalid_inputs");
    }
    let o = run(p, &["fragment", "-"], b"# Heading\n\nInput");
    assert!(o.status.success());
    assert_eq!(lines(&o)[0]["changes"][0]["text"], "Heading\n\nInput");
    assert!(!p.join("cortex").exists());
}
#[test]
fn mixed_inputs_preserve_order_and_retry_without_duplicate_edits() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    std::fs::write(p.join("a.md"), "First").unwrap();
    std::fs::write(p.join("b.md"), "Last").unwrap();
    let o = run(p, &["fragment", "a.md", "-", "b.md"], b"Middle");
    assert!(o.status.success());
    let docs = lines(&o);
    assert_eq!(
        docs.iter()
            .map(|q| q["changes"][0]["text"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["First", "Middle", "Last"]
    );
    let first = run(p, &["mutate"], &o.stdout);
    assert!(first.status.success());
    assert_eq!(lines(&first).len(), 3);
    assert_eq!(lines(&first)[2]["version"], 3);
    let second = run(p, &["mutate"], &o.stdout);
    assert!(second.status.success());
    assert!(
        lines(&second)
            .iter()
            .all(|r| r["version"] == 3 && r["applied"] == false)
    );
    std::fs::write(p.join("a.md"), "Changed").unwrap();
    let changed = run(p, &["fragment", "a.md"], b"ignored");
    let conflict = run(p, &["mutate"], &changed.stdout);
    assert!(conflict.status.success());
    assert_eq!(lines(&conflict)[0]["applied"], true);
    let stale = run(p, &["mutate"], &o.stdout);
    assert_eq!(lines(&stale)[0]["error"]["code"], "key_reused");
    let scan = run(p, &["inspect"], b"{}");
    assert_eq!(lines(&scan)[0]["items"].as_array().unwrap().len(), 3);
}
#[test]
fn stream_stops_after_failure_without_losing_prior_commits() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let input = b"{\"changes\":[{\"op\":\"add\",\"id\":\"one\",\"text\":\"Paper\"}]}\n{}\n{}\n";
    let o = run(p, &["mutate"], input);
    assert!(!o.status.success());
    assert_eq!(lines(&o).len(), 2);
    assert_eq!(lines(&o)[0], json!({"version":1}));
    assert_eq!(lines(&o)[1]["error"]["code"], "malformed_request");
    let o = run(
        p,
        &["mutate"],
        b"{\n \"changes\": [{\"op\":\"add\",\"id\":\"two\",\"text\":\"Ink\"}]\n}",
    );
    assert!(o.status.success());
    assert_eq!(lines(&o)[0]["version"], 2);
}
#[test]
fn mutate_keeps_the_passed_on_failure_when_connecting_fails_too() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    std::fs::create_dir(p.join("cortex")).unwrap();
    std::fs::create_dir(p.join("cortex/graph.sqlite3")).unwrap();
    let answer = br#"{"error":{"code":"input_error","message":"","input":2}}"#;
    let o = run(p, &["mutate", "--connect", "lexical"], answer);
    assert!(!o.status.success());
    assert_eq!(lines(&o).len(), 1);
    assert_eq!(lines(&o)[0]["error"]["code"], "input_error");
    assert_eq!(lines(&o)[0]["error"]["input"], 2);
}
fn import(p: &Path, name: &str, text: &str) -> Value {
    std::fs::write(p.join(name), text).unwrap();
    let doc = run(p, &["fragment", name], b"");
    assert!(doc.status.success());
    let out = run(p, &["mutate"], &doc.stdout);
    assert!(out.status.success(), "{:?}", lines(&out));
    lines(&out)[0].clone()
}
fn inspect(p: &Path, q: Value) -> Value {
    lines(&run(p, &["inspect"], q.to_string().as_bytes()))[0].clone()
}
#[test]
fn import_moves_shared_memories_without_resetting_edits() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let a = import(p, "a.md", "Ink\n\nDry");
    let id = inspect(p, json!({"contains":"Dry"}))["items"][0]["id"].clone();
    let b = import(p, "b.md", "Dry");
    assert_eq!(
        inspect(p, json!({"type":"memory","aggregate":"count"}))["count"],
        2
    );
    assert_eq!(
        inspect(p, json!({"sources":[b["key"]]}))["items"][0]["id"],
        id
    );
    let change = json!({"changes":[{"op":"add","id":"hand","text":"Proof"},{"op":"link","id":"learned","from":"hand","to":id,"weight":0.3}]});
    assert!(
        run(p, &["mutate"], change.to_string().as_bytes())
            .status
            .success()
    );
    import(p, "a.md", "New\n\nDry\n\nInk");
    assert_eq!(
        inspect(p, json!({"id":"learned"}))["items"][0]["weight"],
        0.3
    );
    import(p, "a.md", "New");
    assert_eq!(inspect(p, json!({"id":id}))["items"][0]["source"], b["key"]);
    assert_eq!(
        inspect(
            p,
            json!({"sources":[a["key"]],"type":"memory","aggregate":"count"})
        )["count"],
        1
    );
    import(p, "b.md", "Other");
    assert_eq!(
        inspect(p, json!({"ids":[id,"learned"]}))["items"],
        json!([])
    );
}
#[test]
fn initial_routes_are_editable_and_never_regenerated_on_reimport() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let doc = run(
        p,
        &["fragment", "-"],
        b"Frost dry\n\nFrost sample\n\nFrost job",
    );
    let first = run(p, &["mutate", "--connect", "lexical"], &doc.stdout);
    assert!(first.status.success());
    let links = inspect(p, json!({"type":"link"}));
    let edges: Vec<_> = links["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["kind"] == "suggested:lexical")
        .collect();
    assert_eq!(edges.len(), 6);
    let change = json!({"base":links["version"],"changes":[{"op":"weight","id":edges[0]["id"],"weight":0.0},{"op":"remove","id":edges[1]["id"]}]});
    assert!(
        run(p, &["mutate"], change.to_string().as_bytes())
            .status
            .success()
    );
    let before = inspect(p, json!({}));
    assert!(
        run(p, &["mutate", "--connect", "lexical"], &doc.stdout)
            .status
            .success()
    );
    assert_eq!(inspect(p, json!({})), before);
}
#[test]
fn focused_exploration_omits_unrelated_memories() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let o = run(
        p,
        &["mutate"],
        br#"{"changes":[{"op":"add","id":"a","text":"ink"},{"op":"add","id":"b","text":"moon"}]}"#,
    );
    assert!(o.status.success());
    let r = lines(&run(p, &["explore", "--from", "a"], b""))[0].clone();
    assert_eq!(r["items"].as_array().unwrap().len(), 1);
    assert_eq!(r["links"], json!([]));
    assert_eq!(inspect(p, json!({}))["version"], 1);
}
#[test]
fn suggestions_follow_the_sources_of_their_origin() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let a = import(p, "a.md", "Ink blue\n\nInk red");
    let b = import(p, "b.md", "Ink blue\n\nInk red");
    let count = |key: &Value| {
        inspect(
            p,
            json!({"type":"link","sources":[key],"aggregate":"count"}),
        )["count"]
            .clone()
    };
    assert_eq!(count(&b["key"]), 3);
    import(p, "a.md", "Tea");
    assert_eq!(count(&a["key"]), 0);
    assert_eq!(count(&b["key"]), 3);
}

#[test]
fn split_and_merge_survive_replaying_the_document() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let text = "Dry ink overnight and bill on Friday.\n\nAllow ink to dry overnight.";
    let source = import(p, "job.md", text)["key"].clone();
    let original = inspect(p, json!({"type":"memory"}));
    let mixed = &original["items"][0]["id"];
    let duplicate = &original["items"][1]["id"];
    let split = json!({"base":original["version"],"changes":[
        {"op":"remove","id":mixed},
        {"op":"add","id":"dry","text":"Dry ink overnight.","source":source},
        {"op":"add","id":"bill","text":"Bill on Friday.","source":source},
        {"op":"link","from":"dry","to":duplicate,"id":"same","kind":"equivalent"}
    ]});
    assert!(
        run(p, &["mutate"], split.to_string().as_bytes())
            .status
            .success()
    );
    let interim = inspect(p, json!({}));
    assert_eq!(interim["items"].as_array().unwrap().len(), 4);
    let merge = json!({"base":interim["version"],"changes":[
        {"op":"remove","id":duplicate},
        {"op":"link","id":"follow","from":"dry","to":"bill","source":source,"weight":0.4}
    ]});
    assert!(
        run(p, &["mutate"], merge.to_string().as_bytes())
            .status
            .success()
    );
    let consolidated = inspect(p, json!({}));
    let ids: Vec<_> = consolidated["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["bill", "dry", "follow"]);
    assert_eq!(import(p, "job.md", text)["applied"], false);
    assert_eq!(inspect(p, json!({})), consolidated);
}
#[test]
fn seeded_exploration_repeats_the_start() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    import(p, "sky.md", "sun\n\nmoon\n\nsand\n\nriver\n\nwind");
    let sample = |seed: &str| run(p, &["explore", "--seed", seed], b"");
    let first = sample("42");
    assert!(first.status.success());
    assert_eq!(first.stdout, sample("42").stdout);
    assert!(!lines(&first)[0]["items"].as_array().unwrap().is_empty());
    assert!(!sample("bad").status.success());
}
#[test]
fn experimental_initializers_are_rejected_before_reading_input() {
    let d = tempfile::tempdir().unwrap();
    for method in ["random", "hybrid"] {
        let output = run(d.path(), &["mutate", "--connect", method], b"");
        assert!(!output.status.success());
        assert_eq!(lines(&output)[0]["error"]["code"], "malformed_request");
    }
}

const OBSERVATION: &[u8] = br#"{"key":"senses:1","changes":[{"op":"add","id":"obs","source":"opaque:1","text":"frost sample"}]}"#;

fn observation_store() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let seed = br#"{"changes":[{"op":"add","id":"seed","text":"frost sample"}]}"#;
    assert!(run(dir.path(), &["mutate"], seed).status.success());
    dir
}

fn outgoing(p: &Path) -> Value {
    let links = inspect(p, json!({"type":"link"}));
    let items = links["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["from"], "obs");
    assert_eq!(items[0]["to"], "seed");
    assert_eq!(items[0]["kind"], "suggested:lexical");
    items[0]["id"].clone()
}

#[test]
fn keyed_add_connects_once_even_after_route_removal() {
    let dir = observation_store();
    let p = dir.path();
    let args = &["mutate", "--connect", "lexical"];
    let first = run(p, args, OBSERVATION);
    assert!(first.status.success());
    let result = lines(&first);
    assert_eq!(
        result[0],
        json!({"key":"senses:1","version":2,"applied":true})
    );
    let edge = outgoing(p);
    assert_eq!(result[1]["version"], 3);
    let remove = json!({"base":3,"changes":[{"op":"remove","id":edge}]});
    assert!(
        run(p, &["mutate"], remove.to_string().as_bytes())
            .status
            .success()
    );
    let before = inspect(p, json!({}));
    let replay = run(p, args, OBSERVATION);
    assert!(replay.status.success());
    assert_eq!(lines(&replay)[0]["applied"], false);
    assert_eq!(lines(&replay)[1]["created"], 0);
    let changed = std::str::from_utf8(OBSERVATION)
        .unwrap()
        .replace("sample", "report");
    let conflict = run(p, args, changed.as_bytes());
    assert!(!conflict.status.success());
    assert_eq!(lines(&conflict)[0]["error"]["code"], "key_reused");
    assert_eq!(inspect(p, json!({})), before);
}

#[test]
fn keyed_add_recovers_after_receipt_before_eof() {
    let dir = observation_store();
    let p = dir.path();
    let args = &["mutate", "--connect", "lexical"];
    let interrupted = run(p, args, &[OBSERVATION, b"\ninvalid\n"].concat());
    assert!(!interrupted.status.success());
    assert_eq!(lines(&interrupted)[0]["applied"], true);
    assert_eq!(inspect(p, json!({"type":"link"}))["items"], json!([]));
    let retry = run(p, args, OBSERVATION);
    assert!(retry.status.success());
    assert_eq!(lines(&retry)[0]["applied"], false);
    outgoing(p);
    let replay = run(p, args, OBSERVATION);
    assert_eq!(lines(&replay)[1]["created"], 0);
    outgoing(p);
}

#[test]
fn pinning_a_memory_keeps_it_waiting_for_its_first_links() {
    let dir = observation_store();
    let p = dir.path();
    let defer = &["mutate", "--connect", "defer"];
    let added = lines(&run(p, defer, OBSERVATION));
    let pin = json!({"base":added[1]["version"],"changes":[{"op":"pin","id":"obs","pinned":true}]});
    let pinned = run(p, &["mutate"], pin.to_string().as_bytes());
    assert!(pinned.status.success());
    assert!(
        run(p, &["mutate", "--connect", "lexical"], b"")
            .status
            .success()
    );
    outgoing(p);
}

#[test]
fn keyed_add_requires_opt_in_on_first_insert() {
    for opt_in in [false, true] {
        let dir = observation_store();
        let p = dir.path();
        let defer = &["mutate", "--connect", "defer"];
        let first = run(p, if opt_in { defer } else { &["mutate"] }, OBSERVATION);
        assert!(first.status.success());
        assert_eq!(lines(&first).len(), 1 + usize::from(opt_in));
        let replay = run(p, defer, OBSERVATION);
        assert_eq!(lines(&replay)[1]["pending"], u64::from(opt_in));
        let drain = run(p, &["mutate", "--connect", "lexical"], b"");
        assert!(drain.status.success());
        if opt_in {
            outgoing(p);
        } else {
            assert_eq!(inspect(p, json!({"type":"link"}))["items"], json!([]));
        }
    }
}

fn edit(p: &Path, changes: Value) {
    let base = inspect(p, json!({}))["version"].clone();
    let request = json!({"base":base,"changes":changes}).to_string();
    let out = run(p, &["mutate"], request.as_bytes());
    assert!(out.status.success(), "{:?}", lines(&out));
}
fn id_of(p: &Path, text: &str) -> Value {
    inspect(p, json!({"contains":text}))["items"][0]["id"].clone()
}

#[test]
fn a_merged_memory_follows_both_documents() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let a = import(p, "a.md", "Reed dries overnight.")["key"].clone();
    let b = import(p, "b.md", "Reed dries slowly.")["key"].clone();
    let kept = id_of(p, "overnight");
    edit(
        p,
        json!([{"op":"merge","id":id_of(p, "slowly"),"into":kept}]),
    );
    let seen_from = |key: &Value| {
        inspect(
            p,
            json!({"type":"memory","sources":[key],"contains":"overnight"}),
        )["items"]
            .clone()
    };
    import(p, "a.md", "Reed dries overnight.\n\nInk");
    assert_eq!(seen_from(&a)[0]["id"], kept);
    assert_eq!(seen_from(&b)[0]["id"], kept);
    import(p, "a.md", "Ink");
    assert_eq!(seen_from(&a), json!([]));
    assert_eq!(seen_from(&b)[0]["id"], kept);
    import(p, "b.md", "Tea");
    assert_eq!(inspect(p, json!({"contains":"Reed"}))["items"], json!([]));
}

#[test]
fn a_document_does_not_take_over_a_memory_its_block_was_merged_into() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    edit(
        p,
        json!([{"op":"add","id":"dry","text":"Reed dries overnight.","source":"s1"}]),
    );
    let a = import(p, "a.md", "Reed dries slowly.")["key"].clone();
    edit(
        p,
        json!([{"op":"merge","id":id_of(p, "slowly"),"into":"dry"}]),
    );
    let sources = || {
        let dry = inspect(p, json!({"id":"dry"}))["items"][0].clone();
        (dry["source"].clone(), dry["sources"].clone())
    };
    import(p, "a.md", "Reed dries slowly.\n\nInk");
    assert_eq!(sources(), (json!("s1"), json!([a, "s1"])));
    import(p, "a.md", "Ink");
    assert_eq!(sources(), (json!("s1"), Value::Null));
}

#[test]
fn a_block_is_followed_through_a_memory_of_no_document() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    import(p, "a.md", "Reed dries slowly.");
    import(p, "b.md", "Reed dries overnight.");
    edit(p, json!([{"op":"add","id":"x","text":"Reed needs time."}]));
    let kept = id_of(p, "overnight");
    edit(
        p,
        json!([{"op":"merge","id":id_of(p, "slowly"),"into":"x"}]),
    );
    edit(p, json!([{"op":"merge","id":"x","into":kept}]));
    import(p, "b.md", "Ink");
    assert_eq!(id_of(p, "overnight"), kept);
    import(p, "a.md", "Tea");
    assert_eq!(id_of(p, "overnight"), Value::Null);
}

#[test]
fn a_memory_without_a_source_outlives_the_block_it_took_in() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    edit(
        p,
        json!([{"op":"add","id":"dry","text":"Reed dries overnight."}]),
    );
    import(p, "a.md", "Reed dries slowly.");
    edit(
        p,
        json!([{"op":"merge","id":id_of(p, "slowly"),"into":"dry"}]),
    );
    import(p, "a.md", "Reed dries slowly.\n\nInk");
    assert_eq!(id_of(p, "slowly"), Value::Null);
    import(p, "a.md", "Ink");
    let left = inspect(p, json!({"id":"dry"}))["items"][0].clone();
    assert_eq!(left["text"], "Reed dries overnight.");
    assert_eq!(left.get("source"), None);
}

#[test]
fn a_name_that_looks_like_a_document_does_not_make_one() {
    for source in [Value::Null, json!("md:hand")] {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        let id = "md:manual";
        edit(
            p,
            json!([{"op":"add","id":id,"text":"Reed dries overnight.","source":source}]),
        );
        import(p, "a.md", "Reed dries slowly.");
        edit(p, json!([{"op":"merge","id":id_of(p, "slowly"),"into":id}]));
        import(p, "a.md", "Ink");
        let left = inspect(p, json!({"id":id}))["items"][0].clone();
        assert_eq!(left["text"], "Reed dries overnight.");
        assert_eq!(left["source"], source);
    }
}

#[test]
fn an_id_under_the_key_of_a_document_does_not_make_a_block() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let key = import(p, "a.md", "Reed dries slowly.")["key"].clone();
    let key = key.as_str().unwrap();
    for id in [format!("{key}:manual"), format!("{key}:7")] {
        edit(
            p,
            json!([{"op":"add","id":id,"text":"Reed dries overnight."}]),
        );
    }
    edit(
        p,
        json!([
            {"op":"merge","id":format!("{key}:0"),"into":format!("{key}:manual")},
            {"op":"merge","id":format!("{key}:manual"),"into":format!("{key}:7")}]),
    );
    import(p, "a.md", "Ink");
    assert_eq!(id_of(p, "overnight"), json!(format!("{key}:7")));
}

#[test]
fn a_source_given_in_a_correction_outlives_the_block() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    edit(p, json!([{"op":"add","id":"dry","text":"Reed dries."}]));
    import(p, "a.md", "Reed dries slowly.");
    edit(
        p,
        json!([{"op":"merge","id":id_of(p, "slowly"),"into":"dry"}]),
    );
    edit(
        p,
        json!([{"op":"replace","id":"dry","text":"Reed dries overnight.","source":"s2"}]),
    );
    for text in ["Reed dries slowly.\n\nInk", "Ink"] {
        import(p, "a.md", text);
        let dry = inspect(p, json!({"sources":["s2"]}))["items"][0].clone();
        assert_eq!(dry["id"], "dry");
        assert_eq!(dry["source"], "s2");
    }
}

#[test]
fn a_merge_made_on_another_computer_holds_when_a_document_changes_here() {
    let d = tempfile::tempdir().unwrap();
    let (home, work) = (d.path().join("home"), d.path().join("work"));
    let docs = d.path().join("docs");
    let shared = d.path().join("shared");
    for dir in [&home, &work, &docs] {
        std::fs::create_dir(dir).unwrap();
    }
    let import = |root: &Path, name: &str, text: &str| {
        let file = docs.join(name);
        std::fs::write(&file, text).unwrap();
        let doc = run(root, &["fragment", file.to_str().unwrap()], b"");
        let out = run(root, &["mutate"], &doc.stdout);
        assert!(out.status.success(), "{:?}", lines(&out));
    };
    for root in [&home, &work] {
        import(root, "a.md", "Reed dries overnight.");
        import(root, "b.md", "Reed dries slowly.");
    }
    for root in [&home, &work] {
        assert!(
            run(root, &["share", shared.to_str().unwrap()], b"")
                .status
                .success()
        );
    }
    let kept = id_of(&home, "overnight");
    edit(
        &home,
        json!([{"op":"merge","id":id_of(&home, "slowly"),"into":kept}]),
    );
    assert_eq!(id_of(&work, "slowly"), Value::Null);
    import(&work, "a.md", "Ink");
    assert_eq!(id_of(&work, "overnight"), kept);
}

#[test]
fn a_memory_merged_into_a_block_outlives_the_block() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    import(p, "a.md", "Reed dries overnight.");
    edit(
        p,
        json!([{"op":"add","id":"slow","text":"Reed dries slowly.","source":"s1"}]),
    );
    let kept = id_of(p, "overnight");
    edit(p, json!([{"op":"merge","id":"slow","into":kept}]));
    for text in ["Reed dries overnight.\n\nInk", "Ink"] {
        import(p, "a.md", text);
        assert_eq!(
            inspect(p, json!({"type":"memory","sources":["s1"]}))["items"][0]["id"],
            kept
        );
    }
}

#[test]
fn blocks_of_one_document_merged_together_do_not_follow_themselves() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    import(p, "a.md", "Reed dries overnight.\n\nReed dries slowly.");
    let kept = id_of(p, "overnight");
    edit(
        p,
        json!([{"op":"merge","id":id_of(p, "slowly"),"into":kept}]),
    );
    import(
        p,
        "a.md",
        "Reed dries overnight.\n\nReed dries slowly.\n\nInk",
    );
    let next = inspect(p, json!({"type":"link","incident":kept}))["items"].clone();
    let order: Vec<_> = next
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == "next")
        .map(|l| (&l["from"], &l["to"]))
        .collect();
    assert_eq!(order, [(&kept, &id_of(p, "Ink"))]);
}
