//! Remove what was ever kept about an entry, here and on every computer that
//! shares it. Only the mark that it was erased stays.
use super::{CURRENT, Error, Store, share, version};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

/// `written` tells whether the file of this computer in the shared folder is
/// clean, `scrubbed` whether the database files are. An interrupted erasure
/// is finished by a later command. `origin` is the memory a block was before
/// it was merged into another one.
pub(super) fn migrate(db: &Connection) -> Result<(), Error> {
    // An earlier version took an erasure for a retirement, so read all again.
    db.execute_batch(
        "CREATE TABLE erased(id TEXT PRIMARY KEY, at INTEGER NOT NULL, writer TEXT NOT NULL,
 written INTEGER NOT NULL DEFAULT 0, scrubbed INTEGER NOT NULL DEFAULT 0) WITHOUT ROWID;
DELETE FROM taken_in;
ALTER TABLE occurrences ADD COLUMN origin TEXT;
UPDATE occurrences SET origin=(
 SELECT id FROM revisions WHERE json_extract(body,'$.text')=content
 ORDER BY substr(id,1,length(key)+1)=key||':' DESC, substr(id,1,3)='md:' DESC, rev LIMIT 1)
 WHERE NOT EXISTS(
 SELECT 1 FROM revisions WHERE id=mid AND json_extract(body,'$.text')=content);
PRAGMA user_version=5;",
    )?;
    Ok(())
}

pub(super) fn is_erased(db: &Connection, id: &str) -> Result<bool, Error> {
    Ok(db
        .prepare_cached("SELECT 1 FROM erased WHERE id=?")?
        .exists([id])?)
}

/// The tombstone keeps the ID from being used again.
pub(super) fn purge(
    db: &Connection,
    id: &str,
    at: i64,
    writer: &str,
    rev: i64,
) -> Result<(), Error> {
    // A block merged into another memory keeps its own text here.
    db.execute(
        "DELETE FROM occurrences WHERE coalesce(origin,mid)=?1",
        [id],
    )?;
    db.execute("DELETE FROM pending WHERE id=?", [id])?;
    db.execute("DELETE FROM revisions WHERE id=?", [id])?;
    db.execute("INSERT INTO revisions VALUES(?,?,NULL)", params![id, rev])?;
    db.execute(
        "INSERT OR REPLACE INTO shared_entries VALUES(?,?,?,NULL)",
        params![id, at, writer],
    )?;
    db.execute(
        "INSERT INTO erased(id,at,writer) VALUES(?,?,?)",
        params![id, at, writer],
    )?;
    Ok(())
}

fn holds(value: &Value, text: &str) -> bool {
    match value {
        Value::String(s) => s.contains(text),
        Value::Array(items) => items.iter().any(|v| holds(v, text)),
        Value::Object(fields) => fields.values().any(|v| holds(v, text)),
        _ => false,
    }
}

impl Store {
    /// Every ID must be known, so that a typing error does not pass for a
    /// finished erasure. An ID erased before is left as it is.
    pub fn erase(&mut self, ids: &BTreeSet<String>) -> Result<(), Error> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let rev = version(&tx)?.checked_add(1).ok_or(Error::Storage)?;
        let (writer, at): (String, i64) = tx.query_row(
            "SELECT writer, max(CAST(unixepoch('subsec')*1000 AS INTEGER),
 (SELECT coalesce(max(at),0)+1 FROM shared_entries),
 (SELECT coalesce(max(at),0)+1 FROM made)) FROM sharing",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        for id in ids {
            if is_erased(&tx, id)? {
                continue;
            }
            let known = tx
                .prepare(
                    "SELECT 1 FROM revisions WHERE id=?1
 UNION ALL SELECT 1 FROM shared_entries WHERE id=?1",
                )?
                .exists([id])?;
            if !known {
                return Err(Error::Missing);
            }
            let links = tx
                .prepare(&format!(
                    "SELECT id FROM ({CURRENT})
 WHERE json_extract(body,'$.from')=?1 OR json_extract(body,'$.to')=?1"
                ))?
                .query_map([id], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            for link in links {
                tx.execute("INSERT INTO revisions VALUES(?,?,NULL)", params![link, rev])?;
            }
            purge(&tx, id, at, &writer, rev)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Clean the files behind the tables. Deleted rows can stay readable in
    /// free pages, and a vector tells about the text it was made from.
    pub fn scrub(&mut self, embeddings: &Path) -> Result<(), Error> {
        let due = self
            .0
            .prepare("SELECT 1 FROM erased WHERE scrubbed=0")?
            .exists([])?;
        if !due {
            return Ok(());
        }
        if embeddings.is_file() && !embeddings.is_symlink() {
            let cache = Connection::open(embeddings)?;
            cache.execute_batch("PRAGMA secure_delete=ON; DELETE FROM vectors; VACUUM;")?;
        }
        self.0.execute_batch("VACUUM;")?;
        self.0.execute("UPDATE erased SET scrubbed=1", [])?;
        Ok(())
    }

    /// Files of other computers in the shared folder that still hold one of
    /// these entries. Each is cleaned by its own computer.
    pub fn shared_files_left(&self, ids: &BTreeSet<String>) -> Result<usize, Error> {
        let mut left = 0;
        for lines in share::journals(&self.0)? {
            let mut marked = BTreeSet::new();
            let mut unsure = false;
            for line in &lines {
                // A line that was cut short can hold the text.
                let Some(line) = line else {
                    unsure = true;
                    continue;
                };
                let Some(id) = line["id"].as_str().filter(|&id| ids.contains(id)) else {
                    continue;
                };
                if line["erased"] == true {
                    marked.insert(id);
                }
                unsure |= !line["entry"].is_null();
            }
            // Its computer writes the marks after it has cleaned the file.
            left += usize::from(unsure && marked.len() < ids.len());
        }
        Ok(left)
    }

    /// The IDs of entries that hold a text or held it once, and whether they
    /// still do.
    pub fn find(&self, text: &str) -> Result<BTreeMap<String, bool>, Error> {
        let mut found = BTreeMap::new();
        let mut stmt = self.0.prepare(
            "SELECT id, body FROM revisions WHERE body IS NOT NULL
 UNION ALL SELECT id, body FROM shared_entries WHERE body IS NOT NULL
 UNION ALL SELECT coalesce(origin,mid), json_object('text',content) FROM occurrences",
        )?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let body = serde_json::from_str(row.get_ref(1)?.as_str().map_err(|_| Error::Storage)?)?;
            if holds(&body, text) {
                found.insert(row.get(0)?, false);
            }
        }
        for line in share::journals(&self.0)?.into_iter().flatten().flatten() {
            if let Some(id) = line["id"].as_str()
                && holds(&line["entry"], text)
                && !is_erased(&self.0, id)?
            {
                found.insert(id.to_owned(), false);
            }
        }
        for (id, current) in &mut found {
            let body: Option<String> = self
                .0
                .query_row(
                    &format!("SELECT body FROM ({CURRENT}) WHERE id=?"),
                    [id],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(body) = body {
                *current = holds(&serde_json::from_str(&body)?, text);
            }
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_erasure_read_by_a_version_that_knew_none_is_done_after_the_update() {
        let dir = tempfile::tempdir().unwrap();
        let shared = dir.path().join("shared");
        std::fs::create_dir(&shared).unwrap();
        std::fs::write(
            shared.join("other.jsonl"),
            "{\"at\":5,\"by\":\"other\",\"id\":\"leak\",\"entry\":null,\"erased\":true}\n",
        )
        .unwrap();
        let path = dir.path().join("graph.sqlite3");
        let mut store = Store::open(&path).unwrap();
        store.set_shared_directory(shared.to_str()).unwrap();
        store.exchange().unwrap();
        store
            .0
            .execute_batch(
                r#"DROP TABLE erased;
ALTER TABLE occurrences DROP COLUMN origin;
PRAGMA user_version=4;
DELETE FROM revisions;
INSERT INTO revisions VALUES('leak',1,'{"rev":1,"type":"memory","text":"hunter2"}'),('leak',2,NULL);"#,
            )
            .unwrap();
        let writer: String = store
            .0
            .query_row("SELECT writer FROM sharing", [], |r| r.get(0))
            .unwrap();
        // An earlier version passes no mark on.
        std::fs::write(shared.join(format!("{writer}.jsonl")), "").unwrap();
        drop(store);
        let mut store = Store::open(&path).unwrap();
        assert!(!store.find("hunter2").unwrap().is_empty());
        store.exchange().unwrap();
        assert!(store.find("hunter2").unwrap().is_empty());
    }

    #[test]
    fn a_block_merged_by_an_earlier_version_is_traced_to_its_own_id() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("graph.sqlite3");
        Store::open(&path)
            .unwrap()
            .0
            .execute_batch(
                r#"DROP TABLE erased;
ALTER TABLE occurrences DROP COLUMN origin;
PRAGMA user_version=4;
INSERT INTO revisions VALUES
 ('unrelated',1,'{"rev":1,"type":"memory","text":"hunter2"}'),
 ('unrelated',2,'{"rev":2,"type":"memory","text":"Ink"}'),
 ('md:k:0',3,'{"rev":3,"type":"memory","text":"hunter2","source":"md:k"}'),
 ('clean',4,'{"rev":4,"type":"memory","text":"Safe"}'),
 ('md:k:0',5,NULL);
INSERT INTO occurrences VALUES('md:k',0,'clean','hunter2');"#,
            )
            .unwrap();
        let blocks = |store: &Store| {
            store
                .0
                .query_row("SELECT count(*) FROM occurrences", [], |r| {
                    r.get::<_, i64>(0)
                })
                .unwrap()
        };
        let mut store = Store::open(&path).unwrap();
        store.erase(&["unrelated".to_owned()].into()).unwrap();
        assert_eq!(blocks(&store), 1);
        store.erase(&["md:k:0".to_owned()].into()).unwrap();
        assert_eq!(blocks(&store), 0);
        assert!(store.find("hunter2").unwrap().is_empty());
    }

    #[test]
    fn an_erasure_clears_the_vectors_once() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("embeddings.sqlite3");
        let count = |add: bool| {
            let db = Connection::open(&cache).unwrap();
            db.execute_batch("CREATE TABLE IF NOT EXISTS vectors(k BLOB PRIMARY KEY,v BLOB)")
                .unwrap();
            if add {
                db.execute("INSERT INTO vectors VALUES(x'01',x'02')", [])
                    .unwrap();
            }
            db.query_row("SELECT count(*) FROM vectors", [], |r| r.get::<_, i64>(0))
                .unwrap()
        };
        let mut store = Store::open(&dir.path().join("graph.sqlite3")).unwrap();
        store
            .0
            .execute("INSERT INTO revisions VALUES('a',1,NULL)", [])
            .unwrap();
        assert_eq!(count(true), 1);
        store.scrub(&cache).unwrap();
        assert_eq!(count(false), 1);
        store.erase(&["a".to_owned()].into()).unwrap();
        store.scrub(&cache).unwrap();
        assert_eq!(count(true), 1);
        store.scrub(&cache).unwrap();
        assert_eq!(count(false), 1);
    }
}
