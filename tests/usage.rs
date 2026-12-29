//! What Cortex records about its own use.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const SECRET: &str = "hunter2-swordfish";

fn ask(root: &Path, cmd: &str, input: Value) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_akasha-cortex"))
        .arg(cmd)
        .env("AKASHA_DIR", root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input.to_string().as_bytes()).unwrap();
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    serde_json::from_slice(&output.stdout).unwrap()
}
fn ok(root: &Path, cmd: &str, input: Value) -> Value {
    let answer = ask(root, cmd, input);
    assert!(answer.get("error").is_none(), "{cmd}: {answer}");
    answer
}
fn file(root: &Path) -> PathBuf {
    root.join("cortex/usage.jsonl")
}
fn recorded(root: &Path) -> Vec<Value> {
    let text = fs::read_to_string(file(root)).unwrap_or_default();
    let read = |line| serde_json::from_str(line).unwrap();
    text.lines().map(read).collect()
}
fn seed(root: &Path) {
    ok(
        root,
        "mutate",
        json!({"changes":[{"op":"add","id":"a","text":"Frost uses reed stock."},{"op":"add","id":"b","text":"Allow drying."},{"op":"link","id":"l","from":"a","to":"b"}]}),
    );
}

#[test]
fn a_recall_is_recorded_with_what_it_found() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    seed(p);
    ok(p, "recall", json!({"query":"reed","limit":1}));
    ok(p, "recall", json!({"query":"gallery"}));
    ok(p, "recall", json!({"from":"a"}));
    let lines = recorded(p);
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0]["query"], "reed");
    assert_eq!(lines[0]["ids"], json!(["a"]));
    assert!(lines[0]["at"].as_str().unwrap().ends_with('Z'));
    assert_eq!(lines[1]["ids"], json!([]));
    assert_eq!(lines[2]["from"], "a");
    assert_eq!(lines[2]["ids"], json!(["b"]));
}

#[test]
fn only_a_recall_that_was_answered_is_recorded() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    seed(p);
    ok(p, "inspect", json!({}));
    ask(p, "recall", json!({"query":" "}));
    assert_eq!(recorded(p), Vec::<Value>::new());
}

#[test]
fn the_use_is_told_in_numbers() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    assert_eq!(
        ok(p, "inspect", json!({"aggregate":"usage"})),
        json!({"since":null,"recalls":0,"empty":0,"reminders":0,"items":[]})
    );
    seed(p);
    for query in ["reed", "drying", "reed", "gallery"] {
        ok(p, "recall", json!({"query":query,"limit":1}));
    }
    let told = ok(p, "inspect", json!({"aggregate":"usage"}));
    assert_eq!(told["since"], recorded(p)[0]["at"]);
    assert_eq!(told["recalls"], 4);
    assert_eq!(told["empty"], 1);
    assert_eq!(
        told["items"],
        json!([{"id":"a","times":2},{"id":"b","times":1}])
    );
}

#[test]
fn numbers_about_the_use_take_no_other_selector() {
    let d = tempfile::tempdir().unwrap();
    let answer = ask(
        d.path(),
        "inspect",
        json!({"aggregate":"usage","type":"memory"}),
    );
    assert_eq!(answer["error"]["code"], "malformed_request");
    assert_eq!(answer["error"]["unknown"], json!(["type"]));
}

#[test]
fn an_erasure_takes_the_record_along() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    seed(p);
    // Asked before it was recorded, so that no ID leads from one to the other.
    ok(p, "recall", json!({"query":SECRET}));
    ok(
        p,
        "mutate",
        json!({"changes":[{"op":"add","id":"leak","text":SECRET}]}),
    );
    assert_eq!(ok(p, "erase", json!({"find":SECRET}))["usage"], 1);
    ok(p, "erase", json!({"ids":["leak"]}));
    assert!(!file(p).exists());
    assert_eq!(ok(p, "erase", json!({"find":SECRET}))["usage"], 0);
}

#[test]
fn a_damaged_end_costs_only_itself() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    seed(p);
    fs::write(file(p), r#"{"query":"cut"#).unwrap();
    ok(p, "recall", json!({"query":"reed"}));
    ok(p, "recall", json!({"query":"reed"}));
    let told = ok(p, "inspect", json!({"aggregate":"usage"}));
    assert_eq!(told["recalls"], 2);
    assert_eq!(fs::read_to_string(file(p)).unwrap().lines().count(), 3);
}

#[test]
fn a_text_is_found_also_where_the_record_is_damaged() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    ok(p, "recall", json!({"query":"reed"}));
    let quoted = r#"say "hunter2""#;
    let cut = json!({"query":quoted}).to_string();
    fs::write(file(p), &cut[..cut.len() - 1]).unwrap();
    assert_eq!(ok(p, "erase", json!({"find":quoted}))["usage"], 1);
    assert_eq!(ok(p, "erase", json!({"find":"gallery"}))["usage"], 0);
    fs::remove_file(file(p)).unwrap();
    fs::create_dir(file(p)).unwrap();
    let answer = ask(p, "erase", json!({"find":SECRET}));
    assert_eq!(answer["error"]["code"], "storage_error");
}

#[test]
fn a_failed_erasure_leaves_the_record() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    seed(p);
    ok(p, "recall", json!({"query":"reed"}));
    let answer = ask(p, "erase", json!({"ids":["unknown"]}));
    assert_eq!(answer["error"]["code"], "missing_entry");
    assert_eq!(recorded(p).len(), 1);
}

#[test]
fn the_record_can_be_erased_alone() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    seed(p);
    ok(p, "recall", json!({"query":SECRET}));
    let before = ok(p, "inspect", json!({}));
    ok(p, "erase", json!({"usage":true}));
    assert!(!file(p).exists());
    assert_eq!(ok(p, "inspect", json!({})), before);
    let both = ask(p, "erase", json!({"usage":true,"ids":["a"]}));
    assert_eq!(both["error"]["code"], "malformed_request");
    let not = ask(p, "erase", json!({"usage":false}));
    assert_eq!(not["error"]["code"], "malformed_request");
}

#[test]
fn the_person_can_turn_the_record_off() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    seed(p);
    ok(p, "recall", json!({"query":SECRET}));
    fs::write(p.join("cortex/config.toml"), "usage = false\n").unwrap();
    ok(p, "recall", json!({"query":"reed"}));
    assert_eq!(recorded(p).len(), 1);
    // What was recorded before is still found and erased.
    assert_eq!(ok(p, "erase", json!({"find":SECRET}))["usage"], 1);
    ok(p, "erase", json!({"usage":true}));
    assert!(!file(p).exists());
}

#[test]
fn the_record_forgets_its_older_half_before_it_grows_large() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    seed(p);
    let line = |n: usize| json!({"at":"2026-12-01T00:00:00Z","query":format!("{n:04}{}", "x".repeat(996)),"ids":[]});
    let old: String = (0..1100).map(|n| format!("{}\n", line(n))).collect();
    fs::write(file(p), old).unwrap();
    ok(p, "recall", json!({"query":"reed"}));
    let lines = recorded(p);
    assert!((400..700).contains(&lines.len()), "{}", lines.len());
    assert_eq!(lines[lines.len() - 2], line(1099));
    assert_eq!(lines.last().unwrap()["query"], "reed");
}

#[test]
fn a_record_that_cannot_be_written_does_not_stop_a_recall() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    seed(p);
    fs::create_dir(file(p)).unwrap();
    assert_eq!(
        ok(p, "recall", json!({"query":"reed"}))["items"][0]["id"],
        "a"
    );
    // An erasure must not claim what it did not do.
    let answer = ask(p, "erase", json!({"ids":["a"]}));
    assert_eq!(answer["error"]["code"], "storage_error");
}

#[cfg(unix)]
#[test]
fn only_the_person_can_read_the_record() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    ok(p, "recall", json!({"query":"reed"}));
    let mode = fs::metadata(file(p)).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}
