//! Share entries between computers through files that only one of them writes.
use super::{CURRENT, Error, Store, erase, version};
use akasha_cortex_graph::Entry;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

/// `made` keeps when each change was made until it is offered, which can be
/// much later. A change is later than everything seen before it, so an edit
/// made after seeing another one wins even when the clocks disagree.
pub(super) fn migrate(db: &Connection) -> Result<(), Error> {
    db.execute_batch(
        "CREATE TABLE sharing(directory TEXT, writer TEXT NOT NULL, published INTEGER NOT NULL);
INSERT INTO sharing VALUES(NULL,lower(hex(randomblob(16))),0);
CREATE TABLE shared_entries(id TEXT PRIMARY KEY, at INTEGER NOT NULL, writer TEXT NOT NULL, body TEXT) WITHOUT ROWID;
CREATE INDEX shared_by_time ON shared_entries(at);
CREATE TABLE made(rev INTEGER PRIMARY KEY, at INTEGER NOT NULL);
CREATE TRIGGER note_time AFTER INSERT ON revisions
 WHEN NOT EXISTS(SELECT 1 FROM made WHERE rev=NEW.rev)
BEGIN
 INSERT INTO made VALUES(NEW.rev, max(
  CAST(unixepoch('subsec')*1000 AS INTEGER),
  (SELECT coalesce(max(at),0)+1 FROM shared_entries),
  (SELECT coalesce(max(at),0)+1 FROM made)));
END;
CREATE TABLE taken_in(name TEXT PRIMARY KEY, stamp TEXT NOT NULL) WITHOUT ROWID;
PRAGMA user_version=4;",
    )?;
    Ok(())
}

/// A revision number counts commits on one computer and means nothing on another.
fn without_rev(body: Option<&str>) -> Result<Value, Error> {
    let mut value: Value = body.map_or(Ok(Value::Null), serde_json::from_str)?;
    if let Some(fields) = value.as_object_mut() {
        fields.remove("rev");
    }
    Ok(value)
}

fn line(at: i64, writer: &str, id: &str, entry: &Value) -> String {
    format!("{}\n", json!({"at":at,"by":writer,"id":id,"entry":entry}))
}

/// A version that knows no erasure reads this as a retirement.
fn mark(at: i64, writer: &str, id: &str) -> String {
    format!(
        "{}\n",
        json!({"at":at,"by":writer,"id":id,"entry":null,"erased":true})
    )
}

fn marks(db: &Connection) -> Result<String, Error> {
    Ok(db
        .prepare("SELECT at,writer,id FROM erased ORDER BY at,id")?
        .query_map([], |r| {
            Ok(mark(
                r.get(0)?,
                &r.get::<_, String>(1)?,
                &r.get::<_, String>(2)?,
            ))
        })?
        .collect::<Result<String, _>>()?)
}

/// What every file in the shared folder says, one list for each file, with
/// nothing for a line that cannot be read.
pub(super) fn journals(db: &Connection) -> Result<Vec<Vec<Option<Value>>>, Error> {
    let directory: Option<String> =
        db.query_row("SELECT directory FROM sharing", [], |r| r.get(0))?;
    let Some(directory) = directory else {
        return Ok(vec![]);
    };
    let mut all = vec![];
    for file in fs::read_dir(directory)
        .map_err(|_| Error::Sharing)?
        .flatten()
    {
        if file.path().extension().is_none_or(|e| e != "jsonl") {
            continue;
        }
        let bytes = fs::read(file.path()).map_err(|_| Error::Sharing)?;
        all.push(
            String::from_utf8_lossy(&bytes)
                .lines()
                .map(|line| serde_json::from_str(line).ok())
                .collect(),
        );
    }
    Ok(all)
}

fn replace(dir: &Path, writer: &str, text: &str) -> Result<(), Error> {
    let staged = dir.join(format!(".{writer}.staged"));
    fs::write(&staged, text)
        .and_then(|()| fs::rename(&staged, journal(dir, writer)))
        .map_err(|_| Error::Sharing)
}

/// Rewrite the file of this computer without what was erased. The one place
/// where a line that was offered is taken back.
fn withdraw(db: &Connection, dir: &Path) -> Result<(), Error> {
    if !db
        .prepare("SELECT 1 FROM erased WHERE written=0")?
        .exists([])?
    {
        return Ok(());
    }
    let writer: String = db.query_row("SELECT writer FROM sharing", [], |r| r.get(0))?;
    let bytes = fs::read(journal(dir, &writer)).map_err(|_| Error::Sharing)?;
    let mut kept = String::new();
    for line in String::from_utf8_lossy(&bytes).lines() {
        // A line that was cut short says nothing and could hold the text.
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if let Some(id) = value["id"].as_str()
            && erase::is_erased(db, id)?
        {
            continue;
        }
        kept.push_str(line);
        kept.push('\n');
    }
    kept.push_str(&marks(db)?);
    replace(dir, &writer, &kept)?;
    db.execute("UPDATE erased SET written=1", [])?;
    Ok(())
}

fn journal(dir: &Path, writer: &str) -> PathBuf {
    dir.join(format!("{writer}.jsonl"))
}

/// iCloud Drive on older macOS versions replaces a file it evicted with a
/// hidden one that has this ending.
const PLACEHOLDER: &str = ".jsonl.icloud";

fn exists(dir: &Path, writer: &str) -> bool {
    journal(dir, writer).exists() || dir.join(format!(".{writer}{PLACEHOLDER}")).exists()
}

fn create_private(dir: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)
}

fn append(path: &Path, text: &str) -> io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .create(true)
        .read(true)
        .append(true)
        .open(path)?;
    if file.metadata()?.len() > 0 {
        let mut last = [0];
        file.seek(SeekFrom::End(-1))?;
        file.read_exact(&mut last)?;
        if last != *b"\n" {
            // An append that was cut short must not swallow this one.
            file.write_all(b"\n")?;
        }
    }
    file.write_all(text.as_bytes())?;
    file.sync_data()
}

impl Store {
    pub fn shared_directory(&self) -> Result<Option<String>, Error> {
        Ok(self
            .0
            .query_row("SELECT directory FROM sharing", [], |r| r.get(0))?)
    }

    pub fn set_shared_directory(&mut self, directory: Option<&str>) -> Result<(), Error> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute("UPDATE sharing SET directory=?", [directory])?;
        tx.execute("DELETE FROM taken_in", [])?;
        tx.execute("UPDATE erased SET written=0", [])?;
        tx.commit()?;
        Ok(())
    }

    /// Offer what changed here and take in what changed elsewhere.
    pub fn exchange(&mut self) -> Result<(), Error> {
        self.synchronize(true)
    }

    /// Offer what changed here without moving the graph past a version that
    /// was just reported.
    pub fn publish(&mut self) -> Result<(), Error> {
        self.synchronize(false)
    }

    /// Take in what another store shares through a folder and offer nothing
    /// there. A folder in which no store ever wrote is not a shared one.
    pub fn follow(&mut self, dir: &Path) -> Result<(), Error> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let files = take_in(&tx, dir)?;
        tx.commit()?;
        if files.unread || files.seen == 0 {
            return Err(Error::Sharing);
        }
        Ok(())
    }

    fn synchronize(&mut self, take: bool) -> Result<(), Error> {
        let Some(directory) = self.shared_directory()? else {
            return Ok(());
        };
        let dir = Path::new(&directory);
        create_private(dir).map_err(|_| Error::Sharing)?;
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        publish(&tx, dir)?;
        if take {
            take_in(&tx, dir)?;
        }
        withdraw(&tx, dir)?;
        tx.commit()?;
        Ok(())
    }
}

fn publish(db: &Connection, dir: &Path) -> Result<(), Error> {
    let (writer, published): (String, i64) =
        db.query_row("SELECT writer,published FROM sharing", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    let current = version(db)?;
    let mut news = String::new();
    if current > published {
        let mut stmt = db.prepare(
            // A change from before times were kept loses to any other.
            "SELECT id,body,coalesce((SELECT at FROM made WHERE made.rev=r.rev),0)
 FROM revisions r WHERE rev>?
 AND rev=(SELECT max(rev) FROM revisions WHERE id=r.id) ORDER BY id",
        )?;
        let mut rows = stmt.query([published])?;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let entry = without_rev(row.get::<_, Option<String>>(1)?.as_deref())?;
            let known: Option<Option<String>> = db
                .query_row("SELECT body FROM shared_entries WHERE id=?", [&id], |r| {
                    r.get(0)
                })
                .optional()?;
            let known = without_rev(known.flatten().as_deref())?;
            if entry == known {
                continue;
            }
            let at = row.get(2)?;
            register(db, &id, at, &writer, &entry)?;
            news.push_str(&line(at, &writer, &id, &entry));
        }
        db.execute("UPDATE sharing SET published=?", [current])?;
        db.execute("DELETE FROM made WHERE rev<=?", [current])?;
    }
    if exists(dir, &writer) {
        if !news.is_empty() {
            append(&journal(dir, &writer), &news).map_err(|_| Error::Sharing)?;
        }
        return Ok(());
    }
    // A folder this computer never wrote to receives everything it knows.
    let mut all = String::new();
    let mut stmt = db.prepare("SELECT at,writer,id,body FROM shared_entries ORDER BY at,id")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        if erase::is_erased(db, &row.get::<_, String>(2)?)? {
            continue;
        }
        let body: Option<String> = row.get(3)?;
        all.push_str(&line(
            row.get(0)?,
            &row.get::<_, String>(1)?,
            &row.get::<_, String>(2)?,
            &without_rev(body.as_deref())?,
        ));
    }
    all.push_str(&marks(db)?);
    replace(dir, &writer, &all)
}

fn register(db: &Connection, id: &str, at: i64, by: &str, entry: &Value) -> Result<bool, Error> {
    let body = (!entry.is_null()).then(|| entry.to_string());
    Ok(db.execute(
        "INSERT INTO shared_entries VALUES(?1,?2,?3,?4)
 ON CONFLICT(id) DO UPDATE SET at=?2,writer=?3,body=?4 WHERE (?2,?3)>(at,writer)",
        params![id, at, by, body],
    )? > 0)
}

struct Line {
    id: String,
    at: i64,
    by: String,
    entry: Value,
    erased: bool,
}

/// The parts of a journal line, or nothing for one a later version wrote.
fn parse(line: &str) -> Option<Line> {
    let mut value: Value = serde_json::from_str(line).ok()?;
    let entry = value.get_mut("entry")?.take();
    if !entry.is_null() {
        let mut typed = entry.clone();
        typed["rev"] = json!(0);
        serde_json::from_value::<Entry>(typed).ok()?;
    }
    Some(Line {
        id: value["id"].as_str()?.to_owned(),
        at: value["at"].as_i64()?,
        by: value["by"].as_str()?.to_owned(),
        erased: entry.is_null() && value["erased"] == true,
        entry,
    })
}

#[derive(Default)]
struct Files {
    seen: usize,
    unread: bool,
}

fn take_in(db: &Connection, dir: &Path) -> Result<Files, Error> {
    let mut news = false;
    let mut files = Files::default();
    for file in fs::read_dir(dir).map_err(|_| Error::Sharing)?.flatten() {
        let name = file.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') && name.ends_with(PLACEHOLDER) {
            files.seen += 1;
            files.unread = true;
            continue;
        }
        if name.starts_with('.') || !name.ends_with(".jsonl") {
            continue;
        }
        files.seen += 1;
        let Ok(metadata) = file.metadata() else {
            files.unread = true;
            continue;
        };
        let modified = metadata
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos());
        let stamp = format!("{}:{modified}", metadata.len());
        let known: Option<String> = db
            .query_row("SELECT stamp FROM taken_in WHERE name=?", [&name], |r| {
                r.get(0)
            })
            .optional()?;
        if known.as_ref() == Some(&stamp) {
            continue;
        }
        // A file that cannot be read yet, such as one still in the cloud, is
        // tried again by the next command.
        let Ok(bytes) = fs::read(file.path()) else {
            files.unread = true;
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        for line in text.split_inclusive('\n').filter(|l| l.ends_with('\n')) {
            let Some(line) = parse(line) else {
                continue;
            };
            // Nothing that arrives later, whatever its time, undoes an erasure.
            if erase::is_erased(db, &line.id)? {
                continue;
            }
            if line.erased {
                let rev = version(db)?.checked_add(1).ok_or(Error::Storage)?;
                erase::purge(db, &line.id, line.at, &line.by, rev)?;
                news = true;
            } else {
                news |= register(db, &line.id, line.at, &line.by, &line.entry)?;
            }
        }
        if text.is_empty() || text.ends_with('\n') {
            db.execute(
                "INSERT OR REPLACE INTO taken_in VALUES(?,?)",
                [&name, &stamp],
            )?;
        } else {
            // The line that has not arrived whole could be an erasure.
            files.unread = true;
        }
    }
    if news {
        settle(db)?;
    }
    Ok(files)
}

/// Bring the graph to what the shared entries say. A link whose memory is
/// retired or has not arrived stays out until both ends exist, so every
/// computer ends with the same graph in whatever order the files arrive.
fn settle(db: &Connection) -> Result<(), Error> {
    let mut wanted = BTreeMap::new();
    let mut memories = HashSet::new();
    let mut stmt = db.prepare("SELECT id,body FROM shared_entries")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let entry = without_rev(row.get::<_, Option<String>>(1)?.as_deref())?;
        if entry["type"] == "memory" {
            memories.insert(id.clone());
        }
        wanted.insert(id, entry);
    }
    for entry in wanted.values_mut() {
        let ends = [&entry["from"], &entry["to"]];
        if entry["type"] == "link"
            && !ends
                .iter()
                .all(|end| end.as_str().is_some_and(|id| memories.contains(id)))
        {
            *entry = Value::Null;
        }
    }
    let mut present = BTreeMap::new();
    let mut stmt = db.prepare(CURRENT)?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        present.insert(
            row.get::<_, String>(0)?,
            without_rev(Some(&row.get::<_, String>(1)?))?,
        );
    }
    let next = version(db)?.checked_add(1).ok_or(Error::Storage)?;
    let mut changed = false;
    for (id, mut entry) in wanted {
        if present.get(&id).unwrap_or(&Value::Null) == &entry {
            continue;
        }
        let body = if entry.is_null() {
            db.execute("DELETE FROM pending WHERE id=?", [&id])?;
            None
        } else {
            entry["rev"] = json!(next);
            Some(entry.to_string())
        };
        db.execute(
            "INSERT INTO revisions VALUES(?,?,?)",
            params![id, next, body],
        )?;
        changed = true;
    }
    if changed {
        db.execute("UPDATE sharing SET published=?", [next])?;
    }
    Ok(())
}
