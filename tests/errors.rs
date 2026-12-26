use serde_json::{Value, json};
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

const SECRET: &str = "Frostbloom";

/// Runs a command that has to fail and returns the members of its error.
fn failure(root: &Path, args: &[&str], input: &str) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_akasha-cortex"))
        .args(args)
        .current_dir(root)
        .env("AKASHA_DIR", root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A command that rejects its arguments exits without reading stdin.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    let out = child.wait_with_output().unwrap();
    assert!(!out.status.success(), "{args:?}");
    assert!(out.stderr.is_empty(), "{args:?}");
    let answer: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(answer.as_object().unwrap().len(), 1, "{answer}");
    answer["error"].clone()
}

#[test]
fn every_command_answers_a_failure_with_a_code_and_a_sentence_without_the_input() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    std::fs::create_dir_all(p.join("skills/akasha-cortex")).unwrap();
    std::fs::write(p.join("skills/akasha-cortex/SKILL.md"), SECRET).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_akasha-cortex"))
        .args(["explore"])
        .env("AKASHA_DIR", p)
        .output()
        .unwrap();
    let version = serde_json::from_slice::<Value>(&output.stdout).unwrap()["version"].clone();
    let add = json!({"changes":[{"op":"add","id":SECRET,"text":" "}]}).to_string();
    let weight =
        json!({"base":version,"changes":[{"op":"weight","id":SECRET,"weight":0.5}]}).to_string();
    let link = json!({"changes":[{"op":"link","id":"l","from":SECRET,"to":SECRET}]}).to_string();
    let unknown = json!({SECRET:SECRET}).to_string();
    let follow = json!({"from":SECRET}).to_string();
    let stale = json!({"query":SECRET,"version":SECRET}).to_string();
    let limit = json!({"contains":SECRET,"limit":0}).to_string();
    let cases: &[(&[&str], &str, &str)] = &[
        (&[], "", "invalid_command"),
        (&[SECRET], SECRET, "invalid_command"),
        (&["recall", SECRET], "", "invalid_command"),
        (&["recall"], SECRET, "malformed_request"),
        (&["recall"], r#"{"query":" "}"#, "empty_cue"),
        (&["recall"], &follow, "missing_memory"),
        (&["recall"], &stale, "stale_version"),
        (&["inspect"], &unknown, "malformed_request"),
        (&["inspect"], &limit, "invalid_limit"),
        (&["explore", "--from", SECRET], "", "missing_memory"),
        (&["explore", "--sources-from", SECRET], "", "input_error"),
        (&["mutate"], SECRET, "malformed_request"),
        (&["mutate"], &add, "empty_text"),
        (&["mutate"], &weight, "missing_link"),
        (&["mutate"], &link, "missing_endpoint"),
        (&["mutate", SECRET], "", "invalid_command"),
        (&["install", SECRET], "", "malformed_request"),
        (&["install", "skills", "skills"], "", "skill_conflict"),
    ];
    for &(args, input, code) in cases {
        let error = failure(p, args, input);
        assert_eq!(error["code"], code, "{args:?}");
        let message = error["message"].as_str().unwrap();
        assert!(message.contains(' ') && !message.contains('\n'), "{error}");
        assert!(!error.to_string().contains(SECRET), "{error}");
    }
}

#[test]
fn a_recall_stream_answers_the_failing_request_in_its_place() {
    let d = tempfile::tempdir().unwrap();
    let out = {
        let mut child = Command::new(env!("CARGO_BIN_EXE_akasha-cortex"))
            .arg("recall")
            .env("AKASHA_DIR", d.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = b"{\"query\":\"Frost\"}\n{\"from\":\"none\"}\n{\"query\":\"Frost\"}\n";
        child.stdin.take().unwrap().write_all(input).unwrap();
        child.wait_with_output().unwrap()
    };
    assert!(!out.status.success());
    let answers: Vec<Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(answers.len(), 2);
    assert_eq!(answers[0]["items"], json!([]));
    assert_eq!(answers[1]["error"]["code"], "missing_memory");
}

#[test]
fn a_wrong_setting_stops_every_command_without_being_quoted() {
    let d = tempfile::tempdir().unwrap();
    // Cortex makes its folder by itself.
    failure(d.path(), &["recall"], r#"{"from":"none"}"#);
    let settings = format!("data = \"/{SECRET}\"\n");
    std::fs::write(d.path().join("cortex/config.toml"), settings).unwrap();
    let add = json!({"changes":[{"op":"add","id":"a","text":"Frost"}]}).to_string();
    for (args, input) in [
        (&["recall"][..], r#"{"query":"Frost"}"#),
        (&["inspect"], "{}"),
        (&["explore"], ""),
        (&["mutate"], &add),
        (&["erase"], r#"{"ids":["a"]}"#),
    ] {
        let error = failure(d.path(), args, input);
        assert_eq!(error["code"], "invalid_configuration", "{args:?}");
        assert!(!error.to_string().contains(SECRET), "{error}");
    }
}
