//! Append only changed records. A null body retires an ID.
mod documents;
mod erase;
mod share;
use akasha_cortex_graph::{Data, Entry, Graph};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::path::Path;

#[derive(Debug)]
pub enum Error {
    Stale,
    ReusedId,
    KeyReused,
    Missing,
    Sharing,
    Storage,
}
impl From<rusqlite::Error> for Error {
    fn from(_: rusqlite::Error) -> Self {
        Self::Storage
    }
}
impl From<serde_json::Error> for Error {
    fn from(_: serde_json::Error) -> Self {
        Self::Storage
    }
}

#[derive(Default)]
pub struct Selection {
    pub ids: Option<Vec<String>>,
    pub sources: Option<Vec<String>>,
    pub kind: Option<String>,
    pub incident: Option<String>,
    pub after: Option<String>,
    pub since: Option<i64>,
    pub contains: Option<String>,
    pub pinned: Option<bool>,
    pub changes: bool,
    pub degree: bool,
}

impl Store {
    /// The transaction pins a single generation even when the consumer streams pages.
    pub fn scan(
        &self,
        s: &Selection,
        expected: Option<i64>,
        mut visit: impl FnMut(i64, serde_json::Value) -> Result<bool, Error>,
    ) -> Result<i64, Error> {
        let tx = self.0.unchecked_transaction()?;
        let v = version(&tx)?;
        if expected.is_some_and(|n| n != v) {
            return Err(Error::Stale);
        }
        let mut degree = std::collections::HashMap::<String, usize>::new();
        if s.degree {
            let mut stmt = tx.prepare(CURRENT)?;
            let mut rows = stmt.query([])?;
            while let Some(row) = rows.next()? {
                let entry: Entry =
                    serde_json::from_str(row.get_ref(1)?.as_str().map_err(|_| Error::Storage)?)?;
                if let Data::Link {
                    kind, from, weight, ..
                } = entry.data
                    && kind != "next"
                    && weight > 0.0
                {
                    *degree.entry(from).or_default() += 1;
                }
            }
        }
        let mut stmt = tx.prepare(
            "SELECT id, rev, body FROM revisions r
 WHERE rev=(SELECT max(rev) FROM revisions WHERE id=r.id)
 AND (body IS NOT NULL OR ?1)
 AND (?2 IS NULL OR id IN (SELECT value FROM json_each(?2)))
 AND (?3 IS NULL OR json_extract(body,'$.source') IN (SELECT value FROM json_each(?3)) OR EXISTS(SELECT 1 FROM json_each(body,'$.sources') WHERE value IN (SELECT value FROM json_each(?3))))
 AND (?4 IS NULL OR coalesce(json_extract(body,'$.type'),'retired')=?4)
 AND (?5 IS NULL OR json_extract(body,'$.from')=?5 OR json_extract(body,'$.to')=?5)
 AND (?6 IS NULL OR id>?6) AND (?7 IS NULL OR rev>?7)
 AND (?8 IS NULL OR instr(json_extract(body,'$.text'),?8)>0)
 AND (?9 IS NULL OR (json_extract(body,'$.type')='memory' AND coalesce(json_extract(body,'$.pinned'),0)=?9))
 ORDER BY id",
        )?;
        let mut rows = stmt.query(params![
            s.changes,
            s.ids.as_ref().map(serde_json::to_string).transpose()?,
            s.sources.as_ref().map(serde_json::to_string).transpose()?,
            s.kind,
            s.incident,
            s.after,
            s.since,
            s.contains,
            s.pinned
        ])?;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let body = row
                .get_ref(2)?
                .as_str_or_null()
                .map_err(|_| Error::Storage)?;
            let mut item = match body {
                Some(body) => serde_json::from_str(body)?,
                None => serde_json::json!({"rev":row.get::<_,i64>(1)?,"type":"retired"}),
            };
            if s.degree {
                item["outgoing"] = serde_json::json!(degree.get(&id).copied().unwrap_or(0));
            }
            item["id"] = id.into();
            if !visit(v, item)? {
                break;
            }
        }
        Ok(v)
    }
}

pub struct Store(Connection);
const CURRENT: &str = "SELECT id, body FROM revisions r
    WHERE rev=(SELECT max(rev) FROM revisions WHERE id=r.id)
    AND body IS NOT NULL";

impl Store {
    pub fn open(path: &Path) -> Result<Self, Error> {
        let mut db = Connection::open(path)?;
        db.execute_batch("PRAGMA secure_delete=ON;")?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let schema = tx.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?;
        match schema {
            0 => tx.execute_batch(
                "CREATE TABLE revisions (
 id TEXT NOT NULL, rev INTEGER NOT NULL, body TEXT,
 PRIMARY KEY (id, rev)
 ) WITHOUT ROWID;
 CREATE INDEX by_version ON revisions(rev);
 PRAGMA user_version = 1;",
            )?,
            1..=5 => (),
            _ => return Err(Error::Storage),
        }
        if schema < 2 {
            tx.execute_batch(
                "CREATE TABLE receipts (key TEXT PRIMARY KEY, digest TEXT NOT NULL);
                              PRAGMA user_version = 2;",
            )?;
        }
        if schema < 3 {
            documents::migrate(&tx)?;
        }
        if schema < 4 {
            share::migrate(&tx)?;
        }
        if schema < 5 {
            erase::migrate(&tx)?;
        }
        tx.commit()?;
        Ok(Self(db))
    }

    /// Insert a self-contained graph once. The boolean reports new work.
    pub fn append(&mut self, key: &str, digest: &str, batch: &Graph) -> Result<(i64, bool), Error> {
        self.append_with_initialization(key, digest, batch, false)
    }

    /// Queue origins with the receipt so a retry only drains unfinished work.
    pub fn append_with_initialization(
        &mut self,
        key: &str,
        digest: &str,
        batch: &Graph,
        initialize: bool,
    ) -> Result<(i64, bool), Error> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let current = version(&tx)?;
        let prior: Option<String> = tx
            .query_row("SELECT digest FROM receipts WHERE key=?1", [key], |r| {
                r.get(0)
            })
            .optional()?;
        if let Some(prior) = prior {
            return if prior == digest {
                Ok((current, false))
            } else {
                Err(Error::KeyReused)
            };
        }
        let next = current.checked_add(1).ok_or(Error::Storage)?;
        {
            let mut exists = tx.prepare("SELECT 1 FROM revisions WHERE id=?1")?;
            let mut insert = tx.prepare("INSERT INTO revisions VALUES (?1,?2,?3)")?;
            for (id, entry) in &batch.entries {
                if exists.exists([id])? {
                    return Err(Error::ReusedId);
                }
                let mut entry = entry.clone();
                entry.rev = next;
                insert.execute(params![id, next, serde_json::to_string(&entry)?])?;
                if initialize && matches!(entry.data, Data::Memory { .. }) {
                    tx.execute("INSERT INTO pending VALUES(?)", [id])?;
                }
            }
        }
        tx.execute(
            "INSERT INTO receipts(key,digest) VALUES (?1,?2)",
            [key, digest],
        )?;
        tx.commit()?;
        Ok((next, true))
    }

    pub fn version(&self) -> Result<i64, Error> {
        version(&self.0)
    }
    pub fn load(&self) -> Result<Graph, Error> {
        let tx = self.0.unchecked_transaction()?;
        let version = version(&tx)?;
        let mut graph = Graph {
            version,
            ..Graph::default()
        };
        let mut stmt = tx.prepare(CURRENT)?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            graph.entries.insert(
                row.get(0)?,
                serde_json::from_str(row.get_ref(1)?.as_str().map_err(|_| Error::Storage)?)?,
            );
        }
        Ok(graph)
    }

    pub fn history(
        &self,
        id: &str,
        after: i64,
        limit: u32,
    ) -> Result<Vec<(i64, Option<Entry>)>, Error> {
        let mut statement = self.0.prepare(
            "SELECT rev,body FROM revisions
            WHERE id=?1 AND rev>?2 ORDER BY rev LIMIT ?3",
        )?;
        let mut rows = statement.query(params![id, after, limit])?;
        let mut history = Vec::new();
        while let Some(row) = rows.next()? {
            let body = row
                .get_ref(1)?
                .as_str_or_null()
                .map_err(|_| Error::Storage)?;
            history.push((row.get(0)?, body.map(serde_json::from_str).transpose()?));
        }
        Ok(history)
    }

    /// The input carries its base version. Edited entries carry base + 1.
    pub fn commit(&mut self, graph: &Graph) -> Result<(), Error> {
        self.commit_with_initialization(graph, false, &[])
    }
    pub fn commit_with_initialization(
        &mut self,
        graph: &Graph,
        initialize: bool,
        merges: &[(String, String)],
    ) -> Result<(), Error> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if version(&tx)? != graph.version {
            return Err(Error::Stale);
        }
        let next = graph.version + 1;
        let mut active = tx
            .prepare(CURRENT)?
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
        let mut edited = std::collections::BTreeSet::new();
        for (id, entry) in &graph.entries {
            let existing = active.remove(id);
            if entry.rev != next {
                continue;
            }
            if !existing
                && tx
                    .prepare("SELECT 1 FROM revisions WHERE id=?1")?
                    .exists([id])?
            {
                return Err(Error::ReusedId);
            }
            match &entry.data {
                Data::Memory { .. } if !existing && initialize => {
                    tx.execute("INSERT INTO pending VALUES(?)", [id])?;
                }
                Data::Memory { .. } => {
                    // A pin says nothing about what the memory relates to.
                    let only_pinned = documents::current(&tx, id)?.is_some_and(|before| {
                        before
                            == Entry {
                                rev: before.rev,
                                pinned: before.pinned,
                                ..entry.clone()
                            }
                    });
                    if !only_pinned {
                        edited.insert(id.clone());
                    }
                }
                Data::Link { from, .. } => {
                    edited.insert(from.clone());
                }
            }
            tx.execute(
                "INSERT INTO revisions VALUES (?1,?2,?3)",
                params![id, next, serde_json::to_string(entry)?],
            )?;
        }
        for id in active {
            edited.insert(id.clone());
            if let Some(Entry {
                data: Data::Link { from, .. },
                ..
            }) = documents::current(&tx, &id)?
            {
                edited.insert(from);
            }
            tx.execute(
                "INSERT INTO revisions VALUES (?1,?2,NULL)",
                params![id, next],
            )?;
        }
        for id in edited {
            tx.execute("DELETE FROM pending WHERE id=?", [id])?;
        }
        for (id, into) in merges {
            documents::follow(&tx, id, into)?;
        }
        tx.commit()?;
        Ok(())
    }
}
fn version(db: &Connection) -> Result<i64, Error> {
    Ok(
        db.query_row("SELECT max(coalesce((SELECT max(rev) FROM revisions),0), coalesce((SELECT max(generation) FROM receipts),0))", [], |r| {
            r.get(0)
        })?,
    )
}

#[cfg(test)]
mod append_tests {
    use super::*;
    #[test]
    fn receipt_survives_later_edits_and_conflict_does_not_reserve_key() {
        let mut store = Store::open(Path::new(":memory:")).unwrap();
        let mut batch = Graph::default();
        batch.entries.insert(
            "m".into(),
            Entry {
                sources: vec![],
                pinned: false,
                rev: 1,
                source: None,
                data: Data::Memory {
                    text: "Paper".into(),
                },
            },
        );
        assert_eq!(store.append("a", "digest", &batch).unwrap(), (1, true));
        assert!(matches!(
            store.append("b", "other", &batch),
            Err(Error::ReusedId)
        ));
        let mut g = store.load().unwrap();
        g.entries.clear();
        store.commit(&g).unwrap();
        assert_eq!(store.append("a", "digest", &batch).unwrap(), (2, false));
        assert!(store.load().unwrap().entries.is_empty());
        assert!(matches!(
            store.append("a", "changed", &batch),
            Err(Error::KeyReused)
        ));
        let entry = batch.entries.remove("m").unwrap();
        batch.entries.insert("new".into(), entry);
        assert_eq!(store.append("b", "other", &batch).unwrap(), (3, true));
        assert_eq!(store.load().unwrap().entries["new"].rev, 3);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_writers_cannot_overwrite_committed_graphs() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("graph.db");
        let mut a = Store::open(&path).unwrap();
        let mut b = Store::open(&path).unwrap();
        let mut graph = a.load().unwrap();
        assert_eq!(graph.version, 0);
        graph.entries.insert(
            "a".into(),
            Entry {
                sources: vec![],
                pinned: false,
                rev: 1,
                source: None,
                data: Data::Memory { text: "ink".into() },
            },
        );
        a.commit(&graph).unwrap();
        assert!(matches!(b.commit(&graph), Err(Error::Stale)));
        let saved = Store::open(&path).unwrap().load().unwrap();
        assert_eq!(saved.version, 1);
        assert_eq!(graph.entries, saved.entries);
        let mut retired = saved;
        retired.entries.clear();
        b.commit(&retired).unwrap();
        assert!(a.load().unwrap().entries.is_empty());
        assert_eq!(
            a.history("a", 0, 10).unwrap(),
            vec![(1, Some(graph.entries["a"].clone())), (2, None)]
        );
        graph.version = 2;
        graph.entries.get_mut("a").unwrap().rev = 3;
        assert!(matches!(a.commit(&graph), Err(Error::ReusedId)));
    }
}
