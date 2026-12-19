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
            .env("AKASHA_DATA", &self.0)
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

    fn share(&self, dir: &Path) {
        let answer = self.command(&["share", dir.to_str().unwrap()], b"");
        assert!(answer[0].get("error").is_none(), "{answer:?}");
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
    assert_eq!(answer, json!({"version":3,"shared_files_left":0}));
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
fn the_copy_kept_of_an_imported_block_is_erased_too() {
    for merged in [false, true] {
        let d = tempfile::tempdir().unwrap();
        let home = Computer::new(d.path(), "home");
        let import = |text: &str| {
            let doc = d.path().join("a.md");
            fs::write(&doc, text).unwrap();
            let batch = home.command(&["fragment", doc.to_str().unwrap()], b"");
            fs::remove_file(&doc).unwrap();
            home.ok("mutate", batch[0].clone());
        };
        import(&format!("Ink\n\nCode {SECRET}"));
        let find = json!({"contains":SECRET});
        let leak = home.ok("inspect", find)["items"][0]["id"].clone();
        if merged {
            home.edit(json!([
                {"op":"add","id":"clean","text":"The code is in the safe."},
                {"op":"merge","id":leak,"into":"clean"}]));
        }
        home.ok("erase", json!({"ids":[leak]}));
        assert_eq!(traces(d.path()), Vec::<PathBuf>::new());
        import("Ink\n\nTea");
        let items = home.ok("inspect", json!({"type":"memory"}))["items"].clone();
        let texts: Vec<_> = items
            .as_array()
            .unwrap()
            .iter()
            .map(|e| &e["text"])
            .collect();
        assert!(texts.contains(&&json!("Ink")) && texts.contains(&&json!("Tea")));
    }
}

#[test]
fn erasing_a_memory_with_the_same_text_leaves_a_merged_block_alone() {
    let d = tempfile::tempdir().unwrap();
    let home = Computer::new(d.path(), "home");
    let import = |text: &str| {
        let doc = d.path().join("a.md");
        fs::write(&doc, text).unwrap();
        let batch = home.command(&["fragment", doc.to_str().unwrap()], b"");
        home.ok("mutate", batch[0].clone());
    };
    import("Reed dries.");
    let block = home.ok("inspect", json!({"contains":"Reed"}))["items"][0]["id"].clone();
    home.edit(json!([
        {"op":"add","id":"other","text":"Reed dries."},
        {"op":"add","id":"clean","text":"Stock needs time."},
        {"op":"merge","id":block,"into":"clean"}]));
    home.ok("erase", json!({"ids":["other"]}));
    for text in ["Reed dries.\n\nInk", "Reed dries.\n\nTea"] {
        import(text);
        assert_eq!(
            home.ok("inspect", json!({"contains":"Reed"}))["items"],
            json!([])
        );
    }
    home.ok("erase", json!({"ids":[block]}));
    assert_eq!(home.ok("erase", json!({"find":"Reed"}))["items"], json!([]));
}

#[test]
fn a_file_with_a_line_that_cannot_be_read_does_not_count_as_clean() {
    let d = tempfile::tempdir().unwrap();
    let shared = d.path().join("shared");
    let home = Computer::new(d.path(), "home");
    let work = Computer::new(d.path(), "work");
    home.share(&shared);
    seed(&home);
    let before: Vec<_> = fs::read_dir(&shared)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    work.share(&shared);
    let file = fs::read_dir(&shared)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|path| !before.contains(path))
        .unwrap();
    let cut = format!("{{\"at\":1,\"by\":\"w\",\"entry\":{{\"text\":\"{SECRET}");
    fs::write(file, cut).unwrap();
    let answer = home.ok("erase", json!({"ids":["leak"]}));
    assert_eq!(answer["shared_files_left"], 1);
    work.ids();
    let answer = home.ok("erase", json!({"ids":["leak"]}));
    assert_eq!(answer["shared_files_left"], 0);
    assert_eq!(traces(d.path()), Vec::<PathBuf>::new());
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

#[test]
fn every_computer_that_shares_the_memory_erases_it() {
    let d = tempfile::tempdir().unwrap();
    let shared = d.path().join("shared");
    let home = Computer::new(d.path(), "home");
    let work = Computer::new(d.path(), "work");
    home.share(&shared);
    work.share(&shared);
    seed(&home);
    work.edit(json!([{"op":"reword","id":"leak","text":format!("Code: {SECRET}")}]));
    let answer = home.ok("erase", json!({"ids":["leak"]}));
    assert_eq!(answer["shared_files_left"], 1);
    assert_eq!(traces(&home.0), Vec::<PathBuf>::new());
    assert_eq!(work.ids(), ["door", "kept", "show"]);
    assert_eq!(traces(d.path()), Vec::<PathBuf>::new());
    let answer = home.ok("erase", json!({"ids":["leak"]}));
    assert_eq!(answer["shared_files_left"], 0);
    assert_eq!(home.ids(), work.ids());
}

#[test]
fn an_edit_made_apart_does_not_bring_an_erased_memory_back() {
    let d = tempfile::tempdir().unwrap();
    let shared = d.path().join("shared");
    let home = Computer::new(d.path(), "home");
    let work = Computer::new(d.path(), "work");
    home.share(&shared);
    seed(&home);
    work.share(&shared);
    work.command(&["share", "--stop"], b"");
    home.ok("erase", json!({"ids":["leak"]}));
    std::thread::sleep(std::time::Duration::from_millis(5));
    work.edit(json!([
        {"op":"reword","id":"leak","text":format!("Later: {SECRET}")},
        {"op":"link","id":"late","from":"show","to":"leak"}]));
    work.share(&shared);
    for computer in [&home, &work, &home] {
        assert_eq!(computer.ids(), ["door", "kept", "show"]);
    }
    assert_eq!(traces(d.path()), Vec::<PathBuf>::new());
}

#[test]
fn a_memory_erased_before_sharing_is_erased_where_it_was_known() {
    let d = tempfile::tempdir().unwrap();
    let (old, new) = (d.path().join("old"), d.path().join("new"));
    let home = Computer::new(d.path(), "home");
    let work = Computer::new(d.path(), "work");
    home.share(&old);
    seed(&home);
    work.share(&old);
    for computer in [&home, &work] {
        computer.command(&["share", "--stop"], b"");
    }
    home.ok("erase", json!({"ids":["leak"]}));
    home.share(&new);
    assert_eq!(traces(&new), Vec::<PathBuf>::new());
    work.share(&new);
    assert_eq!(work.ids(), ["door", "kept", "show"]);
    assert_eq!(traces(&work.0), Vec::<PathBuf>::new());
    home.share(&old);
    assert_eq!(traces(&old), Vec::<PathBuf>::new());
}

#[test]
fn an_erasure_that_could_not_reach_the_shared_folder_is_finished_later() {
    let d = tempfile::tempdir().unwrap();
    let shared = d.path().join("shared");
    let away = d.path().join("away");
    let home = Computer::new(d.path(), "home");
    home.share(&shared);
    seed(&home);
    home.command(&["share", "--stop"], b"");
    fs::rename(&shared, &away).unwrap();
    home.ok("erase", json!({"ids":["leak"]}));
    assert_eq!(traces(&home.0), Vec::<PathBuf>::new());
    assert!(!traces(&away).is_empty());
    fs::rename(&away, &shared).unwrap();
    home.share(&shared);
    assert_eq!(traces(d.path()), Vec::<PathBuf>::new());
}

#[test]
fn a_shared_line_that_was_cut_short_is_erased_too() {
    let d = tempfile::tempdir().unwrap();
    let shared = d.path().join("shared");
    let home = Computer::new(d.path(), "home");
    home.share(&shared);
    seed(&home);
    let journal = fs::read_dir(&shared)
        .unwrap()
        .flatten()
        .next()
        .unwrap()
        .path();
    fs::OpenOptions::new()
        .append(true)
        .open(journal)
        .unwrap()
        .write_all(format!("{{\"id\":\"leak\",\"entry\":{{\"text\":\"{SECRET}").as_bytes())
        .unwrap();
    home.ok("erase", json!({"ids":["leak"]}));
    assert_eq!(traces(d.path()), Vec::<PathBuf>::new());
}

#[test]
fn a_version_that_knows_no_erasure_reads_it_as_a_retirement() {
    let d = tempfile::tempdir().unwrap();
    let shared = d.path().join("shared");
    let home = Computer::new(d.path(), "home");
    home.share(&shared);
    seed(&home);
    home.ok("erase", json!({"ids":["leak"]}));
    let journal = fs::read_dir(&shared)
        .unwrap()
        .flatten()
        .next()
        .unwrap()
        .path();
    let lines: Vec<Value> = fs::read_to_string(journal)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .filter(|line: &Value| line["id"] == "leak")
        .collect();
    let [mark] = lines.as_slice() else {
        panic!("{lines:?}")
    };
    assert_eq!(
        (&mark["entry"], &mark["erased"]),
        (&Value::Null, &json!(true))
    );
    assert!(mark["at"].is_i64() && mark["by"].is_string());
}
