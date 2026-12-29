use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const SECRET: &str = "hunter2-swordfish";

struct Computer(PathBuf);

impl Computer {
    fn new(dir: &Path, name: &str) -> Self {
        Self(dir.join(name))
    }

    fn command(&self, args: &[&str], input: &[u8]) -> Vec<Value> {
        let mut child = Command::new(env!("CARGO_BIN_EXE_akasha-cortex"))
            .args(args)
            .env("AKASHA_DIR", &self.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        // Not every command reads its input.
        let _ = child.stdin.take().unwrap().write_all(input);
        let output = child.wait_with_output().unwrap();
        String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn ask(&self, cmd: &str, input: Value) -> Value {
        self.command(&[cmd], input.to_string().as_bytes())[0].clone()
    }

    fn ok(&self, cmd: &str, input: Value) -> Value {
        let answer = self.ask(cmd, input);
        assert!(answer.get("error").is_none(), "{cmd}: {answer}");
        answer
    }

    fn edit(&self, changes: Value) {
        let base = self.ok("inspect", json!({}))["version"].clone();
        self.ok("mutate", json!({"base":base,"changes":changes}));
    }

    fn version(&self) -> Value {
        self.ok("inspect", json!({}))["version"].clone()
    }

    fn ids(&self) -> Vec<String> {
        self.ok("inspect", json!({"limit":1000}))["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["id"].as_str().unwrap().to_owned())
            .collect()
    }
}

/// The files below a folder that hold the secret, whatever their format.
fn traces(dir: &Path) -> Vec<PathBuf> {
    let mut found = vec![];
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(traces(&path));
        } else if fs::read(&path)
            .unwrap()
            .windows(SECRET.len())
            .any(|bytes| bytes == SECRET.as_bytes())
        {
            found.push(path);
        }
    }
    found
}

fn seed(computer: &Computer) {
    computer.ok(
        "mutate",
        json!({"changes":[
 {"op":"add","id":"leak","text":format!("The door code is {SECRET}.")},
 {"op":"add","id":"door","text":"The door has a code."},
 {"op":"add","id":"show","text":"Frost"},
 {"op":"link","id":"l","from":"door","to":"leak"},
 {"op":"link","id":"kept","from":"door","to":"show"}]}),
    );
}

#[test]
fn an_erased_memory_leaves_no_trace_in_the_data_root() {
    let d = tempfile::tempdir().unwrap();
    let home = Computer::new(d.path(), "home");
    seed(&home);
    home.edit(json!([{"op":"reword","id":"leak","text":format!("Code: {SECRET}")}]));
    assert!(!traces(d.path()).is_empty());
    let answer = home.ok("erase", json!({"ids":["leak"]}));
    assert_eq!(answer, json!({"version":home.version()}));
    assert_eq!(traces(d.path()), Vec::<PathBuf>::new());
    assert_eq!(home.ids(), ["door", "kept", "show"]);
}

#[test]
fn a_memory_retired_earlier_can_still_be_erased() {
    let d = tempfile::tempdir().unwrap();
    let home = Computer::new(d.path(), "home");
    seed(&home);
    home.edit(json!([{"op":"remove","id":"leak"}]));
    assert!(!traces(d.path()).is_empty());
    home.ok("erase", json!({"ids":["leak"]}));
    assert_eq!(traces(d.path()), Vec::<PathBuf>::new());
}

#[test]
fn a_secret_can_be_swapped_for_a_clean_memory_that_keeps_the_links() {
    let d = tempfile::tempdir().unwrap();
    let home = Computer::new(d.path(), "home");
    seed(&home);
    home.edit(json!([
        {"op":"add","id":"clean","text":"The door code is in the safe."},
        {"op":"merge","id":"leak","into":"clean"}]));
    home.ok("erase", json!({"ids":["leak"]}));
    assert_eq!(traces(d.path()), Vec::<PathBuf>::new());
    assert_eq!(home.ids(), ["clean", "door", "kept", "l", "show"]);
}

#[test]
fn an_erased_id_is_never_used_again() {
    let d = tempfile::tempdir().unwrap();
    let home = Computer::new(d.path(), "home");
    seed(&home);
    home.ok("erase", json!({"ids":["leak"]}));
    let again = json!({"changes":[{"op":"add","id":"leak","text":"Clean"}]});
    assert_eq!(home.ask("mutate", again)["error"]["code"], "retired_id");
}

#[test]
fn a_request_that_names_an_unknown_id_erases_nothing() {
    let d = tempfile::tempdir().unwrap();
    let home = Computer::new(d.path(), "home");
    seed(&home);
    let answer = home.ask("erase", json!({"ids":["leak","typo"]}));
    assert_eq!(answer["error"]["code"], "missing_entry");
    for wrong in [
        json!({}),
        json!({"ids":[]}),
        json!({"find":" "}),
        json!({"ids":["leak"],"find":"x"}),
    ] {
        assert_eq!(
            home.ask("erase", wrong)["error"]["code"],
            "malformed_request"
        );
    }
    assert_eq!(home.ids().len(), 5);
}

#[test]
fn find_names_every_entry_that_holds_a_text_now_or_held_it_before() {
    let d = tempfile::tempdir().unwrap();
    let home = Computer::new(d.path(), "home");
    seed(&home);
    home.edit(json!([
        {"op":"add","id":"gone","text":SECRET},
        {"op":"add","id":"fixed","text":SECRET},
        {"op":"add","id":"origin","text":"Ink","source":format!("mail:{SECRET}")}]));
    home.edit(json!([
        {"op":"remove","id":"gone"},
        {"op":"reword","id":"fixed","text":"Clean"}]));
    let found = home.ok("erase", json!({"find":SECRET}));
    assert_eq!(
        found["items"],
        json!([
            {"id":"fixed","current":false},
            {"id":"gone","current":false},
            {"id":"leak","current":true},
            {"id":"origin","current":true}])
    );
    assert!(!found.to_string().contains(SECRET));
    home.ok("erase", json!({"ids":["fixed","gone","leak","origin"]}));
    assert_eq!(home.ok("erase", json!({"find":SECRET}))["items"], json!([]));
    assert_eq!(traces(d.path()), Vec::<PathBuf>::new());
}

/// What a service that synchronizes a folder leaves when two computers changed
/// the same file apart.
fn second_version(computer: &Computer, text: &str) -> PathBuf {
    let data = computer.0.join("cortex/data");
    let file = data.join("leak 2.json");
    let mut version: Value = json!({"id":"leak","created":"2026-01-01T00:00:00Z"});
    version["updated"] = version["created"].clone();
    version["text"] = json!(text);
    fs::write(&file, version.to_string()).unwrap();
    file
}

#[test]
fn a_version_that_arrives_from_elsewhere_does_not_bring_an_erased_memory_back() {
    let d = tempfile::tempdir().unwrap();
    let home = Computer::new(d.path(), "home");
    seed(&home);
    home.ok("erase", json!({"ids":["leak"]}));
    let late = second_version(&home, SECRET);
    assert_eq!(home.ids(), ["door", "kept", "show"]);
    let found = home.ok("recall", json!({"query":SECRET}));
    assert_eq!(found["items"], json!([]));
    home.edit(json!([{"op":"reword","id":"show","text":"Frost show"}]));
    assert!(!late.exists());
    // To ask for it after the erasure is to say it again.
    home.ok("erase", json!({"usage":true}));
    assert_eq!(traces(d.path()), Vec::<PathBuf>::new());
}

#[test]
fn a_late_version_does_not_bring_back_a_link_to_an_erased_memory() {
    let d = tempfile::tempdir().unwrap();
    let home = Computer::new(d.path(), "home");
    seed(&home);
    let says = json!([{"op":"link","id":"why","from":"door","to":"leak","source":SECRET}]);
    home.edit(says);
    let data = home.0.join("cortex/data");
    let before = fs::read(data.join("door.json")).unwrap();
    home.ok("erase", json!({"ids":["leak"]}));
    assert_eq!(traces(d.path()), Vec::<PathBuf>::new());
    let late = data.join("door 2.json");
    fs::write(&late, before).unwrap();
    assert_eq!(home.ok("erase", json!({"find":SECRET}))["items"], json!([]));
    home.edit(json!([{"op":"reword","id":"show","text":"Frost show"}]));
    assert_eq!(traces(d.path()), Vec::<PathBuf>::new());
    let shown = home.ok("inspect", json!({"ids":["door 2"]}));
    assert_eq!(shown["items"][0]["copy_of"], "door");
    assert!(late.exists());
}

#[test]
fn an_erasure_wins_also_when_its_mark_is_the_second_version() {
    let d = tempfile::tempdir().unwrap();
    let home = Computer::new(d.path(), "home");
    seed(&home);
    let data = home.0.join("cortex/data");
    let mark = json!({"id":"leak","erased":"2026-01-01T00:00:00Z"});
    fs::write(data.join("leak 2.json"), mark.to_string()).unwrap();
    assert_eq!(home.ids(), ["door", "kept", "show"]);
    home.edit(json!([{"op":"reword","id":"show","text":"Frost show"}]));
    assert_eq!(traces(d.path()), Vec::<PathBuf>::new());
    assert!(!data.join("leak 2.json").exists());
    let again = json!({"changes":[{"op":"add","id":"leak","text":"Clean"}]});
    assert_eq!(home.ask("mutate", again)["error"]["code"], "retired_id");
}

#[test]
fn erasing_a_memory_takes_its_second_versions_along() {
    let d = tempfile::tempdir().unwrap();
    let home = Computer::new(d.path(), "home");
    seed(&home);
    second_version(&home, &format!("{SECRET} once more"));
    home.ok("erase", json!({"ids":["leak"]}));
    assert_eq!(traces(d.path()), Vec::<PathBuf>::new());
}

#[test]
fn a_secret_in_a_link_goes_with_the_link() {
    let d = tempfile::tempdir().unwrap();
    let home = Computer::new(d.path(), "home");
    home.ok(
        "mutate",
        json!({"changes":[
 {"op":"add","id":"a","text":"Ink"},
 {"op":"add","id":"b","text":"Reed"},
 {"op":"link","id":"l","from":"a","to":"b","source":SECRET}]}),
    );
    let found = home.ok("erase", json!({"find":SECRET}));
    assert_eq!(found["items"], json!([{"id":"l","current":true}]));
    home.ok("erase", json!({"ids":["l"]}));
    assert_eq!(traces(d.path()), Vec::<PathBuf>::new());
    assert_eq!(home.ids(), ["a", "b"]);
    let again = json!([{"op":"link","id":"l","from":"a","to":"b"}]);
    let base = home.version();
    let again = home.ask("mutate", json!({"base":base,"changes":again}));
    assert_eq!(again["error"]["code"], "retired_id");
}

#[test]
fn a_late_version_does_not_bring_back_an_erased_link() {
    let d = tempfile::tempdir().unwrap();
    let home = Computer::new(d.path(), "home");
    seed(&home);
    home.edit(json!([{"op":"link","id":"why","from":"door","to":"show","source":SECRET}]));
    let data = home.0.join("cortex/data");
    let before = fs::read(data.join("door.json")).unwrap();
    home.ok("erase", json!({"ids":["why"]}));
    fs::write(data.join("door 2.json"), before).unwrap();
    let found = home.ok("erase", json!({"find":SECRET}));
    let ids: Vec<_> = found["items"].as_array().unwrap().iter().collect();
    assert_eq!(ids, [&json!({"id":"leak","current":true})]);
    home.ok("erase", json!({"ids":["leak"]}));
    assert_eq!(traces(d.path()), Vec::<PathBuf>::new());
}

#[test]
fn a_link_erased_after_a_merge_does_not_come_back_with_an_older_version() {
    let d = tempfile::tempdir().unwrap();
    let home = Computer::new(d.path(), "home");
    let add = json!({"changes":[
 {"op":"add","id":"a","text":"Ink"},
 {"op":"add","id":"b","text":"Reed"},
 {"op":"add","id":"c","text":"Frost"},
 {"op":"link","id":"l","from":"a","to":"c","source":SECRET}]});
    home.ok("mutate", add);
    let data = home.0.join("cortex/data");
    let before = fs::read(data.join("a.json")).unwrap();
    home.edit(json!([{"op":"merge","id":"a","into":"b"}]));
    home.ok("erase", json!({"ids":["l"]}));
    fs::write(data.join("a 2.json"), before).unwrap();
    assert_eq!(home.ok("erase", json!({"find":SECRET}))["items"], json!([]));
    home.edit(json!([{"op":"reword","id":"c","text":"Frost show"}]));
    assert_eq!(traces(d.path()), Vec::<PathBuf>::new());
}

#[cfg(unix)]
#[test]
fn an_erasure_reaches_a_file_that_cannot_be_read() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let home = Computer::new(d.path(), "home");
    seed(&home);
    let data = home.0.join("cortex/data");
    fs::set_permissions(data.join("leak.json"), fs::Permissions::from_mode(0o000)).unwrap();
    let mark = json!({"id":"leak","erased":"2026-01-01T00:00:00Z"});
    fs::write(data.join("leak 2.json"), mark.to_string()).unwrap();
    home.edit(json!([{"op":"reword","id":"show","text":"Frost show"}]));
    assert_eq!(traces(d.path()), Vec::<PathBuf>::new());
    assert!(!data.join("leak 2.json").exists());
    assert_eq!(home.ids(), ["door", "kept", "show"]);
}
