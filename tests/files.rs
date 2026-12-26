//! Every memory is one file, and the files are all there is.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

struct Cortex(PathBuf);

impl Cortex {
    fn ask(&self, args: &[&str], input: Value) -> Value {
        let mut child = Command::new(env!("CARGO_BIN_EXE_akasha-cortex"))
            .args(args)
            .env("AKASHA_DIR", &self.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        // Not every command reads its input.
        let _ = child
            .stdin
            .take()
            .unwrap()
            .write_all(input.to_string().as_bytes());
        let output = child.wait_with_output().unwrap();
        serde_json::from_slice(&output.stdout).unwrap()
    }

    fn ok(&self, cmd: &str, input: Value) -> Value {
        let answer = self.ask(&[cmd], input);
        assert!(answer.get("error").is_none(), "{cmd}: {answer}");
        answer
    }

    fn code(&self, cmd: &str, input: Value) -> Value {
        self.ask(&[cmd], input)["error"]["code"].clone()
    }

    fn add(&self, changes: Value) {
        self.ok("mutate", json!({"changes":changes}));
    }

    fn edit(&self, changes: Value) -> Value {
        let base = self.ok("inspect", json!({"ids":[]}))["version"].clone();
        self.ask(&["mutate"], json!({"base":base,"changes":changes}))
    }

    fn settle(&self, settings: &str) {
        self.ok("inspect", json!({}));
        fs::write(self.0.join("cortex/config.toml"), settings).unwrap();
    }

    fn data(&self) -> PathBuf {
        self.0.join("cortex/data")
    }

    fn file(&self, name: &str) -> Value {
        serde_json::from_slice(&fs::read(self.data().join(name)).unwrap()).unwrap()
    }
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn ids(answer: &Value) -> Vec<&str> {
    let items = answer["items"].as_array();
    let items = items.unwrap_or_else(|| panic!("{answer}"));
    items.iter().map(|i| i["id"].as_str().unwrap()).collect()
}

/// `work`, which reads what `home` keeps as `private`.
fn pair(dir: &Path) -> (Cortex, Cortex) {
    let (home, work) = (Cortex(dir.join("home")), Cortex(dir.join("work")));
    home.ok("inspect", json!({}));
    let folder = home.data();
    work.settle(&format!("[references]\nprivate = {folder:?}\n"));
    (home, work)
}

#[test]
fn a_memory_and_its_links_lie_in_one_file() {
    let d = tempfile::tempdir().unwrap();
    let cortex = Cortex(d.path().into());
    cortex.add(json!([
        {"op":"add","id":"Dry/reed".replace('/', " "),"text":"Reed","source":"s","pinned":true},
        {"op":"add","id":"紙","text":"Paper"},
        {"op":"link","id":"l","from":"Dry reed","to":"紙","weight":0.5}]));
    assert_eq!(
        names(&cortex.data()),
        ["%44ry%20reed.json", "%e7%b4%99.json"]
    );
    let file = cortex.file("%44ry%20reed.json");
    assert_eq!(file["id"], "Dry reed");
    assert_eq!(file["text"], "Reed");
    assert_eq!(file["pinned"], true);
    assert_eq!(
        file["links"],
        json!([{"id":"l","to":"紙","kind":"related","weight":0.5}])
    );
}

#[test]
fn only_the_files_that_say_something_new_are_written() {
    let d = tempfile::tempdir().unwrap();
    let cortex = Cortex(d.path().into());
    cortex.add(json!([
        {"op":"add","id":"a","text":"Frost"},
        {"op":"add","id":"b","text":"Reed"}]));
    let file = cortex.data().join("b.json");
    let before = fs::metadata(&file).unwrap().modified().unwrap();
    cortex.edit(json!([{"op":"reword","id":"a","text":"Frost show"}]));
    assert_eq!(fs::metadata(&file).unwrap().modified().unwrap(), before);
}

#[test]
fn deleting_the_cache_loses_nothing() {
    let d = tempfile::tempdir().unwrap();
    let cortex = Cortex(d.path().into());
    cortex.add(json!([
        {"op":"add","id":"a","text":"Frost"},
        {"op":"add","id":"b","text":"Reed"},
        {"op":"link","id":"l","from":"a","to":"b"}]));
    let before = cortex.ok("inspect", json!({}));
    fs::remove_dir_all(d.path().join("cortex/cache")).unwrap();
    assert_eq!(cortex.ok("inspect", json!({})), before);
}

#[test]
fn what_a_memory_said_before_stays_in_its_file() {
    let d = tempfile::tempdir().unwrap();
    let cortex = Cortex(d.path().into());
    cortex.add(json!([{"op":"add","id":"a","text":"Frost","source":"s"}]));
    cortex.edit(json!([{"op":"reword","id":"a","text":"Frost show"}]));
    cortex.edit(json!([{"op":"replace","id":"a","text":"Reed"}]));
    cortex.edit(json!([{"op":"pin","id":"a","pinned":true}]));
    let history = cortex.ok("inspect", json!({"history":"a"}));
    let said: Vec<_> = history["items"].as_array().unwrap().iter().collect();
    assert_eq!(said.len(), 2);
    assert_eq!(
        (&said[0]["text"], &said[0]["source"]),
        (&json!("Frost"), &json!("s"))
    );
    assert_eq!(said[1]["text"], "Frost show");
    assert_eq!(history["text"], "Reed");
    assert!(history.get("retired").is_none());
    cortex.edit(json!([{"op":"remove","id":"a"}]));
    let history = cortex.ok("inspect", json!({"history":"a"}));
    assert_eq!(history["text"], "Reed");
    assert!(history["retired"].is_string());
    assert_eq!(ids(&cortex.ok("inspect", json!({}))), [""; 0]);
    assert_eq!(
        cortex.code("inspect", json!({"history":"none"})),
        "missing_entry"
    );
}

#[test]
fn a_batch_with_a_key_is_applied_once() {
    let d = tempfile::tempdir().unwrap();
    let cortex = Cortex(d.path().into());
    let batch = json!({"key":"note-1","changes":[
        {"op":"add","id":"a","text":"Frost"},
        {"op":"add","id":"b","text":"Reed"},
        {"op":"link","id":"l","from":"a","to":"b"}]});
    assert_eq!(cortex.ok("mutate", batch.clone())["applied"], true);
    cortex.edit(json!([{"op":"remove","id":"b"},{"op":"reword","id":"a","text":"Ink"}]));
    let before = cortex.ok("inspect", json!({}));
    assert_eq!(cortex.ok("mutate", batch.clone())["applied"], false);
    assert_eq!(cortex.ok("inspect", json!({})), before);
    let mut other = batch.clone();
    other["changes"][0]["text"] = json!("Snow");
    assert_eq!(cortex.code("mutate", other), "key_reused");
    // A crash after the first file.
    fs::remove_file(cortex.data().join("b.json")).unwrap();
    assert_eq!(cortex.ok("mutate", batch)["applied"], true);
    let items = cortex.ok("inspect", json!({"fields":["id","text"]}))["items"].clone();
    assert_eq!(
        items,
        json!([{"id":"a","text":"Ink"},{"id":"b","text":"Reed"}])
    );
    for changes in [
        json!([{"op":"link","id":"m","from":"a","to":"b"}]),
        json!([{"op":"add","id":"c","text":"Snow"},{"op":"link","id":"m","from":"a","to":"c"}]),
    ] {
        let batch = json!({"key":"note-2","changes":changes});
        assert_eq!(cortex.code("mutate", batch), "malformed_request");
    }
}

#[test]
fn two_versions_of_one_memory_are_both_kept_until_they_are_merged() {
    let d = tempfile::tempdir().unwrap();
    let cortex = Cortex(d.path().into());
    cortex.add(json!([
        {"op":"add","id":"dry","text":"Reed dries overnight"},
        {"op":"add","id":"show","text":"Frost"},
        {"op":"link","id":"l","from":"dry","to":"show"}]));
    let mut other = cortex.file("dry.json");
    other["text"] = json!("Reed dries in two nights");
    fs::write(cortex.data().join("dry 2.json"), other.to_string()).unwrap();
    let found = cortex.ok("recall", json!({"query":"dries","exclude":["show"]}));
    assert_eq!(ids(&found), ["dry", "dry 2"]);
    assert_eq!(found["items"][1]["copy_of"], "dry");
    let links = cortex.ok("inspect", json!({"type":"link","fields":["id","from"]}));
    assert_eq!(
        links["items"],
        json!([{"id":"dry 2:l","from":"dry 2"},{"id":"l","from":"dry"}])
    );
    cortex.edit(json!([
        {"op":"reword","id":"dry","text":"Reed dries in one or two nights"},
        {"op":"merge","id":"dry 2","into":"dry"}]));
    let left = cortex.ok("inspect", json!({}));
    assert_eq!(ids(&left), ["dry", "l", "show"]);
    assert_eq!(left["items"][0].get("copy_of"), None);
    assert_eq!(
        names(&cortex.data()),
        ["dry%202.json", "dry.json", "show.json"]
    );
}

#[test]
fn a_file_that_cannot_be_read_is_named_and_never_overwritten() {
    let d = tempfile::tempdir().unwrap();
    let cortex = Cortex(d.path().into());
    cortex.add(json!([
        {"op":"add","id":"a","text":"Frost"},
        {"op":"add","id":"b","text":"Frost"}]));
    let file = cortex.data().join("a.json");
    let mut newer = cortex.file("a.json");
    newer["from_a_newer_version"] = json!(1);
    for content in [newer.to_string().as_str(), "{", ""] {
        fs::write(&file, content).unwrap();
        let found = cortex.ok("recall", json!({"query":"Frost"}));
        assert_eq!(ids(&found), ["b"]);
        assert_eq!(found["unreadable"], json!(["a"]));
        let again = json!([{"op":"add","id":"a","text":"Reed"}]);
        assert_eq!(cortex.edit(again)["error"]["code"], "unreadable_memory");
        cortex.edit(json!([{"op":"reword","id":"b","text":content.len().to_string()+" Frost"}]));
        assert_eq!(fs::read_to_string(&file).unwrap(), content);
    }
    fs::remove_file(&file).unwrap();
    fs::write(cortex.data().join(".a.json.icloud"), "").unwrap();
    assert_eq!(cortex.ok("inspect", json!({}))["unreadable"], json!(["a"]));
    cortex.ok("erase", json!({"ids":["a"]}));
}

#[test]
fn a_file_named_like_another_memory_keeps_what_it_says() {
    let d = tempfile::tempdir().unwrap();
    let cortex = Cortex(d.path().into());
    cortex.add(json!([{"op":"add","id":"a","text":"Ink"}]));
    fs::rename(cortex.data().join("a.json"), cortex.data().join("b.json")).unwrap();
    let answer = cortex.edit(json!([
        {"op":"add","id":"c","text":"Reed"},
        {"op":"add","id":"b","text":"Frost"}]));
    assert_eq!(answer["error"]["code"], "retired_id");
    let shown = cortex.ok("inspect", json!({}));
    assert_eq!(ids(&shown), ["a"]);
    assert_eq!(shown["items"][0]["text"], "Ink");
}

#[test]
fn two_settings_that_share_a_folder_wait_for_each_other() {
    let d = tempfile::tempdir().unwrap();
    let shared = d.path().join("shared");
    fs::create_dir(&shared).unwrap();
    let both = ["home", "work"].map(|name| Cortex(d.path().join(name)));
    for cortex in &both {
        cortex.settle(&format!("data = {shared:?}\n"));
    }
    let held = fs::File::open(&shared).unwrap();
    held.lock().unwrap();
    std::thread::scope(|scope| {
        let adding = [(&both[0], "a"), (&both[1], "b")].map(|(cortex, id)| {
            scope.spawn(move || cortex.add(json!([{"op":"add","id":id,"text":"Ink"}])))
        });
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!(names(&shared), Vec::<String>::new());
        held.unlock().unwrap();
        for done in adding {
            done.join().unwrap();
        }
    });
    assert_eq!(names(&shared).len(), 2);
}

#[test]
fn an_id_has_to_fit_a_file_name() {
    let d = tempfile::tempdir().unwrap();
    let cortex = Cortex(d.path().into());
    for id in ["a/b".to_owned(), "x".repeat(201), "紙".repeat(23)] {
        let batch = json!({"changes":[{"op":"add","id":id,"text":"Frost"}]});
        assert_eq!(cortex.code("mutate", batch), "invalid_id");
    }
    cortex.add(json!([
        {"op":"add","id":"x".repeat(200),"text":"Frost"},
        {"op":"add","id":".hidden","text":"Frost"},
        {"op":"add","id":"%41","text":"Frost"},
        {"op":"add","id":"A","text":"Frost"},
        {"op":"add","id":"a","text":"Frost"}]));
    assert_eq!(
        cortex.ok("inspect", json!({"aggregate":"count"}))["count"],
        5
    );
}

#[test]
fn the_folder_the_settings_name_holds_the_memories() {
    let d = tempfile::tempdir().unwrap();
    let cortex = Cortex(d.path().join("akasha"));
    let elsewhere = d.path().join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    cortex.settle(&format!("data = {elsewhere:?}\n"));
    cortex.add(json!([{"op":"add","id":"a","text":"Frost"}]));
    assert_eq!(names(&elsewhere), ["a.json"]);
    assert_eq!(names(&cortex.data()), [""; 0]);
}

#[test]
fn own_and_referenced_memories_are_found_together() {
    let d = tempfile::tempdir().unwrap();
    let (home, work) = pair(d.path());
    home.add(json!([
        {"op":"add","id":"same","text":"Frost dries overnight"},
        {"op":"add","id":"best","text":"Frost gallery","pinned":true},
        {"op":"add","id":"paper","text":"Reed stock"},
        {"op":"link","id":"l","from":"best","to":"paper"}]));
    work.add(json!([
        {"op":"add","id":"same","text":"Frost dries overnight"},
        {"op":"add","id":"zinc","text":"Use zinc plates","pinned":true}]));
    let found = work.ok("recall", json!({"query":"Frost gallery"}));
    assert_eq!(
        ids(&found),
        ["private/best", "private/paper", "same", "private/same"]
    );
    assert_eq!(found["items"][0]["record"], "private");
    assert_eq!(found["items"][2].get("record"), None);
    assert_eq!(
        found["items"][1]["via"],
        json!({"from":"private/best","link":"private/l"})
    );
    let next = work.ok("recall", json!({"from":"private/best"}));
    assert_eq!(ids(&next)[0], "private/paper");
    let pinned = json!({"pinned":true,"fields":["id","text"],"limit":1});
    let mut answer = work.ok("inspect", pinned.clone());
    assert_eq!(ids(&answer), ["zinc"]);
    let mut rest = pinned;
    rest["after"] = answer["next"].take();
    rest["version"] = answer["version"].take();
    assert_eq!(ids(&work.ok("inspect", rest)), ["private/best"]);
    let one = work.ok("inspect", json!({"history":"private/best"}));
    assert_eq!(one["text"], "Frost gallery");
}

#[test]
fn a_reference_is_never_changed() {
    let d = tempfile::tempdir().unwrap();
    let (home, work) = pair(d.path());
    home.add(json!([
        {"op":"add","id":"a","text":"Frost"},
        {"op":"add","id":"b","text":"Reed"},
        {"op":"link","id":"l","from":"a","to":"b"}]));
    work.add(json!([{"op":"add","id":"w","text":"Frost"}]));
    let files = || {
        names(&home.data())
            .iter()
            .map(|name| fs::read(home.data().join(name)).unwrap())
            .collect::<Vec<_>>()
    };
    let before = files();
    for change in [
        json!({"op":"replace","id":"private/a","text":"Ink"}),
        json!({"op":"reword","id":"private/a","text":"Ink"}),
        json!({"op":"pin","id":"private/a","pinned":true}),
        json!({"op":"weight","id":"private/l","weight":0.5}),
        json!({"op":"remove","id":"private/a"}),
        json!({"op":"merge","id":"private/a","into":"w"}),
        json!({"op":"merge","id":"w","into":"private/a"}),
        json!({"op":"link","id":"m","from":"private/a","to":"w"}),
    ] {
        let error = work.edit(json!([change]))["error"].clone();
        assert_eq!(error["code"], "foreign_record", "{change}");
        assert!(error["message"].as_str().unwrap().contains("corrects"));
    }
    assert_eq!(
        work.code("erase", json!({"ids":["private/a"]})),
        "foreign_record"
    );
    let shown = work.ask(&["explore", "--batch"], json!({}));
    assert_eq!(ids(&shown), ["w"]);
    assert_eq!(files(), before);
}

#[test]
fn a_correction_is_read_directly_before_what_it_corrects() {
    let d = tempfile::tempdir().unwrap();
    let (home, work) = pair(d.path());
    home.add(json!([
        {"op":"add","id":"frost","text":"Frost gallery proofs"},
        {"op":"add","id":"dry","text":"Frost proofs dry one night"}]));
    work.add(json!([
        {"op":"add","id":"dry","text":"Now it takes two nights"},
        {"op":"link","id":"c","from":"dry","to":"private/dry","kind":"corrects"}]));
    let found = work.ok("recall", json!({"query":"Frost proofs dry"}));
    assert_eq!(ids(&found), ["dry", "private/dry", "private/frost"]);
    assert_eq!(
        found["items"][0]["via"],
        json!({"from":"private/dry","link":"c"})
    );
    let one = work.ok("recall", json!({"query":"Frost proofs dry","limit":1}));
    assert_eq!(ids(&one), ["dry"]);
    assert_eq!(one["limited"], true);
    let next = work.ok("recall", json!({"from":"private/dry"}));
    assert_eq!(ids(&next)[0], "dry");
    let near = work.ok("recall", json!({"from":"private/frost"}));
    assert_eq!(ids(&near), ["dry", "private/dry"]);
    assert_eq!(
        near["items"][0]["via"],
        json!({"from":"private/dry","link":"c"})
    );
    // Whoever starts from the correction has read it.
    let back = work.ok("recall", json!({"from":"dry","exclude":["private/frost"]}));
    assert_eq!(ids(&back), ["private/dry"]);
    work.edit(json!([{"op":"weight","id":"c","weight":0}]));
    let without = work.ok("recall", json!({"query":"Frost proofs dry"}));
    assert_eq!(ids(&without), ["private/dry", "private/frost"]);
    work.edit(json!([{"op":"weight","id":"c","weight":1}]));
    // Finding the correction does not bring back what was wrong.
    let new = work.ok("recall", json!({"query":"two nights","limit":5}));
    assert_eq!(ids(&new), ["dry"]);
}

#[test]
fn a_reference_that_is_away_takes_nothing_along() {
    let d = tempfile::tempdir().unwrap();
    let (home, work) = pair(d.path());
    home.add(json!([{"op":"add","id":"a","text":"Frost"}]));
    work.add(json!([
        {"op":"add","id":"w","text":"Frost"},
        {"op":"link","id":"l","from":"w","to":"private/a"}]));
    let away = d.path().join("away");
    fs::rename(&home.0, &away).unwrap();
    let found = work.ok("recall", json!({"query":"Frost"}));
    assert_eq!(ids(&found), ["w"]);
    assert_eq!(found.get("unreadable"), None);
    work.edit(json!([{"op":"reword","id":"w","text":"Frost show"}]));
    fs::rename(&away, &home.0).unwrap();
    let next = work.ok("recall", json!({"from":"w"}));
    assert_eq!(next["items"][0]["via"]["link"], "l");
    fs::write(home.data().join("a.json"), "{").unwrap();
    let found = work.ok("recall", json!({"query":"Frost"}));
    assert_eq!(ids(&found), ["w"]);
    assert_eq!(found["unreadable"], json!(["private/a"]));
}

#[cfg(unix)]
#[test]
fn a_folder_the_person_made_for_the_settings_is_closed_to_others() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let cortex = Cortex(dir.path().into());
    let folder = dir.path().join("cortex");
    fs::create_dir(&folder).unwrap();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
    cortex.ok("inspect", json!({}));
    let mode = folder.metadata().unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}

#[test]
fn the_usual_folder_is_left_alone_when_the_memories_are_elsewhere() {
    let dir = tempfile::tempdir().unwrap();
    let cortex = Cortex(dir.path().join("akasha"));
    let shared = dir.path().join("shared");
    fs::create_dir_all(cortex.0.join("cortex")).unwrap();
    fs::create_dir(&shared).unwrap();
    let settings = format!("data = {shared:?}\n");
    fs::write(cortex.0.join("cortex/config.toml"), settings).unwrap();
    cortex.add(json!([{"op":"add","id":"dry","text":"Reed stock needs a night to dry."}]));
    assert!(shared.join("dry.json").exists());
    assert!(!cortex.data().exists());
}
