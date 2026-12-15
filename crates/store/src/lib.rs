//! Append only changed records. A null body retires an ID.
use graph::Graph;
use rusqlite::{Connection, TransactionBehavior, params};
use std::path::Path;

#[derive(Debug)]
pub enum Error {
    Stale,
    ReusedId,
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

pub struct Store(Connection);
const CURRENT: &str = "SELECT id, body FROM revisions r
    WHERE rev=(SELECT max(rev) FROM revisions WHERE id=r.id)
    AND body IS NOT NULL";

impl Store {
    pub fn open(path: &Path) -> Result<Self, Error> {
        let mut db = Connection::open(path)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        match tx.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? {
            0 => tx.execute_batch(
                "CREATE TABLE revisions (
 id TEXT NOT NULL, rev INTEGER NOT NULL, body TEXT,
 PRIMARY KEY (id, rev)
 ) WITHOUT ROWID;
 CREATE INDEX by_version ON revisions(rev);
 PRAGMA user_version = 1;",
            )?,
            1 => (),
            _ => return Err(Error::Storage),
        }
        tx.commit()?;
        Ok(Self(db))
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
                serde_json::from_str(&row.get::<_, String>(1)?)?,
            );
        }
        Ok(graph)
    }

    pub fn history(
        &self,
        id: &str,
        after: i64,
        limit: u32,
    ) -> Result<Vec<(i64, Option<graph::Entry>)>, Error> {
        let mut statement = self.0.prepare(
            "SELECT rev,body FROM revisions
            WHERE id=?1 AND rev>?2 ORDER BY rev LIMIT ?3",
        )?;
        let mut rows = statement.query(params![id, after, limit])?;
        let mut history = Vec::new();
        while let Some(row) = rows.next()? {
            let body: Option<String> = row.get(1)?;
            history.push((
                row.get(0)?,
                body.as_deref().map(serde_json::from_str).transpose()?,
            ));
        }
        Ok(history)
    }

    /// The input carries its base version. Edited entries carry base + 1.
    pub fn commit(&mut self, graph: &Graph) -> Result<(), Error> {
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
            tx.execute(
                "INSERT INTO revisions VALUES (?1,?2,?3)",
                params![id, next, serde_json::to_string(entry)?],
            )?;
        }
        for id in active {
            tx.execute(
                "INSERT INTO revisions VALUES (?1,?2,NULL)",
                params![id, next],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}
fn version(db: &Connection) -> Result<i64, Error> {
    Ok(
        db.query_row("SELECT coalesce(max(rev),0) FROM revisions", [], |r| {
            r.get(0)
        })?,
    )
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
            graph::Entry {
                rev: 1,
                source: None,
                data: graph::Data::Memory { text: "ink".into() },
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
