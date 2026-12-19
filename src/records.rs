//! The memories of other secretaries. They are read and never changed.
use crate::{Result, root, storage_error};
use akasha_cortex_graph::Graph;
use akasha_cortex_store::Store;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    version: i64,
    name: String,
    #[serde(default)]
    read: BTreeMap<String, Folders>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Folders {
    cortex: Option<PathBuf>,
    archive: Option<PathBuf>,
}

fn copies() -> Result<PathBuf> {
    Ok(root::directory()?.join("records"))
}

/// Whether a folder meets the one in which the copies of other records are
/// kept and deleted. Nothing a person keeps or shares may be there.
pub fn meets_copies(folder: &Path) -> Result<bool> {
    let (folder, copies) = (resolve(folder), resolve(&copies()?));
    Ok(folder.starts_with(&copies) || copies.starts_with(&folder))
}

/// Follow links as far as the path exists, so that two spellings of a folder
/// compare equal before it is created.
fn resolve(path: &Path) -> PathBuf {
    match (path.canonicalize(), path.parent(), path.file_name()) {
        (Ok(path), _, _) => path,
        (_, Some(parent), Some(name)) => resolve(parent).join(name),
        // It ends in `..`, below a folder that is yet to be created.
        (_, Some(parent), None) => {
            let mut path = resolve(parent);
            path.pop();
            path
        }
        _ => path.to_owned(),
    }
}

impl Settings {
    /// Without the file there are no other records.
    pub fn read() -> Result<Option<Self>> {
        let bytes = match fs::read(root::data_root()?.join("records.json")) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err("invalid_configuration"),
        };
        let settings = serde_json::from_slice::<Self>(&bytes)
            .ok()
            .filter(Self::is_valid)
            .ok_or("invalid_configuration")?;
        for folder in settings.folders() {
            if meets_copies(folder)? {
                return Err("invalid_configuration");
            }
        }
        Ok(Some(settings))
    }

    fn is_valid(&self) -> bool {
        let named = |name: &str| !name.trim().is_empty() && !name.contains(['/', ':']);
        self.version == 1
            && named(&self.name)
            && self.read.iter().all(|(name, folders)| {
                let mut all = folders.cortex.iter().chain(&folders.archive).peekable();
                named(name)
                    && *name != self.name
                    && all.peek().is_some()
                    && all.all(|folder| folder.is_absolute())
            })
    }

    fn folders(&self) -> impl Iterator<Item = &PathBuf> {
        self.read
            .values()
            .filter_map(|folders| folders.cortex.as_ref())
    }

    /// Whether what is written to a folder would end up in another record.
    pub fn holds(&self, shared: &str) -> bool {
        let shared = resolve(Path::new(shared));
        self.folders()
            .any(|folder| shared.starts_with(resolve(folder)))
    }
}

/// Refuse a change that names a record other than the own one, or an entry
/// by the form in which the memories of another record are cited.
pub fn refuse_foreign<'a>(
    record: Option<&str>,
    ids: impl IntoIterator<Item = &'a str>,
) -> Result<()> {
    let settings = Settings::read()?;
    let own = settings.as_ref().map(|s| s.name.as_str());
    let others = || settings.iter().flat_map(|s| s.read.keys());
    if record.is_some() && record != own
        || ids
            .into_iter()
            .any(|id| others().any(|name| cited(name, id).is_some()))
    {
        return Err("foreign_record");
    }
    Ok(())
}

pub fn cite(record: &str, id: &str) -> String {
    format!("{record}/cortex:{id}")
}

fn cited<'a>(record: &str, reference: &'a str) -> Option<&'a str> {
    reference.strip_prefix(record)?.strip_prefix("/cortex:")
}

struct Other {
    name: String,
    directory: PathBuf,
    /// Nothing when the record could not be read completely. A part that is
    /// missing could be the erasure of what is still here.
    store: Option<Store>,
}

/// Every other record as of now.
#[derive(Default)]
pub struct Records {
    own: Option<String>,
    others: Vec<Other>,
}

/// Which records a request concerns.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scope<'a> {
    All,
    Own,
    Named(&'a str),
}

/// One record to read. The own one has no name.
pub struct Source<'a> {
    pub name: Option<&'a str>,
    pub directory: PathBuf,
    pub store: &'a Store,
}

impl Records {
    /// Take in what the other records share, each into a store of its own
    /// that is never shared, and delete the stores no longer asked for.
    pub fn take_in(settings: Option<Settings>) -> Result<Self> {
        let base = copies()?;
        if base.is_symlink() {
            return Err("invalid_configuration");
        }
        let settings = settings.unwrap_or_default();
        // Another folder is another record, even under the same name.
        let wanted: Vec<_> = settings
            .read
            .into_iter()
            .filter_map(|(name, folders)| {
                let folder = folders.cortex?;
                let label = serde_json::to_vec(&(&name, &folder)).ok()?;
                let directory = base.join(akasha_cortex_fragment::fingerprint(&label));
                Some((name, folder, directory))
            })
            .collect();
        let keep: BTreeSet<_> = wanted.iter().map(|(_, _, dir)| dir.clone()).collect();
        prune(&base, &keep).map_err(|_| "storage_error")?;
        let others = wanted
            .into_iter()
            .map(|(name, folder, directory)| Other {
                store: follow(&folder, &directory).ok(),
                name,
                directory,
            })
            .collect();
        Ok(Self {
            own: Some(settings.name).filter(|name| !name.is_empty()),
            others,
        })
    }

    /// The records to answer from, the own one first.
    pub fn select<'a>(&'a self, own: &'a Store, scope: Scope) -> Result<Vec<Source<'a>>> {
        let source = |other: &'a Other| {
            Some(Source {
                name: Some(&other.name),
                directory: other.directory.clone(),
                store: other.store.as_ref()?,
            })
        };
        let mine = Source {
            name: None,
            directory: root::directory()?,
            store: own,
        };
        match scope {
            Scope::Named(name) if self.own.as_deref() != Some(name) => {
                let other = self
                    .others
                    .iter()
                    .find(|other| other.name == name)
                    .ok_or("unknown_record")?;
                Ok(vec![source(other).ok_or("unreadable_record")?])
            }
            Scope::All => Ok(std::iter::once(mine)
                .chain(self.others.iter().filter_map(source))
                .collect()),
            Scope::Own | Scope::Named(_) => Ok(vec![mine]),
        }
    }

    pub fn view(&self, own: &Store, scope: Scope) -> Result<View> {
        let mut view = View::default();
        for source in self.select(own, scope)? {
            view.graphs
                .push(source.store.load().map_err(storage_error)?);
            view.names.push(source.name.map(str::to_owned));
            view.directories.push(source.directory);
        }
        Ok(view)
    }

    /// The record and the ID that a reference to a memory stands for.
    pub fn resolve<'a>(&'a self, reference: &'a str) -> (Option<&'a str>, &'a str) {
        self.others
            .iter()
            .find_map(|other| Some((Some(other.name.as_str()), cited(&other.name, reference)?)))
            .unwrap_or((None, reference))
    }

    /// Say in an answer from all records which of them it lacks.
    pub fn report(&self, scope: Scope, answer: &mut Value) {
        let unreadable: Vec<_> = self
            .others
            .iter()
            .filter(|other| other.store.is_none())
            .map(|other| &other.name)
            .collect();
        if scope == Scope::All && !unreadable.is_empty() {
            answer["unreadable_records"] = json!(unreadable);
        }
    }
}

/// A snapshot of some records. A position stands for the same one in each list.
#[derive(Default)]
pub struct View {
    pub graphs: Vec<Graph>,
    pub names: Vec<Option<String>>,
    pub directories: Vec<PathBuf>,
}

impl View {
    /// Tell where an entry comes from, unless it is the own record.
    pub fn mark(&self, graph: usize, item: &mut Value) {
        mark(self.names[graph].as_deref(), item);
    }

    pub fn cite(&self, (graph, id): (usize, &str)) -> String {
        match &self.names[graph] {
            Some(name) => cite(name, id),
            None => id.to_owned(),
        }
    }

    /// A plain ID belongs to the first record, which is the own one unless
    /// the request named another.
    pub fn key<'a>(&self, reference: &'a str) -> (usize, &'a str) {
        self.names
            .iter()
            .enumerate()
            .find_map(|(i, name)| Some((i, cited(name.as_deref()?, reference)?)))
            .unwrap_or((0, reference))
    }
}

pub fn mark(record: Option<&str>, item: &mut Value) {
    if let Some(name) = record {
        item["record"] = json!(name);
    }
}

/// Whether this command named the folder. Whatever else lies there was put
/// there by the person.
fn is_ours(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.len() == 64 && name.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn prune(base: &Path, keep: &BTreeSet<PathBuf>) -> io::Result<()> {
    let entries = match fs::read_dir(base) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        entries => entries?,
    };
    for entry in entries {
        let path = entry?.path();
        if !keep.contains(&path) && is_ours(&path) {
            if path.is_dir() {
                fs::remove_dir_all(path)?;
            } else {
                fs::remove_file(path)?;
            }
        }
    }
    Ok(())
}

fn follow(folder: &Path, directory: &Path) -> Result<Store> {
    root::create_private(directory).map_err(|_| "storage_error")?;
    let mut store = Store::open(&directory.join("graph.sqlite3")).map_err(storage_error)?;
    let taken = store.follow(folder);
    // What could be read can hold an erasure even when the rest could not.
    root::finish_erasures(&mut store, directory);
    taken.map_err(storage_error)?;
    Ok(store)
}
