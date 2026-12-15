use serde_json::{Value, json};
use std::{
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

fn run(root: &Path, args: &[&str], data: &[u8]) -> Output {
    let mut p = Command::new(env!("CARGO_BIN_EXE_cortex"))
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
fn a_pipe_commits_only_complete_documents_and_identifies_failed_operand() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    std::fs::write(path.join("paper.md"), "# Paper\n\nFirst\n\nSecond").unwrap();
    let mut upstream = Command::new(env!("CARGO_BIN_EXE_cortex"))
        .current_dir(path)
        .env("AKASHA_DATA", "invalid")
        .args(["fragment", "paper.md", "missing.md", "paper.md"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let downstream = Command::new(env!("CARGO_BIN_EXE_cortex"))
        .arg("mutate")
        .env("AKASHA_DATA", path)
        .stdin(upstream.stdout.take().unwrap())
        .output()
        .unwrap();
    let error = upstream.wait_with_output().unwrap();
    assert!(!error.status.success());
    assert!(downstream.status.success());
    assert_eq!(lines(&downstream).len(), 1);
    let items = &lines(&run(path, &["inspect"], b"{}"))[0]["items"];
    assert_eq!(items.as_array().unwrap().len(), 3);
    assert_eq!(
        serde_json::from_slice::<Value>(&error.stderr).unwrap(),
        json!({"error":"input_error","input":2})
    );
}

#[test]
fn only_a_single_explicit_dash_reads_stdin() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    for args in [&["fragment"][..], &["fragment", "-", "-"]] {
        let o = run(p, args, b"ignored");
        assert!(!o.status.success());
        assert!(o.stdout.is_empty());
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
    assert_eq!(lines(&stale)[0]["error"], "source_changed");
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
    assert_eq!(
        lines(&o),
        [json!({"version":1}), json!({"error":"invalid_request"})]
    );
    let o = run(
        p,
        &["mutate"],
        b"{\n \"changes\": [{\"op\":\"add\",\"id\":\"two\",\"text\":\"Ink\"}]\n}",
    );
    assert!(o.status.success());
    assert_eq!(lines(&o)[0]["version"], 2);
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
