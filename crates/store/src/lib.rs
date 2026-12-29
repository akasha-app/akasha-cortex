//! One JSON file for every memory. The files are the only truth: nothing is
//! kept beside them that could say something else.
mod clock;
mod folder;

use akasha_cortex_graph::{Data, Entry, Graph};
use folder::{Batch, File, Folder, Link, Past};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

pub use clock::now;
pub use folder::encode;

#[derive(Debug, PartialEq)]
pub enum Error {
    InvalidId,
    KeyReused,
    Missing,
    ReusedId,
    Storage,
    Unreadable,
}

impl From<std::io::Error> for Error {
    fn from(_: std::io::Error) -> Self {
        Self::Storage
    }
}

pub struct Store {
    own: Folder,
    references: Vec<(String, Option<Folder>)>,
    /// Whether every reference was there.
    present: bool,
    /// Held as long as the store: what was read must still be true when it is
    /// written.
    _locks: Vec<fs::File>,
}

/// Whether the caller is going to change something.
#[derive(Clone, Copy, PartialEq)]
pub enum Access {
    Read,
    Write,
}

impl Store {
    pub fn open(
        data: &Path,
        cache: &Path,
        references: &BTreeMap<String, PathBuf>,
        access: Access,
    ) -> Result<Self, Error> {
        let lock = fs::File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(cache.join("lock"))?;
        let hold = |file: &fs::File| match access {
            Access::Read => file.lock_shared(),
            Access::Write => file.lock(),
        };
        hold(&lock)?;
        let mut locks = vec![lock];
        // The settings of another `AKASHA_DIR` can name the same memories. Not
        // every system can lock a folder.
        locks.extend(fs::File::open(data).ok().filter(|data| hold(data).is_ok()));
        let mut own = Folder::read(data)?;
        if access == Access::Write {
            own.finish_erasures()?;
        }
        // One that is not there says nothing, like a disk left at home.
        let there: Vec<_> = references
            .iter()
            .filter(|(_, path)| path.try_exists().unwrap_or(true))
            .map(|(name, path)| (name.clone(), Folder::read(path).ok()))
            .collect();
        Ok(Self {
            own,
            present: there.len() == references.len(),
            references: there,
            _locks: locks,
        })
    }

    pub fn version(&self) -> &str {
        &self.own.version
    }

    /// The memories that can be changed.
    pub fn own(&self) -> Graph {
        let mut graph = Graph {
            version: self.own.version.clone(),
            entries: BTreeMap::new(),
        };
        self.own.enter("", &mut graph);
        graph
    }

    /// Every memory, also those of the references.
    pub fn all(&self) -> Graph {
        let mut graph = self.own();
        for (name, folder) in &self.references {
            if let Some(folder) = folder {
                folder.enter(&format!("{name}/"), &mut graph);
            }
        }
        graph
    }

    /// The memories whose file says nothing, and the references that cannot be
    /// listed at all.
    pub fn unreadable(&self) -> Vec<String> {
        let mut found: Vec<_> = self.own.unreadable.keys().cloned().collect();
        for (name, folder) in &self.references {
            match folder {
                Some(folder) => {
                    found.extend(folder.unreadable.keys().map(|id| format!("{name}/{id}")))
                }
                None => found.push(name.clone()),
            }
        }
        found
    }

    /// Whether `all` holds everything there is. Only then is something that it
    /// lacks known to be gone.
    pub fn complete(&self) -> bool {
        self.present && self.unreadable().is_empty()
    }

    /// What a memory said before, oldest first.
    pub fn history(&self, id: &str) -> Result<Value, Error> {
        let (reference, id) = akasha_cortex_graph::place(id);
        let folder = if reference.is_empty() {
            Some(&self.own)
        } else {
            let named = self.references.iter().find(|(name, _)| name == reference);
            named.and_then(|(_, folder)| folder.as_ref())
        };
        let file = folder
            .and_then(|folder| folder.files.get(id))
            .filter(|file| file.erased.is_none())
            .ok_or(Error::Missing)?;
        let mut answer = json!({"created":file.created,"updated":file.updated,"text":file.text,"items":file.history});
        if let Some(retired) = &file.retired {
            answer["retired"] = json!(retired);
        }
        Ok(answer)
    }

    /// Whether a batch of this key was begun before. A crash can leave some of
    /// its memories unwritten.
    pub fn begun(&self, key: &str, digest: &str) -> Result<bool, Error> {
        let mut batches = self.own.files.values().filter_map(|f| f.batch.as_ref());
        match batches.find(|batch| batch.key == key) {
            Some(batch) if batch.digest != digest => Err(Error::KeyReused),
            found => Ok(found.is_some()),
        }
    }

    pub fn knows(&self, id: &str) -> bool {
        self.own.files.contains_key(id) || self.own.unreadable.contains_key(id)
    }

    /// Make the files say what `next` says. Entries of references are ignored.
    /// `batch` is the key and the digest that new memories remember.
    pub fn commit(&mut self, next: &Graph, batch: Option<(&str, &str)>) -> Result<(), Error> {
        let now = clock::now();
        let mut links = BTreeMap::<&str, Vec<Link>>::new();
        for (id, entry) in &next.entries {
            if let Data::Link {
                from,
                to,
                kind,
                weight,
            } = &entry.data
                && !id.contains('/')
            {
                links.entry(from).or_default().push(Link {
                    id: id.clone(),
                    to: to.clone(),
                    kind: kind.clone(),
                    weight: *weight,
                    source: entry.source.clone(),
                    sources: entry.sources.clone(),
                });
            }
        }
        let (mut new, mut changed, mut retired) = (vec![], vec![], vec![]);
        for (id, entry) in &next.entries {
            let Data::Memory { text } = &entry.data else {
                // A link may take the place of nothing that was ever a memory.
                if !id.contains('/') && self.knows(id) {
                    return Err(Error::ReusedId);
                }
                continue;
            };
            if id.contains('/') {
                continue;
            }
            let links = links.remove(id.as_str()).unwrap_or_default();
            let old = self.own.files.get(id);
            if old.is_some_and(|f| !f.current()) {
                return Err(Error::ReusedId);
            }
            if self.own.unreadable.contains_key(id) {
                return Err(Error::Unreadable);
            }
            let mut file = old.cloned().unwrap_or_else(|| File {
                id: id.clone(),
                created: now.clone(),
                updated: now.clone(),
                batch: batch.map(|(key, digest)| Batch {
                    key: key.into(),
                    digest: digest.into(),
                }),
                ..File::default()
            });
            if let Some(old) = old
                && (old.text != *text || old.source != entry.source)
            {
                file.history.push(Past {
                    until: now.clone(),
                    text: old.text.clone(),
                    source: old.source.clone(),
                });
                file.updated.clone_from(&now);
            }
            file.text.clone_from(text);
            file.source.clone_from(&entry.source);
            file.sources.clone_from(&entry.sources);
            file.pinned = entry.pinned;
            if links.iter().any(|l| file.erased_links.contains(&l.id)) {
                return Err(Error::ReusedId);
            }
            file.links = links;
            match old {
                None => new.push(file),
                Some(old) if *old != file => changed.push(file),
                Some(_) => (),
            }
        }
        for (id, old) in &self.own.files {
            if old.current() && !next.entries.contains_key(id) {
                let mut file = old.clone();
                file.retired = Some(now.clone());
                file.links.clear();
                retired.push(file);
            }
        }
        for file in &new {
            if encode(&file.id).len() > folder::LONGEST {
                return Err(Error::InvalidId);
            }
        }
        for file in new.iter().chain(&changed).chain(&retired) {
            self.own.free(&file.id)?;
        }
        // In this order a batch that is cut short leaves something twice, and
        // never loses what a merge moves.
        for file in new.into_iter().chain(changed).chain(retired) {
            self.own.write(file)?;
        }
        self.own.refresh()
    }

    /// Every entry that holds a text, with whether it still says so.
    pub fn find(&self, text: &str) -> Vec<(String, bool)> {
        let holds = |s: &str| s.contains(text);
        let sourced = |source: &Option<String>, sources: &[String]| {
            source.iter().chain(sources).any(|s| holds(s))
        };
        let mut found = vec![];
        for (id, file) in &self.own.files {
            let now = holds(&file.text) || sourced(&file.source, &file.sources);
            let before = file
                .history
                .iter()
                .any(|past| holds(&past.text) || sourced(&past.source, &[]));
            if now || before {
                found.push((id.clone(), now && file.current()));
            }
            for link in &file.links {
                if holds(&link.kind) || sourced(&link.source, &link.sources) {
                    found.push((link.id.clone(), true));
                }
            }
        }
        found.sort();
        found
    }

    /// What every version of these memories says and said.
    pub fn texts(&self, ids: &BTreeSet<String>) -> Result<Vec<String>, Error> {
        self.have(ids)?;
        let mut texts = vec![];
        for (id, file) in &self.own.files {
            if ids.contains(id) || self.own.copies.get(id).is_some_and(|id| ids.contains(id)) {
                texts.push(file.text.clone());
                texts.extend(file.history.iter().map(|past| past.text.clone()));
            }
        }
        Ok(texts)
    }

    /// Leave nothing of these memories and links but their IDs.
    pub fn erase(&mut self, ids: &BTreeSet<String>) -> Result<(), Error> {
        let links = self.have(ids)?;
        for id in ids.difference(&links) {
            self.own.write(File::erased(id, clock::now()))?;
        }
        let others: Vec<_> = self
            .own
            .files
            .values()
            .filter(|f| f.links.iter().any(|l| ids.contains(&l.id)))
            .cloned()
            .collect();
        for mut file in others {
            let (gone, kept): (Vec<_>, _) =
                file.links.into_iter().partition(|l| ids.contains(&l.id));
            file.links = kept;
            file.erased_links.extend(gone.into_iter().map(|l| l.id));
            self.own.write(file)?;
        }
        self.own.refresh()?;
        self.own.finish_erasures()
    }

    /// The IDs of the links, when there is something for each of `ids`.
    fn have(&self, ids: &BTreeSet<String>) -> Result<BTreeSet<String>, Error> {
        let files = self.own.files.values();
        let links: BTreeSet<_> = files
            .flat_map(|f| f.links.iter().map(|l| l.id.clone()))
            .collect();
        match ids.iter().all(|id| self.knows(id) || links.contains(id)) {
            true => Ok(links),
            false => Err(Error::Missing),
        }
    }
}

/// How the files become entries of a graph.
impl Folder {
    fn enter(&self, prefix: &str, graph: &mut Graph) {
        let named = |id: &str| format!("{prefix}{id}");
        for (id, file) in self.files.iter().filter(|(_, file)| file.current()) {
            graph.entries.insert(
                named(id),
                Entry {
                    created: file.created.clone(),
                    updated: file.updated.clone(),
                    copy_of: self.copies.get(id).map(|id| named(id)),
                    source: file.source.clone(),
                    sources: file.sources.clone(),
                    pinned: file.pinned,
                    data: Data::Memory {
                        text: file.text.clone(),
                    },
                },
            );
            for link in &file.links {
                graph.entries.insert(
                    named(&link.id),
                    Entry {
                        source: link.source.clone(),
                        sources: link.sources.clone(),
                        ..Entry::new(Data::Link {
                            from: named(id),
                            to: named(&link.to),
                            kind: link.kind.clone(),
                            weight: link.weight,
                        })
                    },
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_texts_of_a_memory_are_those_of_every_version() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        fs::create_dir(&data).unwrap();
        let version = |name: &str, text: &str, before: &str| {
            let past = json!([{"until":"2026-01-02T00:00:00Z","text":before}]);
            let file = json!({"id":"ink","text":text,"history":past});
            fs::write(data.join(name), file.to_string()).unwrap();
        };
        version("ink.json", "Dry ink", "Wet ink");
        version("ink 2.json", "Old ink", "New ink");
        let store = Store::open(&data, dir.path(), &BTreeMap::new(), Access::Write).unwrap();
        let mut texts = store.texts(&BTreeSet::from(["ink".into()])).unwrap();
        texts.sort();
        assert_eq!(texts, ["Dry ink", "New ink", "Old ink", "Wet ink"]);
    }
}
