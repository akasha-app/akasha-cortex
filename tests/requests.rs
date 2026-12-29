//! What a caller that has read no documentation is told.
use serde_json::{Value, json};
use std::{
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

const SECRET: &str = "Frostbloom";

fn output(root: &Path, args: &[&str], input: &str) -> Output {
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
    child.wait_with_output().unwrap()
}

/// The error of a request that has to be malformed.
fn malformed(args: &[&str], input: &str) -> Value {
    let d = tempfile::tempdir().unwrap();
    let out = output(d.path(), args, input);
    assert!(!out.status.success(), "{args:?} {input}");
    let answer: Value = serde_json::from_slice(&out.stdout).unwrap();
    let error = &answer["error"];
    assert_eq!(error["code"], "malformed_request", "{input}: {error}");
    assert!(!answer.to_string().contains(SECRET), "{answer}");
    error.clone()
}

fn asked(command: &str, request: Value) -> Value {
    malformed(&[command], &request.to_string())
}

#[test]
fn recall_no_longer_takes_cue_and_points_to_query() {
    let error = asked("recall", json!({"cue":SECRET,"limit":8}));
    assert_eq!(error["unknown"], json!(["cue"]));
    assert_eq!(error["accepts"][0], "query");
}

#[test]
fn an_unknown_key_is_named_beside_the_keys_the_command_accepts() {
    let recall = json!([
        "query", "from", "limit", "exclude", "version", "ids_only", "baseline"
    ]);
    let error = asked("recall", json!({"text":SECRET,"query":SECRET}));
    assert_eq!(error["unknown"], json!(["text"]));
    assert_eq!(error["accepts"], recall);

    let error = asked("inspect", json!({"query":SECRET}));
    assert_eq!(error["unknown"], json!(["query"]));
    assert!(
        error["accepts"]
            .as_array()
            .unwrap()
            .contains(&json!("contains"))
    );

    let error = asked("erase", json!({"id":SECRET}));
    assert_eq!(error["unknown"], json!(["id"]));
    assert_eq!(error["accepts"], json!(["ids", "find", "usage"]));

    let error = asked("mutate", json!({"changes":[],"version":SECRET}));
    assert_eq!(error["unknown"], json!(["version"]));
    assert_eq!(error["accepts"], json!(["changes", "base", "key"]));

    let error = malformed(&["explore", "--count", SECRET], "");
    assert_eq!(error["unknown"], json!(["--count"]));
    assert!(
        error["accepts"]
            .as_array()
            .unwrap()
            .contains(&json!("--limit"))
    );
}

#[test]
fn what_does_not_look_like_a_key_is_not_repeated() {
    let long = "a".repeat(40);
    for key in [SECRET, "frost uses reed", "hunter2", "霜", long.as_str()] {
        let error = asked("recall", json!({key:"x","query":"x"}));
        assert!(!error.to_string().contains(key), "{error}");
        assert_eq!(error["unknown"], json!([]));
        assert_eq!(error["accepts"][0], "query");
    }
}

#[test]
fn a_value_of_the_wrong_type_is_named_by_its_key() {
    for (command, request, key) in [
        ("recall", json!({"query":[SECRET]}), "query"),
        ("recall", json!({"query":"x","limit":SECRET}), "limit"),
        ("recall", json!({"query":"x","limit":-1}), "limit"),
        ("recall", json!({"query":"x","exclude":SECRET}), "exclude"),
        ("recall", json!({"query":"x","ids_only":SECRET}), "ids_only"),
        ("inspect", json!({"ids":[1]}), "ids"),
        ("inspect", json!({"type":SECRET}), "type"),
        ("inspect", json!({"fields":[SECRET]}), "fields"),
        ("inspect", json!({"fields":[]}), "fields"),
        ("erase", json!({"ids":SECRET}), "ids"),
        ("erase", json!({"ids":[]}), "ids"),
        ("erase", json!({"find":" "}), "find"),
        ("mutate", json!({"changes":{"op":SECRET}}), "changes"),
        ("mutate", json!({"key":" ","changes":[]}), "key"),
    ] {
        let error = asked(command, request);
        let expected = error["expected"].as_object().unwrap();
        assert_eq!(expected.keys().collect::<Vec<_>>(), [key], "{error}");
        assert!(error["accepts"].as_array().unwrap().contains(&json!(key)));
    }
    let error = asked("inspect", json!({"type":SECRET}));
    assert_eq!(error["expected"]["type"], json!(["memory", "link"]));
}

#[test]
fn a_missing_key_is_named() {
    assert_eq!(
        asked("recall", json!({"limit":8}))["one_of"],
        json!(["query", "from"])
    );
    assert_eq!(
        asked("erase", json!({}))["one_of"],
        json!(["ids", "find", "usage"])
    );
    assert_eq!(
        asked("mutate", json!({"base":SECRET}))["missing"],
        json!(["changes"])
    );
    assert_eq!(
        asked("inspect", json!({"after":SECRET}))["missing"],
        json!(["version"])
    );
    assert_eq!(
        asked("inspect", json!({"group_by":"type"}))["missing"],
        json!(["aggregate"])
    );
}

#[test]
fn keys_that_exclude_each_other_are_named() {
    for (command, request, keys) in [
        (
            "recall",
            json!({"query":SECRET,"from":SECRET}),
            ["query", "from"],
        ),
        ("erase", json!({"ids":["a"],"find":SECRET}), ["ids", "find"]),
        ("inspect", json!({"id":"a","ids":["a"]}), ["id", "ids"]),
        (
            "inspect",
            json!({"aggregate":"count","limit":3}),
            ["aggregate", "limit"],
        ),
        (
            "mutate",
            json!({"key":"k","base":"v","changes":[]}),
            ["key", "base"],
        ),
    ] {
        assert_eq!(asked(command, request)["conflicting"], json!(keys));
    }
}

#[test]
fn a_selector_that_stands_alone_says_what_may_accompany_it() {
    let error = asked("inspect", json!({"history":"a","limit":3}));
    assert_eq!(error["unknown"], json!(["limit"]));
    assert_eq!(error["accepts"], json!(["history"]));
    let error = asked("inspect", json!({"aggregate":"structure","limit":3}));
    assert_eq!(error["unknown"], json!(["limit"]));
    assert_eq!(error["accepts"], json!(["aggregate", "sources", "version"]));
}

#[test]
fn a_wrong_change_is_found_by_its_place_in_the_batch() {
    let good = json!({"op":"add","id":"a","text":"x"});
    let second = |change: Value| {
        let error = asked("mutate", json!({"changes":[good.clone(), change]}));
        assert_eq!(error["in"], "changes[1]", "{error}");
        error
    };
    let error = second(json!({"op":"add","id":"b","content":SECRET}));
    assert_eq!(error["unknown"], json!(["content"]));
    assert_eq!(error["missing"], json!(["text"]));
    assert_eq!(
        error["accepts"],
        json!(["op", "id", "text", "source", "pinned"])
    );
    let error = second(json!({"op":"link","id":"l","from":"a","to":"b","weight":SECRET}));
    assert!(error["expected"]["weight"].is_string());
    for change in [json!({"op":SECRET,"id":"b"}), json!({"id":"b"})] {
        let error = second(change);
        let operations = error["expected"]["op"].as_array().unwrap();
        assert!(operations.contains(&json!("reword")), "{error}");
    }
    second(json!(SECRET));
}

#[test]
fn input_that_is_no_object_still_tells_the_accepted_keys() {
    for input in ["", SECRET, "[\"Frostbloom\"]", "{\"query\":\"Frostbloom\""] {
        assert_eq!(malformed(&["recall"], input)["accepts"][0], "query");
        assert_eq!(malformed(&["mutate"], input)["accepts"][0], "changes");
    }
}

#[test]
fn a_wrong_request_later_in_a_stream_is_explained_too() {
    let error = malformed(
        &["recall"],
        "{\"query\":\"x\"}\n{\"text\":\"Frostbloom\"}\n",
    );
    assert_eq!(error["unknown"], json!(["text"]));
}

/// The commands an overview lists, and the examples of a help page.
fn help(args: &[&str]) -> String {
    let d = tempfile::tempdir().unwrap();
    let out = output(d.path(), args, "");
    assert!(out.status.success(), "{args:?}");
    assert!(out.stderr.is_empty());
    // Asking for help makes no store.
    assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 0);
    String::from_utf8(out.stdout).unwrap()
}

const COMMANDS: [&str; 7] = [
    "recall", "mutate", "inspect", "explore", "erase", "install", "hook",
];

#[test]
fn help_lists_every_command_and_explains_each() {
    let overview = help(&["--help"]);
    assert_eq!(overview, help(&["-h"]));
    for command in COMMANDS {
        assert!(overview.contains(&format!("\n  {command} ")), "{overview}");
        let page = help(&[command, "--help"]);
        assert_eq!(page, help(&[command, "-h"]));
        assert!(page.contains(&format!("akasha-cortex {command}")));
    }
    for op in [
        "add", "link", "weight", "pin", "replace", "reword", "merge", "remove",
    ] {
        assert!(help(&["mutate", "--help"]).contains(&format!("\n  {op}")));
    }
}

#[test]
fn every_example_in_the_help_runs_as_it_is_written() {
    let mut pages = vec![help(&["--help"])];
    pages.extend(COMMANDS.map(|command| help(&[command, "--help"])));
    let mut seen = std::collections::BTreeSet::new();
    for page in pages {
        for line in page.lines().map(str::trim) {
            let (args, input) = if let Some(rest) = line.strip_prefix("echo '") {
                let (input, args) = rest.split_once("' | akasha-cortex ").unwrap();
                (args, input)
            } else if let Some(args) = line.strip_prefix("akasha-cortex ") {
                (args, "")
            } else {
                continue;
            };
            // It downloads the model.
            if args == "install model" {
                continue;
            }
            let args: Vec<_> = args.split(' ').collect();
            let d = tempfile::tempdir().unwrap();
            let out = output(d.path(), &args, input);
            assert!(
                out.status.success(),
                "{line}: {}",
                String::from_utf8_lossy(&out.stdout)
            );
            seen.insert(args[0].to_owned());
        }
    }
    assert_eq!(seen, COMMANDS.map(String::from).into());
}
