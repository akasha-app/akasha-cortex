//! A secretary reads the memories of another one and never changes them.
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// One secretary: a data root of its own.
struct Secretary(PathBuf);

impl Secretary {
    fn stream(&self, args: &[&str], input: &str) -> Vec<Value> {
        let mut child = Command::new(env!("CARGO_BIN_EXE_akasha-cortex"))
            .args(args)
            .env("AKASHA_DATA", &self.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        // Not every command reads its input.
        let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
        let output = child.wait_with_output().unwrap();
        String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn ask(&self, cmd: &str, input: Value) -> Value {
        self.stream(&[cmd], &input.to_string())[0].clone()
    }

    fn ok(&self, cmd: &str, input: Value) -> Value {
        let answer = self.ask(cmd, input);
        assert!(answer.get("error").is_none(), "{cmd}: {answer}");
        answer
    }

    fn code(&self, cmd: &str, input: Value) -> Value {
        self.ask(cmd, input)["error"]["code"].clone()
    }

    fn explore(&self, args: &[&str]) -> Value {
        self.stream(&[&["explore"], args].concat(), "")[0].clone()
    }

    fn add(&self, changes: Value) {
        self.ok("mutate", json!({"changes":changes}));
    }

    fn edit(&self, changes: Value) {
        let base = self.ok("inspect", json!({"id":"none"}))["version"].clone();
        self.ok("mutate", json!({"base":base,"changes":changes}));
    }

    fn share(&self, dir: &Path) -> Value {
        self.stream(&["share", dir.to_str().unwrap()], "")[0].clone()
    }

    fn reads(&self, settings: Value) {
        fs::create_dir_all(&self.0).unwrap();
        fs::write(self.0.join("records.json"), settings.to_string()).unwrap();
    }
}

/// `work`, which may read what `home` shares through `folder`.
struct Pair {
    dir: tempfile::TempDir,
    home: Secretary,
    work: Secretary,
    folder: PathBuf,
}

fn pair() -> Pair {
    let dir = tempfile::tempdir().unwrap();
    let home = Secretary(dir.path().join("home"));
    let work = Secretary(dir.path().join("work"));
    let folder = dir.path().join("shared-by-home");
    assert_eq!(home.share(&folder)["directory"], folder.to_str().unwrap());
    work.reads(json!({"version":1,"name":"work","read":{"home":{"cortex":folder}}}));
    Pair {
        dir,
        home,
        work,
        folder,
    }
}

/// The record, if any, and the ID of every item.
fn names(answer: &Value) -> Vec<String> {
    answer["items"]
        .as_array()
        .unwrap_or_else(|| panic!("{answer}"))
        .iter()
        .map(|item| {
            let id = item["id"].as_str().unwrap();
            match item.get("record") {
                Some(record) => format!("{}:{id}", record.as_str().unwrap()),
                None => id.to_owned(),
            }
        })
        .collect()
}

fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return found;
    };
    for path in entries.flatten().map(|e| e.path()) {
        if path.is_dir() {
            found.extend(files(&path));
        } else {
            found.insert(path.clone(), fs::read(path).unwrap());
        }
    }
    found
}

fn holds(dir: &Path, text: &str) -> bool {
    files(dir)
        .values()
        .any(|bytes| bytes.windows(text.len()).any(|w| w == text.as_bytes()))
}

#[test]
fn recall_ranks_the_memories_of_both_records_in_one_list() {
    let p = pair();
    p.home.add(json!([
        {"op":"add","id":"same","text":"Frost dries overnight"},
        {"op":"add","id":"best","text":"Frost gallery"},
        {"op":"add","id":"paper","text":"Reed stock"},
        {"op":"link","id":"l","from":"best","to":"paper"}]));
    p.work.add(json!([
        {"op":"add","id":"same","text":"Frost dries overnight"},
        {"op":"add","id":"ink","text":"Ink"}]));
    let answer = p.work.ok("recall", json!({"cue":"Frost gallery"}));
    assert_eq!(
        names(&answer),
        ["home:best", "home:paper", "same", "home:same"]
    );
    assert_eq!(answer["items"][1]["via"], json!({"from":"best","link":"l"}));
    assert_eq!(answer["version"], 1);
    assert_eq!(answer["limited"], false);
    assert!(answer.get("unreadable_records").is_none());
    let short = p
        .work
        .ok("recall", json!({"cue":"Frost gallery","limit":1}));
    assert_eq!(names(&short), ["home:best"]);
    assert_eq!(short["limited"], true);
}

#[test]
fn a_request_can_be_restricted_to_one_record() {
    let p = pair();
    p.home.add(json!([
        {"op":"add","id":"a","text":"Frost"},
        {"op":"add","id":"b","text":"Reed"},
        {"op":"link","id":"l","from":"a","to":"b"}]));
    p.work
        .add(json!([{"op":"add","id":"a","text":"Frost at work"}]));
    let recall = |record: &str| p.work.ok("recall", json!({"cue":"Frost","record":record}));
    assert_eq!(names(&recall("home")), ["home:a", "home:b"]);
    assert_eq!(names(&recall("work")), ["a"]);
    for (cmd, request) in [
        ("recall", json!({"cue":"Frost","record":"studio"})),
        ("inspect", json!({"record":"studio"})),
    ] {
        assert_eq!(p.work.code(cmd, request), "unknown_record");
    }
    assert_eq!(
        p.work.explore(&["--record", "studio"])["error"]["code"],
        "unknown_record"
    );
}

#[test]
fn a_step_from_a_memory_stays_in_its_record() {
    let p = pair();
    p.home.add(json!([
        {"op":"add","id":"a","text":"Frost"},
        {"op":"add","id":"b","text":"Reed"},
        {"op":"link","id":"l","from":"a","to":"b"}]));
    p.work.add(json!([{"op":"add","id":"w","text":"Frost"}]));
    let step = |request: Value| p.work.ask("recall", request);
    let answer = step(json!({"from":"a","record":"home"}));
    assert_eq!(names(&answer), ["home:b"]);
    let version = answer["version"].clone();
    assert_eq!(
        names(&step(
            json!({"from":"a","record":"home","version":version,"exclude":["b"]})
        )),
        Vec::<String>::new()
    );
    assert_eq!(names(&step(json!({"from":"w"}))), Vec::<String>::new());
    assert_eq!(step(json!({"from":"a"}))["error"]["code"], "missing_memory");
}

#[test]
fn lists_of_ids_name_the_record_they_come_from() {
    let p = pair();
    p.home.add(json!([{"op":"add","id":"a","text":"Frost"}]));
    p.work.add(json!([{"op":"add","id":"a","text":"Frost"}]));
    let cue = json!({"cue":"Frost","ids_only":true});
    let answer = p.work.ok("recall", cue);
    assert_eq!(answer["ids"], json!(["a", "home/cortex:a"]));
    let rest = json!({"cue":"Frost","ids_only":true,"exclude":["a"],"baseline":answer["ids"]});
    let rest = p.work.ok("recall", rest);
    assert_eq!(rest["ids"], json!(["home/cortex:a"]));
    assert_eq!(rest["removed"], json!(["a"]));
    let own = p
        .work
        .ok("recall", json!({"cue":"Frost","exclude":["home/cortex:a"]}));
    assert_eq!(names(&own), ["a"]);
}

#[test]
fn each_request_of_a_stream_chooses_its_records() {
    let p = pair();
    p.home.add(json!([{"op":"add","id":"h","text":"Frost"}]));
    p.work.add(json!([{"op":"add","id":"w","text":"Frost"}]));
    let answers = p.work.stream(
        &["recall"],
        r#"{"cue":"Frost"}
{"cue":"Frost","record":"home"}
{"cue":"Frost","record":"studio"}
{"cue":"Frost"}"#,
    );
    assert_eq!(answers.len(), 3);
    assert_eq!(names(&answers[0]), ["w", "home:h"]);
    assert_eq!(names(&answers[1]), ["home:h"]);
    assert_eq!(answers[2]["error"]["code"], "unknown_record");
}

#[test]
fn pinned_memories_of_both_records_are_listed_with_their_record() {
    let p = pair();
    p.home.add(json!([
        {"op":"add","id":"brief","text":"Answer briefly.","pinned":true},
        {"op":"add","id":"other","text":"Reed"}]));
    p.work
        .add(json!([{"op":"add","id":"rule","text":"Use white paper.","pinned":true}]));
    let request = json!({"pinned":true,"fields":["id","text"],"limit":1000});
    assert_eq!(
        p.work.ok("inspect", request),
        json!({"version":1,"next":null,"items":[
            {"id":"rule","text":"Use white paper."},
            {"id":"brief","text":"Answer briefly.","record":"home"}]})
    );
}

#[test]
fn a_listing_is_paged_through_every_record() {
    let p = pair();
    for secretary in [&p.home, &p.work] {
        secretary.add(json!([
            {"op":"add","id":"a","text":"Frost"},
            {"op":"add","id":"b","text":"Reed"}]));
    }
    let mut seen = vec![];
    let mut request = json!({"limit":1});
    loop {
        let answer = p.work.ok("inspect", request);
        seen.extend(names(&answer));
        if answer["next"].is_null() {
            break;
        }
        request = json!({"limit":1,"after":answer["next"],"version":answer["version"]});
        assert!(seen.len() < 9, "{seen:?}");
    }
    assert_eq!(seen, ["a", "b", "home:a", "home:b"]);
    let pages = p.work.stream(&["inspect"], r#"{"limit":3,"stream":true}"#);
    assert_eq!(names(&pages[0]), ["a", "b", "home:a"]);
    assert_eq!(names(&pages[1]), ["home:b"]);
}

#[test]
fn a_request_that_names_an_id_concerns_its_own_record_unless_told_otherwise() {
    let p = pair();
    p.home.add(json!([
        {"op":"add","id":"a","text":"Frost"},
        {"op":"add","id":"b","text":"Reed"},
        {"op":"link","id":"l","from":"a","to":"b"}]));
    for (own, foreign) in [
        (json!({"id":"a"}), vec!["home:a"]),
        (json!({"ids":["a","b"]}), vec!["home:a", "home:b"]),
        (json!({"incident":"a"}), vec!["home:l"]),
        (json!({"since":0}), vec!["home:a", "home:b", "home:l"]),
    ] {
        assert_eq!(names(&p.work.ok("inspect", own.clone())), [""; 0]);
        let mut request = own;
        request["record"] = json!("home");
        assert_eq!(names(&p.work.ok("inspect", request)), foreign);
    }
    let count = |request: Value| p.work.ok("inspect", request);
    assert_eq!(count(json!({"aggregate":"count"}))["count"], 0);
    assert_eq!(
        count(json!({"aggregate":"count","record":"home"}))["count"],
        3
    );
    assert_eq!(
        count(json!({"aggregate":"structure","record":"home"}))["memories"],
        2
    );
    assert_eq!(
        count(json!({"history":"a","record":"home"}))["items"][0]["entry"]["text"],
        "Frost"
    );
}

#[test]
fn explore_shows_the_memories_and_links_of_both_records() {
    let p = pair();
    p.home.add(json!([
        {"op":"add","id":"a","text":"Frost gallery"},
        {"op":"add","id":"b","text":"Reed","pinned":true},
        {"op":"link","id":"l","from":"a","to":"b"}]));
    p.work.add(json!([
        {"op":"add","id":"a","text":"Frost"},
        {"op":"add","id":"c","text":"Ink"},
        {"op":"link","id":"l","from":"a","to":"c"}]));
    let near = p.work.explore(&["--from", "a"]);
    assert_eq!(names(&near), ["a", "c", "home:a"]);
    assert!(near["links"][0].get("record").is_none());
    let home = p.work.explore(&["--from", "a", "--record", "home"]);
    assert_eq!(names(&home), ["home:a", "home:b"]);
    assert_eq!(home["links"][0]["record"], "home");
    let all = p.work.explore(&["--batch", "--seed", "1"]);
    let mut seen = names(&all);
    seen.sort();
    assert_eq!(seen, ["a", "c", "home:a", "home:b"]);
    assert_eq!(all["links"].as_array().unwrap().len(), 2);
    assert_eq!(all["version"], 1);
    let mut own = names(&p.work.explore(&["--batch", "--seed", "1", "--own"]));
    own.sort();
    assert_eq!(own, ["a", "c"]);
    assert_eq!(
        p.work.explore(&["--own", "--record", "home"])["error"]["code"],
        "malformed_request"
    );
}

#[test]
fn a_change_that_names_another_record_is_refused() {
    let p = pair();
    p.home.add(json!([{"op":"add","id":"a","text":"Frost"}]));
    p.work.add(json!([{"op":"add","id":"w","text":"Ink"}]));
    let before = files(&p.folder);
    for (cmd, request) in [
        (
            "mutate",
            json!({"record":"home","changes":[{"op":"add","id":"x","text":"X"}]}),
        ),
        (
            "mutate",
            json!({"base":1,"changes":[{"op":"remove","id":"a","record":"home"}]}),
        ),
        (
            "mutate",
            json!({"base":1,"changes":[{"op":"reword","id":"home/cortex:a","text":"X"}]}),
        ),
        (
            "mutate",
            json!({"changes":[{"op":"link","id":"l","from":"w","to":"home/cortex:a"}]}),
        ),
        (
            "mutate",
            json!({"base":1,"changes":[{"op":"merge","id":"w","into":"home/cortex:a"}]}),
        ),
        (
            "mutate",
            json!({"key":"md:k","record":"home","changes":[{"op":"add","id":"x","text":"X"}]}),
        ),
        ("erase", json!({"ids":["a"],"record":"home"})),
        ("erase", json!({"ids":["home/cortex:a"]})),
        ("erase", json!({"find":"Frost","record":"home"})),
    ] {
        assert_eq!(
            p.work.code(cmd, request.clone()),
            "foreign_record",
            "{request}"
        );
    }
    assert_eq!(p.work.share(&p.folder)["error"]["code"], "foreign_record");
    let around = p.dir.path().join("absent/../shared-by-home");
    assert_eq!(p.work.share(&around)["error"]["code"], "foreign_record");
    let inside = p.folder.join("work");
    assert_eq!(p.work.share(&inside)["error"]["code"], "foreign_record");
    assert_eq!(files(&p.folder), before);
    assert!(!inside.exists());
    let own = json!({"record":"work","changes":[
        {"op":"add","id":"x","text":"X","source":"home/cortex:a"}]});
    p.work.ok("mutate", own);
    assert_eq!(
        names(&p.work.ok("inspect", json!({"record":"work"}))),
        ["w", "x"]
    );
}

#[cfg(unix)]
#[test]
fn a_folder_without_write_permission_is_read_and_left_as_it_was() {
    use std::os::unix::fs::PermissionsExt;
    let p = pair();
    p.home.add(json!([{"op":"add","id":"a","text":"Frost"}]));
    let before = files(&p.folder);
    let mode = |mode| fs::set_permissions(&p.folder, fs::Permissions::from_mode(mode)).unwrap();
    mode(0o555);
    let found = names(&p.work.ok("recall", json!({"cue":"Frost"})));
    p.work.add(json!([{"op":"add","id":"w","text":"Frost"}]));
    let seeds = names(&p.work.explore(&["--batch"])).len();
    mode(0o755);
    assert_eq!(found, ["home:a"]);
    assert_eq!(seeds, 2);
    assert_eq!(files(&p.folder), before);
}

#[test]
fn nothing_of_another_record_reaches_the_own_shared_folder() {
    let p = pair();
    let own = p.dir.path().join("shared-by-work");
    p.home
        .add(json!([{"op":"add","id":"a","text":"Frostbloom"}]));
    p.work.share(&own);
    p.work.add(json!([{"op":"add","id":"w","text":"Ink"}]));
    assert_eq!(
        names(&p.work.ok("recall", json!({"cue":"Frostbloom"}))),
        ["home:a"]
    );
    p.work.add(json!([{"op":"add","id":"x","text":"Reed"}]));
    assert!(holds(&own, "Reed"));
    assert!(!holds(&own, "Frostbloom"));
    assert!(
        !files(&p.work.0)[&p.work.0.join("cortex/graph.sqlite3")]
            .windows(10)
            .any(|w| w == b"Frostbloom")
    );
    assert!(!holds(&p.folder, "Reed"));
}

#[test]
fn a_folder_that_meets_the_copies_of_other_records_is_not_used() {
    let hash = "a".repeat(64);
    let places = ["cortex/records", "cortex", "", "cortex/records/mine"];
    for place in places.map(str::to_owned).into_iter().chain([
        format!("cortex/records/{hash}"),
        format!("cortex/records/{hash}/deep"),
    ]) {
        let dir = tempfile::tempdir().unwrap();
        let work = Secretary(dir.path().join("work"));
        let folder = work.0.join(&place);
        let refused = work.share(&folder);
        assert_eq!(refused["error"]["code"], "invalid_shared_directory");
        // Nor can another record be there, which would be deleted as a copy.
        let kept = work.0.join("cortex/records").join(&hash).join("home.jsonl");
        fs::create_dir_all(kept.parent().unwrap()).unwrap();
        fs::write(&kept, "").unwrap();
        work.reads(json!({"version":1,"name":"work","read":{"home":{"cortex":folder}}}));
        assert_eq!(work.code("inspect", json!({})), "invalid_configuration");
        assert!(kept.exists());
    }
}

#[test]
fn a_shared_folder_that_came_to_meet_the_copies_stops_every_command_but_the_way_out() {
    let dir = tempfile::tempdir().unwrap();
    let work = Secretary(dir.path().join("work"));
    let (outside, link) = (dir.path().join("outside"), dir.path().join("link"));
    fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, &link).unwrap();
    work.share(&link);
    work.ok("inspect", json!({}));
    fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(work.0.join("cortex"), &link).unwrap();
    assert_eq!(work.code("inspect", json!({})), "invalid_configuration");
    let stopped = work.stream(&["share", "--stop"], "")[0].clone();
    assert_eq!(stopped["directory"], Value::Null);
    work.ok("inspect", json!({}));
}

/// Where Cortex keeps what it needs of the only other record.
fn copy_of_home(work: &Secretary) -> PathBuf {
    files(&work.0)
        .into_keys()
        .find(|path| path.starts_with(work.0.join("cortex/records")))
        .unwrap()
        .parent()
        .unwrap()
        .to_owned()
}

#[cfg(feature = "local-search")]
#[test]
#[ignore = "requires multilingual E5"]
fn meaning_finds_a_memory_of_another_record_whose_vectors_stay_apart() {
    let p = pair();
    p.home.add(json!([
        {"op":"add","id":"shipping","text":"配送コストを削減する"},
        {"op":"add","id":"leak","text":"The door code"}]));
    p.work
        .add(json!([{"op":"add","id":"piano","text":"ピアノを弾く"}]));
    let cue = || names(&p.work.ok("recall", json!({"cue":"送料を抑えたい"})));
    assert_eq!(cue()[0], "home:shipping");
    let answers = p.work.stream(
        &["recall"],
        r#"{"cue":"送料を抑えたい"}
{"cue":"送料を抑えたい","record":"work"}
{"cue":"送料を抑えたい","record":"home"}"#,
    );
    assert_eq!(names(&answers[1]), ["piano"]);
    assert_eq!(names(&answers[2])[0], "home:shipping");
    let vectors = |dir: PathBuf| {
        rusqlite::Connection::open(dir.join("embeddings.sqlite3"))
            .unwrap()
            .query_row("SELECT count(*) FROM vectors", [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    assert_eq!(vectors(p.work.0.join("cortex")), 1);
    assert_eq!(vectors(copy_of_home(&p.work)), 2);
    p.home.ok("erase", json!({"ids":["leak"]}));
    cue();
    assert_eq!(vectors(copy_of_home(&p.work)), 1);
    assert_eq!(vectors(p.work.0.join("cortex")), 1);
}

#[test]
fn an_erasure_in_the_other_record_leaves_no_trace_here() {
    let p = pair();
    p.home.add(json!([
        {"op":"add","id":"leak","text":"Code hunter2"},
        {"op":"add","id":"door","text":"The door has a code"},
        {"op":"link","id":"l","from":"door","to":"leak"}]));
    p.home
        .edit(json!([{"op":"reword","id":"leak","text":"Code hunter2 again"}]));
    assert_eq!(names(&p.work.ok("inspect", json!({}))).len(), 3);
    assert!(holds(&p.work.0, "hunter2"));
    // A vector tells about the text it was made from.
    let cache =
        rusqlite::Connection::open(copy_of_home(&p.work).join("embeddings.sqlite3")).unwrap();
    cache
        .execute_batch(
            "CREATE TABLE vectors(k BLOB PRIMARY KEY,v BLOB NOT NULL);
 INSERT INTO vectors VALUES(x'01','vector of the code')",
        )
        .unwrap();
    drop(cache);
    p.home.ok("erase", json!({"ids":["leak"]}));
    assert_eq!(names(&p.work.ok("inspect", json!({}))), ["home:door"]);
    assert!(!holds(&p.work.0, "hunter2"));
    assert!(!holds(&p.work.0, "vector of the code"));
}

#[test]
fn a_record_that_cannot_be_read_is_named_and_the_rest_is_answered() {
    let p = pair();
    p.home.add(json!([{"op":"add","id":"a","text":"Frost"}]));
    p.work.add(json!([{"op":"add","id":"w","text":"Frost"}]));
    assert_eq!(
        names(&p.work.ok("recall", json!({"cue":"Frost"}))),
        ["w", "home:a"]
    );
    let away = p.dir.path().join("away");
    fs::rename(&p.folder, &away).unwrap();
    let check = || {
        for answer in [
            p.work.ok("recall", json!({"cue":"Frost"})),
            p.work.ok("inspect", json!({})),
            p.work.explore(&["--batch"]),
        ] {
            assert_eq!(names(&answer), ["w"]);
            assert_eq!(answer["unreadable_records"], json!(["home"]));
        }
        let only = json!({"cue":"Frost","record":"home"});
        assert_eq!(p.work.code("recall", only), "unreadable_record");
    };
    check();
    assert!(!p.folder.exists());
    // A folder in which nothing was ever shared is the wrong one.
    fs::create_dir(&p.folder).unwrap();
    check();
    assert_eq!(files(&p.folder), BTreeMap::new());
    fs::remove_dir(&p.folder).unwrap();
    fs::rename(&away, &p.folder).unwrap();
    // A part that cannot be read could hold an erasure.
    let unread = p.folder.join("other.jsonl");
    fs::create_dir(&unread).unwrap();
    check();
    fs::remove_dir(&unread).unwrap();
    // What older macOS leaves of a file that iCloud Drive took away.
    let taken_away = p.folder.join(".other.jsonl.icloud");
    fs::write(&taken_away, "").unwrap();
    check();
    fs::remove_file(&taken_away).unwrap();
    let cut_short = p.folder.join("other.jsonl");
    fs::write(
        &cut_short,
        r#"{"id":"a","at":9,"by":"other","entry":null,"erased":true}"#,
    )
    .unwrap();
    check();
    fs::remove_file(&cut_short).unwrap();
    assert_eq!(
        names(&p.work.ok("recall", json!({"cue":"Frost"}))),
        ["w", "home:a"]
    );
}

#[test]
fn the_copy_goes_when_the_record_or_its_folder_is_no_longer_named() {
    let p = pair();
    p.home
        .add(json!([{"op":"add","id":"a","text":"Frostbloom"}]));
    let read = || names(&p.work.ok("inspect", json!({})));
    assert_eq!(read(), ["home:a"]);
    assert!(holds(&p.work.0, "Frostbloom"));
    let studio = Secretary(p.dir.path().join("studio"));
    let folder = p.dir.path().join("shared-by-studio");
    studio.share(&folder);
    studio.add(json!([{"op":"add","id":"s","text":"Reed"}]));
    p.work
        .reads(json!({"version":1,"name":"work","read":{"home":{"cortex":folder}}}));
    assert_eq!(read(), ["home:s"]);
    assert!(!holds(&p.work.0, "Frostbloom"));
    fs::remove_file(p.work.0.join("records.json")).unwrap();
    assert_eq!(read(), Vec::<String>::new());
    assert!(!holds(&p.work.0, "Reed"));
}

#[test]
fn a_name_that_fills_the_answer_is_answered_all_the_same() {
    let p = pair();
    p.work.add(json!([{"op":"add","id":"w","text":"Frost"}]));
    let name = "n".repeat(20_000);
    p.work
        .reads(json!({"version":1,"name":"work","read":{name.clone():{"cortex":"/absent"}}}));
    let answer = p.work.explore(&["--batch"]);
    assert_eq!(answer["unreadable_records"], json!([name]));
    assert_eq!(p.work.explore(&[])["error"]["code"], "seed_too_large");
}

#[test]
fn a_record_of_documents_alone_holds_no_memories() {
    let p = pair();
    p.work.add(json!([{"op":"add","id":"w","text":"Ink"}]));
    p.work
        .reads(json!({"version":1,"name":"work","read":{"home":{"archive":"/shared/archive"}}}));
    let answer = p.work.ok("inspect", json!({}));
    assert_eq!(names(&answer), ["w"]);
    assert!(answer.get("unreadable_records").is_none());
    assert_eq!(
        p.work.code("erase", json!({"ids":["w"],"record":"home"})),
        "foreign_record"
    );
}

#[test]
fn settings_that_cannot_be_used_stop_every_command() {
    let p = pair();
    let own = p.dir.path().join("shared-by-work");
    p.work.share(&own);
    let read = |read: Value| json!({"version":1,"name":"work","read":read});
    for settings in [
        json!([]),
        json!({"version":2,"name":"work","read":{}}),
        json!({"name":"work","read":{}}),
        json!({"version":1,"read":{}}),
        json!({"version":1,"name":"work","read":{},"write":{}}),
        json!({"version":1,"name":"wo/rk","read":{}}),
        json!({"version":1,"name":" ","read":{}}),
        read(json!({"home":{}})),
        read(json!({"home":{"cortex":"shared"}})),
        read(json!({"home":{"archive":"shared"}})),
        read(json!({"home":{"cortex":p.folder,"tasks":"/x"}})),
        read(json!({"ho/me":{"cortex":p.folder}})),
        read(json!({"ho:me":{"cortex":p.folder}})),
        read(json!({"work":{"cortex":p.folder}})),
        read(json!({"home":{"cortex":own}})),
        read(json!({"home":{"cortex":own.join(".")}})),
        read(json!({"home":{"cortex":p.dir.path()}})),
    ] {
        p.work.reads(settings.clone());
        for (cmd, request) in [
            ("inspect", json!({})),
            ("recall", json!({"cue":"Frost"})),
            (
                "mutate",
                json!({"changes":[{"op":"add","id":"x","text":"X"}]}),
            ),
            ("erase", json!({"find":"Frost"})),
        ] {
            assert_eq!(
                p.work.code(cmd, request),
                "invalid_configuration",
                "{settings}"
            );
        }
    }
    fs::write(p.work.0.join("records.json"), "{").unwrap();
    assert_eq!(p.work.code("inspect", json!({})), "invalid_configuration");
    // The way out of sharing into the folder of another record.
    assert_eq!(
        p.work.stream(&["share", "--stop"], "")[0]["directory"],
        Value::Null
    );
}
