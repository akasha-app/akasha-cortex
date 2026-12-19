use serde_json::{Value, json};
use std::{
    cell::Cell,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// One computer: a data root of its own and its copy of the shared folder.
struct Computer {
    data: PathBuf,
    shared: PathBuf,
    joined: Cell<bool>,
}

impl Computer {
    fn new(dir: &Path, name: &str) -> Self {
        Self {
            data: dir.join(name).join("data"),
            shared: dir.join(name).join("shared"),
            joined: Cell::new(false),
        }
    }

    fn command(&self, args: &[&str], input: &Value) -> Value {
        let mut child = Command::new(env!("CARGO_BIN_EXE_akasha-cortex"))
            .args(args)
            .env("AKASHA_DATA", &self.data)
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
        if !self.joined.replace(true) {
            let shared = self.shared.to_str().unwrap();
            let answer = self.command(&["share", shared], &json!({}));
            assert_eq!(answer["directory"], shared);
        }
        let answer = self.command(&[cmd], &input);
        assert!(answer.get("error").is_none(), "{cmd} {input}: {answer}");
        answer
    }

    fn edit(&self, changes: Value) {
        let base = self.ok("inspect", json!({}))["version"].clone();
        self.ok("mutate", json!({"base":base,"changes":changes}));
    }

    /// IDs with their text, or the ends of a link.
    fn entries(&self) -> Value {
        let items = self.ok("inspect", json!({"limit":1000}))["items"].clone();
        items
            .as_array()
            .unwrap()
            .iter()
            .map(|e| match e["type"].as_str().unwrap() {
                "memory" => json!([e["id"], e["text"]]),
                _ => json!([e["id"], e["from"], e["to"]]),
            })
            .collect()
    }

    /// What a synchronizing service does: files only one side writes.
    fn send_to(&self, other: &Computer) {
        fs::create_dir_all(&other.shared).unwrap();
        for entry in fs::read_dir(&self.shared).unwrap().flatten() {
            let to = other.shared.join(entry.file_name());
            if fs::metadata(&to).map_or(0, |m| m.len()) < entry.metadata().unwrap().len() {
                fs::copy(entry.path(), to).unwrap();
            }
        }
    }
}

fn pair(dir: &Path) -> (Computer, Computer) {
    (Computer::new(dir, "home"), Computer::new(dir, "work"))
}

fn exchange(a: &Computer, b: &Computer) {
    a.send_to(b);
    b.send_to(a);
}

#[test]
fn memories_links_and_pins_reach_the_other_computer() {
    let dir = tempfile::tempdir().unwrap();
    let (home, work) = pair(dir.path());
    home.ok(
        "mutate",
        json!({"changes":[
 {"op":"add","id":"a","text":"Frost","pinned":true,"source":"s1"},
 {"op":"add","id":"b","text":"Paper"},
 {"op":"link","id":"ab","from":"a","to":"b","weight":0.5}]}),
    );
    home.send_to(&work);
    assert_eq!(
        work.entries(),
        json!([["a", "Frost"], ["ab", "a", "b"], ["b", "Paper"]])
    );
    let pinned = work.ok("inspect", json!({"pinned":true}));
    assert_eq!(pinned["items"][0]["source"], "s1");
    let link = work.ok("inspect", json!({"id":"ab"}));
    assert_eq!(link["items"][0]["weight"], 0.5);
}

#[test]
fn edits_made_apart_are_all_kept_and_the_later_one_wins_a_conflict() {
    let dir = tempfile::tempdir().unwrap();
    let (home, work) = pair(dir.path());
    home.ok(
        "mutate",
        json!({"changes":[{"op":"add","id":"rule","text":"First"}]}),
    );
    home.send_to(&work);
    work.entries();
    home.edit(
        json!([{"op":"replace","id":"rule","text":"Home"},{"op":"add","id":"h","text":"Only home"}]),
    );
    std::thread::sleep(std::time::Duration::from_millis(5));
    work.edit(
        json!([{"op":"replace","id":"rule","text":"Work"},{"op":"add","id":"w","text":"Only work"}]),
    );
    exchange(&home, &work);
    for computer in [&home, &work] {
        assert_eq!(
            computer.entries(),
            json!([["h", "Only home"], ["rule", "Work"], ["w", "Only work"]])
        );
    }
}

#[test]
fn an_edit_that_is_shared_late_does_not_replace_one_made_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let (home, work) = pair(dir.path());
    home.ok(
        "mutate",
        json!({"changes":[{"op":"add","id":"rule","text":"First"}]}),
    );
    home.send_to(&work);
    work.entries();
    home.command(&["share", "--stop"], &json!({}));
    home.edit(json!([{"op":"replace","id":"rule","text":"Home"}]));
    std::thread::sleep(std::time::Duration::from_millis(5));
    work.edit(json!([{"op":"replace","id":"rule","text":"Work"}]));
    home.command(&["share", home.shared.to_str().unwrap()], &json!({}));
    exchange(&home, &work);
    for computer in [&home, &work] {
        assert_eq!(computer.entries(), json!([["rule", "Work"]]));
    }
}

#[test]
fn a_memory_retired_on_one_computer_takes_links_added_on_the_other_with_it() {
    let dir = tempfile::tempdir().unwrap();
    let (home, work) = pair(dir.path());
    home.ok(
        "mutate",
        json!({"changes":[{"op":"add","id":"a","text":"Frost"},{"op":"add","id":"b","text":"Paper"}]}),
    );
    home.send_to(&work);
    work.entries();
    home.edit(json!([{"op":"remove","id":"b"}]));
    work.edit(json!([{"op":"link","id":"ab","from":"a","to":"b"}]));
    exchange(&home, &work);
    for computer in [&home, &work] {
        assert_eq!(computer.entries(), json!([["a", "Frost"]]));
    }
}

#[test]
fn a_link_waits_for_a_memory_that_has_not_arrived() {
    let dir = tempfile::tempdir().unwrap();
    let (home, work) = pair(dir.path());
    let third = Computer::new(dir.path(), "third");
    home.ok(
        "mutate",
        json!({"changes":[{"op":"add","id":"a","text":"Frost"},{"op":"add","id":"b","text":"Paper"}]}),
    );
    home.send_to(&work);
    work.edit(json!([{"op":"link","id":"ab","from":"a","to":"b"}]));
    work.send_to(&third);
    fs::remove_file(
        fs::read_dir(&home.shared)
            .unwrap()
            .flatten()
            .map(|e| third.shared.join(e.file_name()))
            .next()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(third.entries(), json!([]));
    home.send_to(&third);
    assert_eq!(
        third.entries(),
        json!([["a", "Frost"], ["ab", "a", "b"], ["b", "Paper"]])
    );
    third.send_to(&work);
    assert_eq!(work.entries(), third.entries());
}

#[test]
fn memories_from_before_sharing_are_shared_once_it_is_set_up() {
    let dir = tempfile::tempdir().unwrap();
    let (home, work) = pair(dir.path());
    home.command(
        &["mutate"],
        &json!({"changes":[{"op":"add","id":"a","text":"Frost"}]}),
    );
    assert!(!home.shared.exists());
    home.ok("inspect", json!({}));
    home.send_to(&work);
    assert_eq!(work.entries(), json!([["a", "Frost"]]));
}

#[test]
fn a_shared_folder_made_anew_receives_everything_again() {
    let dir = tempfile::tempdir().unwrap();
    let (home, work) = pair(dir.path());
    home.ok(
        "mutate",
        json!({"changes":[{"op":"add","id":"a","text":"Frost"}]}),
    );
    fs::remove_dir_all(&home.shared).unwrap();
    home.ok("inspect", json!({}));
    home.send_to(&work);
    assert_eq!(work.entries(), json!([["a", "Frost"]]));
}

#[test]
fn reading_again_without_news_keeps_the_version() {
    let dir = tempfile::tempdir().unwrap();
    let (home, work) = pair(dir.path());
    home.ok(
        "mutate",
        json!({"changes":[{"op":"add","id":"a","text":"Frost"}]}),
    );
    home.send_to(&work);
    let first = work.ok("inspect", json!({}))["version"].clone();
    exchange(&work, &home);
    assert_eq!(work.ok("inspect", json!({}))["version"], first);
    assert_eq!(home.ok("inspect", json!({}))["version"], 1);
}

#[test]
fn a_line_cut_short_or_not_understood_does_not_hide_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let (home, work) = pair(dir.path());
    home.ok(
        "mutate",
        json!({"changes":[{"op":"add","id":"a","text":"Frost"}]}),
    );
    let journal = fs::read_dir(&home.shared)
        .unwrap()
        .flatten()
        .next()
        .unwrap()
        .path();
    fs::OpenOptions::new()
        .append(true)
        .open(journal)
        .unwrap()
        .write_all(b"{\"later\":\"format\"}\n{\"at\":17")
        .unwrap();
    home.edit(json!([{"op":"add","id":"b","text":"Paper"}]));
    home.send_to(&work);
    assert_eq!(work.entries(), json!([["a", "Frost"], ["b", "Paper"]]));
}

#[test]
fn the_shared_folder_must_be_an_absolute_path() {
    let dir = tempfile::tempdir().unwrap();
    let home = Computer::new(dir.path(), "home");
    for shared in ["", "relative"] {
        let answer = home.command(&["share", shared], &json!({}));
        assert_eq!(answer["error"]["code"], "invalid_shared_directory");
    }
    let answer = home.command(&["share"], &json!({}));
    assert_eq!(answer["directory"], Value::Null);
}

#[test]
fn sharing_can_be_stopped_without_losing_memories() {
    let dir = tempfile::tempdir().unwrap();
    let (home, work) = pair(dir.path());
    home.ok(
        "mutate",
        json!({"changes":[{"op":"add","id":"a","text":"Frost"}]}),
    );
    home.command(&["share", "--stop"], &json!({}));
    home.ok(
        "mutate",
        json!({"changes":[{"op":"add","id":"b","text":"Paper"}]}),
    );
    home.send_to(&work);
    assert_eq!(work.entries(), json!([["a", "Frost"]]));
    assert_eq!(home.entries(), json!([["a", "Frost"], ["b", "Paper"]]));
}

#[cfg(unix)]
#[test]
fn a_shared_folder_cortex_creates_is_private() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let home = Computer::new(dir.path(), "home");
    home.ok("inspect", json!({}));
    let mode = fs::metadata(&home.shared).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}

#[test]
fn a_merge_reaches_the_other_computer_with_the_links_it_moved() {
    let dir = tempfile::tempdir().unwrap();
    let (home, work) = pair(dir.path());
    home.ok(
        "mutate",
        json!({"changes":[
 {"op":"add","id":"dry","text":"Reed dries overnight."},
 {"op":"add","id":"copy","text":"Reed dries slowly."},
 {"op":"add","id":"show","text":"Frost"},
 {"op":"link","id":"l","from":"show","to":"copy"}]}),
    );
    home.send_to(&work);
    work.entries();
    home.edit(json!([
        {"op":"reword","id":"dry","text":"Reed dries slowly, overnight."},
        {"op":"merge","id":"copy","into":"dry"}]));
    home.send_to(&work);
    assert_eq!(
        work.entries(),
        json!([
            ["dry", "Reed dries slowly, overnight."],
            ["l", "show", "dry"],
            ["show", "Frost"]
        ])
    );
}
