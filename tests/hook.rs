//! What a hook of an agent is told.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn ask(root: &Path, cmd: &str, input: Value) -> (bool, Value) {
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
    let answer = serde_json::from_slice(&output.stdout).unwrap();
    (output.status.success(), answer)
}
fn ok(root: &Path, cmd: &str, input: Value) -> Value {
    let (ok, answer) = ask(root, cmd, input);
    assert!(ok, "{cmd}: {answer}");
    answer
}
/// What the agent gets to read, or nothing.
fn told(root: &Path, event: &str, more: Value) -> Option<String> {
    let mut input = json!({"hook_event_name":event,"session_id":"s1","cwd":"/","unknown":1});
    let members = more.as_object().unwrap().clone();
    input.as_object_mut().unwrap().extend(members);
    let answer = ok(root, "hook", input);
    if answer == json!({}) {
        return None;
    }
    let output = &answer["hookSpecificOutput"];
    assert_eq!(output["hookEventName"], event);
    Some(output["additionalContext"].as_str().unwrap().to_owned())
}
fn start(root: &Path) -> String {
    told(root, "SessionStart", json!({"source":"startup"})).unwrap()
}
fn prompt(root: &Path, text: &str) -> Option<String> {
    told(root, "UserPromptSubmit", json!({"prompt":text}))
}
fn seed(root: &Path) {
    ok(
        root,
        "mutate",
        json!({"changes":[
 {"op":"add","id":"proof","text":"「校正の下処理して」と言われたら、試し刷りを乾かし、翌朝に裁断する。"},
 {"op":"add","id":"rule","text":"Never print on Sundays.","pinned":true},
 {"op":"add","id":"frost","text":"Frost gallery samples go on white reed stock."},
 {"op":"add","id":"dry","text":"Coated proofs dry overnight."},
 {"op":"link","id":"l","from":"frost","to":"dry"}]}),
    );
}

#[test]
fn a_session_starts_with_the_pinned_memories() {
    let d = tempfile::tempdir().unwrap();
    seed(d.path());
    let text = start(d.path());
    assert!(text.contains("- Never print on Sundays. {id: rule}"));
    assert!(!text.contains("reed"));
    assert!(text.contains("4 memories"), "{text}");
}

#[test]
fn a_session_is_told_that_nothing_is_pinned_or_recorded() {
    let d = tempfile::tempdir().unwrap();
    // Silence would look like a hook that failed.
    let text = start(d.path());
    assert!(text.contains("No memory is pinned"), "{text}");
    assert!(text.contains("0 memories"), "{text}");
}

#[test]
fn a_session_is_told_when_the_pinned_memories_cannot_be_read() {
    let d = tempfile::tempdir().unwrap();
    seed(d.path());
    fs::write(d.path().join("cortex/config.toml"), "wrong").unwrap();
    let text = start(d.path());
    assert!(text.contains("could not be loaded"), "{text}");
}

#[test]
fn a_session_is_told_which_memories_cannot_be_read() {
    let d = tempfile::tempdir().unwrap();
    seed(d.path());
    fs::write(d.path().join("cortex/data/rule.json"), "{").unwrap();
    let text = start(d.path());
    assert!(text.contains("cannot be read: rule"), "{text}");
}

#[test]
fn a_prompt_brings_the_memory_it_is_about() {
    let d = tempfile::tempdir().unwrap();
    seed(d.path());
    let text = prompt(d.path(), "校正の下処理して").unwrap();
    assert!(text.contains("翌朝に裁断する。 {id: proof}"));
    assert!(!text.contains("Frost"));
    let text = prompt(d.path(), "Send the Frost gallery samples").unwrap();
    assert!(text.contains("{id: frost}"));
    // A link alone is for an agent that goes on asking.
    assert!(!text.contains("{id: dry}"));
}

#[test]
fn a_prompt_that_shares_only_common_words_brings_nothing() {
    let d = tempfile::tempdir().unwrap();
    seed(d.path());
    for text in [
        "Rust のエラー処理",
        "それもして",
        "やって",
        "reed",
        "go on",
        "",
        "Please rewrite the parser so that every token keeps its span, and go on with white space",
    ] {
        assert_eq!(prompt(d.path(), text), None, "{text}");
    }
}

#[test]
fn a_prompt_the_person_did_not_write_brings_nothing() {
    let d = tempfile::tempdir().unwrap();
    seed(d.path());
    for text in [
        "/ship Frost gallery samples",
        "<task-notification>Frost gallery samples</task-notification>",
    ] {
        assert_eq!(prompt(d.path(), text), None, "{text}");
    }
}

#[test]
fn a_memory_is_brought_once_until_the_conversation_starts_over() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    seed(p);
    start(p);
    assert!(prompt(p, "Frost gallery samples").is_some());
    assert_eq!(prompt(p, "Frost gallery samples"), None);
    let other = json!({"session_id":"s2","prompt":"Frost gallery samples"});
    assert!(told(p, "UserPromptSubmit", other).is_some());
    // A compaction drops what was brought before.
    told(p, "SessionStart", json!({"source":"compact"}));
    assert!(prompt(p, "Frost gallery samples").is_some());
}

#[test]
fn a_pinned_memory_is_not_brought_again() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    seed(p);
    fs::write(p.join("cortex/config.toml"), "usage = false").unwrap();
    assert_eq!(prompt(p, "Never print on Sundays"), None);
}

#[test]
fn a_corrected_memory_comes_with_its_correction() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    seed(p);
    ok(
        p,
        "mutate",
        json!({"changes":[{"op":"add","id":"new","text":"Now it is blue."},{"op":"link","id":"c","from":"new","to":"frost","kind":"corrects"}]}),
    );
    let text = prompt(p, "Frost gallery samples").unwrap();
    assert!(text.find("{id: new}").unwrap() < text.find("{id: frost, corrected by new}").unwrap());
}

#[test]
fn a_corrected_rule_does_not_stand_alone() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    seed(p);
    fs::write(p.join("cortex/config.toml"), "usage = false").unwrap();
    for pinned in [false, true] {
        let id = format!("new-{pinned}");
        ok(
            p,
            "mutate",
            json!({"changes":[{"op":"add","id":id,"text":"Printing on Sundays is fine.","pinned":pinned},{"op":"link","id":format!("c-{pinned}"),"from":id,"to":"rule","kind":"corrects"}]}),
        );
    }
    let text = start(p);
    let old = text.find("{id: rule, corrected by new-false, new-true}");
    for id in ["new-false", "new-true"] {
        let new = format!("- Printing on Sundays is fine. {{id: {id}}}");
        assert_eq!(text.matches(&new).count(), 1, "{text}");
        assert!(text.find(&new) < old, "{text}");
    }
    // The session has them all already.
    assert_eq!(prompt(p, "Never printing on Sundays is fine"), None);
}

#[test]
fn what_a_prompt_brings_is_little() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let long = "Frost gallery samples 紙".repeat(400);
    let changes: Vec<_> = (0..9)
        .map(|n| json!({"op":"add","id":format!("m{n}"),"text":long}))
        .chain((0..30).map(|n| json!({"op":"add","id":format!("o{n}"),"text":"else"})))
        .collect();
    ok(p, "mutate", json!({"changes":changes}));
    let text = prompt(p, "Frost gallery samples").unwrap();
    assert_eq!(text.matches("{id: m").count(), 3);
    assert!(text.chars().count() < 3000, "{}", text.chars().count());
    assert!(text.contains('…'));
}

#[test]
fn a_reminder_is_counted_without_the_prompt() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    seed(p);
    start(p);
    prompt(p, "Send Frost gallery samples to Hanako").unwrap();
    prompt(p, "Nothing of this is known").ok_or(()).unwrap_err();
    let record = fs::read_to_string(p.join("cortex/usage.jsonl")).unwrap();
    assert!(!record.contains("Hanako") && !record.contains("Nothing"));
    let told = ok(p, "inspect", json!({"aggregate":"usage"}));
    assert_eq!(told["recalls"], 0);
    assert_eq!(told["reminders"], 1);
    assert_eq!(told["items"], json!([{"id":"frost","times":1}]));
}

#[test]
fn an_event_that_means_nothing_here_is_answered_with_nothing() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(told(d.path(), "Stop", json!({})), None);
    let (done, answer) = ask(d.path(), "hook", json!({"prompt":"Frost"}));
    assert!(!done);
    assert_eq!(answer["error"]["missing"], json!(["hook_event_name"]));
}

#[test]
fn a_prompt_that_cannot_be_looked_up_fails_without_blocking() {
    let d = tempfile::tempdir().unwrap();
    seed(d.path());
    fs::write(d.path().join("cortex/config.toml"), "wrong").unwrap();
    let request = json!({"hook_event_name":"UserPromptSubmit","prompt":"Frost gallery samples"});
    let (done, answer) = ask(d.path(), "hook", request);
    assert!(!done);
    assert_eq!(answer["error"]["code"], "invalid_configuration");
}

/// The plugin has to work where the agent sees neither the CLI nor its PATH.
#[cfg(unix)]
#[test]
fn the_plugin_asks_the_cli_and_tells_when_it_is_missing() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let hooks: Value =
        serde_json::from_str(&fs::read_to_string(root.join("hooks/hooks.json")).unwrap()).unwrap();
    let d = tempfile::tempdir().unwrap();
    seed(d.path());
    let run = |event: &str, path: &str, home: &Path| {
        let command = &hooks["hooks"][event][0]["hooks"][0]["command"];
        let mut child = Command::new("/bin/sh")
            .args(["-c", command.as_str().unwrap()])
            .env("CLAUDE_PLUGIN_ROOT", root)
            .env("PATH", path)
            .env("HOME", home)
            .env("AKASHA_DIR", d.path())
            .env("HOMEBREW_PREFIX", "/nowhere")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let input = json!({"hook_event_name":event,"session_id":"s","prompt":"校正の下処理して"});
        let mut stdin = child.stdin.take().unwrap();
        let _ = stdin.write_all(input.to_string().as_bytes());
        drop(stdin);
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let cli = Path::new(env!("CARGO_BIN_EXE_akasha-cortex"));
    let home = d.path().join("home");
    fs::create_dir_all(home.join(".local/bin")).unwrap();
    assert!(run("SessionStart", "/usr/bin:/bin", &home).contains("not installed"));
    assert_eq!(run("UserPromptSubmit", "/usr/bin:/bin", &home), "");
    std::os::unix::fs::symlink(cli, home.join(".local/bin/akasha-cortex")).unwrap();
    assert!(run("SessionStart", "/usr/bin:/bin", &home).contains("Sundays"));
    assert!(run("UserPromptSubmit", "/usr/bin:/bin", &home).contains("{id: proof}"));
}
