//! The producer's block IDs identify positions, not durable memory IDs.
use super::{CURRENT, Error, Store, version};
use akasha_cortex_graph::{Data, Entry, Graph};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub(super) fn migrate(db: &Connection) -> Result<(), Error> {
    db.execute_batch("ALTER TABLE receipts ADD COLUMN generation INTEGER NOT NULL DEFAULT 0;
CREATE INDEX receipt_generation ON receipts(generation);
CREATE TABLE prior_documents(key TEXT,digest TEXT,PRIMARY KEY(key,digest)) WITHOUT ROWID;
CREATE TABLE occurrences(key TEXT,slot INTEGER,mid TEXT,content TEXT,PRIMARY KEY(key,slot)) WITHOUT ROWID;
CREATE INDEX matching_content ON occurrences(content);
CREATE INDEX memory_sources ON occurrences(mid);
CREATE TABLE pending(id TEXT PRIMARY KEY) WITHOUT ROWID;
INSERT INTO occurrences
 SELECT c.key,cast(substr(r.id,length(c.key)+2) as integer),r.id,json_extract(r.body,'$.text')
 FROM revisions r JOIN receipts c ON c.key=json_extract(r.body,'$.source')
 WHERE c.key LIKE 'md:%' AND json_extract(r.body,'$.type')='memory'
 AND r.id=c.key||':'||cast(substr(r.id,length(c.key)+2) as integer)
 AND rev=(SELECT min(rev) FROM revisions WHERE id=r.id);
INSERT INTO pending SELECT DISTINCT mid FROM occurrences
 WHERE (SELECT count(*) FROM revisions WHERE id=mid)=1
 AND mid NOT IN (SELECT json_extract(body,'$.from') FROM revisions
 WHERE json_extract(body,'$.type')='link' AND json_extract(body,'$.kind')!='next');
PRAGMA user_version=3;")?;
    Ok(())
}

pub(super) fn current(db: &Connection, id: &str) -> Result<Option<Entry>, Error> {
    let body: Option<String> = db
        .query_row(
            "SELECT body FROM revisions WHERE id=? ORDER BY rev DESC LIMIT 1",
            [id],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    Ok(body.map(|s| serde_json::from_str(&s)).transpose()?)
}
/// Let the blocks of a merged memory stand for the one that stays.
pub(super) fn follow(db: &Connection, id: &str, into: &str) -> Result<(), Error> {
    db.execute(
        "UPDATE occurrences SET mid=?2, origin=coalesce(origin,mid) WHERE mid=?1",
        [id, into],
    )?;
    Ok(())
}
fn is_document(db: &Connection, source: &str) -> Result<bool, Error> {
    Ok(db
        .prepare("SELECT 1 FROM receipts WHERE key=? AND key LIKE 'md:%'")?
        .exists([source])?)
}
/// Callers choose IDs freely, so the first revision tells whether an import
/// made the memory.
fn is_block(db: &Connection, id: &str) -> Result<bool, Error> {
    let origin: Option<String> = db
        .query_row(
            "SELECT json_extract(body,'$.source') FROM revisions
 WHERE id=? ORDER BY rev LIMIT 1",
            [id],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    let Some(origin) = origin else {
        return Ok(false);
    };
    Ok(is_document(db, &origin)?
        && id
            .strip_prefix(&origin)
            .is_some_and(|slot| slot.starts_with(':')))
}
fn save(db: &Connection, id: &str, rev: i64, entry: Option<&Entry>) -> Result<(), Error> {
    db.execute(
        "INSERT INTO revisions VALUES(?,?,?)",
        params![id, rev, entry.map(serde_json::to_string).transpose()?],
    )?;
    Ok(())
}
fn fresh(db: &Connection, id: &str, rev: i64) -> Result<String, Error> {
    if db
        .prepare("SELECT 1 FROM revisions WHERE id=?")?
        .exists([id])?
    {
        Ok(format!("{id}:v{rev}"))
    } else {
        Ok(id.to_owned())
    }
}

impl Store {
    pub fn reconcile(
        &mut self,
        key: &str,
        digest: &str,
        doc: &Graph,
        expected: Option<i64>,
    ) -> Result<(i64, bool), Error> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let base = version(&tx)?;
        let prior: Option<String> = tx
            .query_row("SELECT digest FROM receipts WHERE key=?", [key], |r| {
                r.get(0)
            })
            .optional()?;
        if prior.as_deref() == Some(digest) {
            return Ok((base, false));
        }
        if expected.is_some_and(|v| v != base) {
            return Err(Error::Stale);
        }
        if expected.is_none()
            && tx
                .prepare("SELECT 1 FROM prior_documents WHERE key=? AND digest=?")?
                .exists(params![key, digest])?
        {
            return Err(Error::KeyReused);
        }
        let rev = base.checked_add(1).ok_or(Error::Storage)?;
        let n = doc.entries.len().div_ceil(2);
        if n == 0 || doc.entries.len() != 2 * n - 1 {
            return Err(Error::Storage);
        }
        let mut old = BTreeMap::<String, VecDeque<(String, Option<String>)>>::new();
        let mut affected = BTreeSet::new();
        {
            let mut stmt =
                tx.prepare("SELECT mid,content,origin FROM occurrences WHERE key=? ORDER BY slot")?;
            let mut rows = stmt.query([key])?;
            while let Some(r) = rows.next()? {
                let mid: String = r.get(0)?;
                affected.insert(mid.clone());
                old.entry(r.get(1)?)
                    .or_default()
                    .push_back((mid, r.get(2)?));
            }
        }
        tx.execute("DELETE FROM occurrences WHERE key=?", [key])?;
        let mut new = BTreeMap::new();
        let mut chain = Vec::new();
        for i in 0..n {
            let slot = format!("{key}:{i}");
            let entry = doc.entries.get(&slot).ok_or(Error::Storage)?;
            let Data::Memory { text } = &entry.data else {
                return Err(Error::Storage);
            };
            if entry.source.as_deref() != Some(key) {
                return Err(Error::Storage);
            }
            if i > 0 {
                let link = doc
                    .entries
                    .get(&format!("{key}:next:{i}"))
                    .ok_or(Error::Storage)?;
                if !matches!(&link.data,Data::Link{from,to,kind,weight} if kind=="next"&&from==&format!("{key}:{}",i-1)&&to==&slot&&*weight==1.)
                    || link.source.as_deref() != Some(key)
                {
                    return Err(Error::Storage);
                }
            }
            let mut found = old.get_mut(text).and_then(VecDeque::pop_front);
            if found.is_none() {
                let mut stmt = tx
                    .prepare("SELECT DISTINCT mid FROM occurrences WHERE content=? ORDER BY mid")?;
                for row in stmt.query_map([text], |r| r.get::<_, String>(0))? {
                    let id = row?;
                    if new.contains_key(&id)
                        || current(&tx, &id)?.is_some_and(|e| e.data == entry.data)
                    {
                        found = Some((id, None));
                        break;
                    }
                }
            }
            let (id, origin) = if let Some(found) = found {
                found
            } else {
                let id = fresh(&tx, &slot, rev)?;
                new.insert(id.clone(), entry.clone());
                (id, None)
            };
            tx.execute(
                "INSERT INTO occurrences VALUES(?,?,?,?,?)",
                params![key, i as i64, id, text, origin],
            )?;
            affected.insert(id.clone());
            chain.push(id);
        }
        let mut retired = BTreeSet::new();
        let mut reassigned = BTreeMap::new();
        for id in affected {
            let added = new.contains_key(&id);
            let Some(mut e) = (if added {
                new.remove(&id)
            } else {
                current(&tx, &id)?
            }) else {
                retired.insert(id);
                continue;
            };
            let mut sources = tx
                .prepare("SELECT DISTINCT key FROM occurrences WHERE mid=? ORDER BY key")?
                .query_map([&id], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            // This import speaks only for its own document. The table of
            // occurrences misses what another computer merged.
            for source in e.source.iter().chain(&e.sources) {
                if source != key && !sources.contains(source) {
                    sources.push(source.clone());
                }
            }
            sources.sort();
            // A merge can tie a block to a memory that no import made.
            if sources.is_empty() && is_block(&tx, &id)? {
                save(&tx, &id, rev, None)?;
                retired.insert(id.clone());
                tx.execute("DELETE FROM pending WHERE id=?", [id])?;
                continue;
            }
            let first = match &e.source {
                Some(own) if sources.contains(own) && !is_document(&tx, own)? => Some(own.clone()),
                _ => sources.first().cloned(),
            };
            let all = if sources.len() > 1 { sources } else { vec![] };
            if added || e.source != first || e.sources != all {
                e.source = first;
                e.sources = all;
                e.rev = rev;
                save(&tx, &id, rev, Some(&e))?;
                if added {
                    tx.execute("INSERT INTO pending VALUES(?)", [id])?;
                } else {
                    reassigned.insert(id, e);
                }
            }
        }
        if let Some(prior) = &prior {
            tx.execute(
                "INSERT OR IGNORE INTO prior_documents VALUES(?,?)",
                params![key, prior],
            )?;
        }
        if prior.is_some() || !reassigned.is_empty() {
            let mut obsolete = vec![];
            let mut updates = vec![];
            let mut stmt = tx.prepare(CURRENT)?;
            let mut rows = stmt.query([])?;
            while let Some(row) = rows.next()? {
                let mut e: Entry = serde_json::from_str(&row.get::<_, String>(1)?)?;
                let Data::Link { from, to, kind, .. } = &e.data else {
                    continue;
                };
                let id: String = row.get(0)?;
                if (kind == "next" && e.source.as_deref() == Some(key))
                    || retired.contains(from)
                    || retired.contains(to)
                {
                    obsolete.push(id);
                } else if id.starts_with("suggestion:")
                    && kind.starts_with("suggested:")
                    && let Some(origin) = reassigned.get(from)
                {
                    e.source.clone_from(&origin.source);
                    e.sources.clone_from(&origin.sources);
                    e.rev = rev;
                    updates.push((id, e));
                }
            }
            drop(rows);
            for (id, e) in updates {
                save(&tx, &id, rev, Some(&e))?;
            }
            for id in obsolete {
                save(&tx, &id, rev, None)?;
            }
        }
        for (i, pair) in chain.windows(2).enumerate() {
            if pair[0] == pair[1] || retired.contains(&pair[0]) || retired.contains(&pair[1]) {
                continue;
            }
            let slot = format!("{key}:next:{}", i + 1);
            let id = fresh(&tx, &slot, rev)?;
            let mut e = doc.entries[&slot].clone();
            e.rev = rev;
            if let Data::Link { from, to, .. } = &mut e.data {
                *from = pair[0].clone();
                *to = pair[1].clone();
            }
            save(&tx, &id, rev, Some(&e))?;
        }
        tx.execute(
            "INSERT OR REPLACE INTO receipts(key,digest,generation) VALUES(?,?,?)",
            params![key, digest, rev],
        )?;
        tx.commit()?;
        Ok((rev, true))
    }
}
impl Store {
    pub fn pending(&self) -> Result<Vec<String>, Error> {
        Ok(self
            .0
            .prepare("SELECT id FROM pending ORDER BY id")?
            .query_map([], |row| row.get(0))?
            .collect::<Result<Vec<_>, _>>()?)
    }
    pub fn finish(
        &mut self,
        base: i64,
        origins: &[String],
        edges: &BTreeMap<String, Entry>,
    ) -> Result<i64, Error> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if version(&tx)? != base {
            return Err(Error::Stale);
        }
        for id in origins {
            if tx.execute("DELETE FROM pending WHERE id=?", [id])? != 1 {
                return Err(Error::Stale);
            }
        }
        let next = base.checked_add(1).ok_or(Error::Storage)?;
        for (id, edge) in edges {
            if tx
                .prepare("SELECT 1 FROM revisions WHERE id=?")?
                .exists([id])?
            {
                return Err(Error::ReusedId);
            }
            save(&tx, id, next, Some(edge))?;
        }
        tx.commit()?;
        Ok(if edges.is_empty() { base } else { next })
    }
}
