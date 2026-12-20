//! Reading and writing the files of one folder.
use crate::Error;
use akasha_cortex_graph::fingerprint;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
};

/// A file name holds at most 255 bytes, and a service that synchronizes the
/// folder adds to it.
pub const LONGEST: usize = 200;

/// What a file says. A key this version does not know makes the file
/// unreadable, so that nothing a newer version wrote is dropped on a change.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct File {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub erased: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retired: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub created: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub updated: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub batch: Option<Batch>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
    /// Links another computer may still have in its version.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub erased_links: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<Past>,
}

/// The request that made a memory, so that repeating it changes nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub key: String,
    pub digest: String,
}

/// A link lies in the file of the memory it leads away from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub id: String,
    pub to: String,
    pub kind: String,
    pub weight: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Past {
    pub until: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

impl File {
    pub fn erased(id: &str, at: String) -> Self {
        Self {
            id: id.into(),
            erased: Some(at),
            ..Self::default()
        }
    }

    pub fn current(&self) -> bool {
        self.erased.is_none() && self.retired.is_none()
    }

    fn bytes(&self) -> Result<Vec<u8>, Error> {
        let mut bytes = serde_json::to_vec(self).map_err(|_| Error::Storage)?;
        bytes.push(b'\n');
        Ok(bytes)
    }

    fn parse(bytes: &[u8]) -> Option<Self> {
        let file: Self = serde_json::from_slice(bytes).ok()?;
        let says = file.erased.is_some() || !file.text.trim().is_empty();
        (says && !file.id.trim().is_empty() && !file.id.contains('/')).then_some(file)
    }
}

pub struct Folder {
    path: PathBuf,
    pub version: String,
    pub files: BTreeMap<String, File>,
    /// The names of the files whose memory is not called like its file.
    names: BTreeMap<String, String>,
    /// The memory each second version was made from.
    pub copies: BTreeMap<String, String>,
    /// The ID a file that cannot be read stands for, and its name.
    pub unreadable: BTreeMap<String, String>,
    /// What other computers wrote about a memory that was erased.
    leftovers: Vec<(String, String)>,
    /// The files that still linked to it, without these links.
    unlinked: Vec<(String, File)>,
}

/// The file name of an ID, without the extension. Upper case is written out
/// because some file systems do not tell it apart.
pub fn encode(id: &str) -> String {
    let mut name = String::new();
    for (i, b) in id.bytes().enumerate() {
        match b {
            b'.' if i == 0 => name.push_str("%2e"),
            b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-' => name.push(b.into()),
            _ => name.push_str(&format!("%{b:02x}")),
        }
    }
    name
}

/// The ID a file name stands for. A name nobody encoded stands for itself.
fn decode(name: &str) -> String {
    let mut bytes = vec![];
    let mut rest = name.as_bytes();
    while let Some((&first, tail)) = rest.split_first() {
        let hex = tail
            .get(..2)
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match hex {
            Some(byte) if first == b'%' => {
                bytes.push(byte);
                rest = &tail[2..];
            }
            _ => {
                bytes.push(first);
                rest = tail;
            }
        }
    }
    String::from_utf8(bytes)
        .ok()
        .filter(|id| !id.contains('/'))
        .unwrap_or_else(|| name.into())
}

/// The memory files of a folder by name, without the extension. `None` stands
/// for one that cannot be opened.
fn list(path: &Path) -> std::io::Result<BTreeMap<String, Option<Vec<u8>>>> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        // iCloud puts `.name.icloud` in the place of a file it took away.
        let away = name
            .strip_prefix('.')
            .and_then(|name| name.strip_suffix(".json.icloud"));
        if let Some(name) = away {
            found.entry(name.to_owned()).or_insert(None);
        } else if let Some(name) = name.strip_suffix(".json")
            && !name.starts_with('.')
        {
            let bytes = entry
                .file_type()
                .ok()
                .filter(|kind| kind.is_file())
                .and_then(|_| fs::read(entry.path()).ok());
            found.insert(name.to_owned(), bytes);
        }
    }
    Ok(found)
}

impl Folder {
    pub fn read(path: &Path) -> Result<Self, Error> {
        let found = list(path)?;
        let mut folder = Self {
            path: path.into(),
            version: String::new(),
            files: BTreeMap::new(),
            names: BTreeMap::new(),
            copies: BTreeMap::new(),
            unreadable: BTreeMap::new(),
            leftovers: vec![],
            unlinked: vec![],
        };
        let mut parsed = vec![];
        let mut said = BTreeSet::new();
        for (name, bytes) in found {
            let content = fingerprint(bytes.as_deref().unwrap_or_default());
            said.insert((name.clone(), content));
            match bytes.as_deref().and_then(File::parse) {
                Some(file) => parsed.push((name, file)),
                None => {
                    folder.unreadable.insert(decode(&name), name);
                }
            }
        }
        // An erasure wins over every version another computer still had.
        let erased: BTreeMap<String, String> = parsed
            .iter()
            .filter_map(|(_, file)| Some((file.id.clone(), file.erased.clone()?)))
            .collect();
        for id in erased.keys() {
            if let Some(name) = folder.unreadable.remove(id) {
                said.retain(|(other, _)| *other != name);
                folder.leftovers.push((name, id.clone()));
            }
        }
        let erased_links: BTreeSet<(String, String)> = parsed
            .iter()
            .flat_map(|(_, file)| {
                let links = file.erased_links.iter();
                links.map(|link| (file.id.clone(), link.clone()))
            })
            .collect();
        let mut others = vec![];
        for (name, mut file) in parsed {
            let fits = encode(&file.id) == name;
            // A merge may have moved a link before it was erased, so a version
            // from elsewhere is held against every erased one. What a link
            // says is about both of its ends.
            let links = file.links.len();
            file.links.retain(|link| {
                !erased.contains_key(&link.to)
                    && !erased_links
                        .iter()
                        .any(|(of, id)| *id == link.id && (*of == file.id || !fits))
            });
            if file.links.len() < links && !erased.contains_key(&file.id) {
                said.retain(|(other, _)| *other != name);
                said.insert((name.clone(), fingerprint(&file.bytes()?)));
                folder.unlinked.push((name.clone(), file.clone()));
            }
            if let Some(at) = erased.get(&file.id) {
                // What is left of an erased memory says nothing, so clearing
                // it away does not make what was read before outdated.
                said.retain(|(other, _)| *other != name);
                said.insert((encode(&file.id), String::new()));
                if !fits || file.erased.is_none() {
                    folder.leftovers.push((name, file.id.clone()));
                }
                let mark = File::erased(&file.id, at.clone());
                folder.files.insert(file.id, mark);
            } else if fits {
                folder.files.insert(file.id.clone(), file);
            } else {
                others.push((name, file));
            }
        }
        for (name, mut file) in others {
            let original = file.id.clone();
            let taken =
                |id: &str| folder.files.contains_key(id) || folder.unreadable.contains_key(id);
            if taken(&original) {
                file.id = decode(&name);
                while taken(&file.id) {
                    file.id.push('+');
                }
                folder.copies.insert(file.id.clone(), original);
            }
            folder.names.insert(file.id.clone(), name);
            folder.files.insert(file.id.clone(), file);
        }
        folder.tell_links_apart();
        let all: String = said
            .iter()
            .map(|(name, content)| format!("{name}/{content}\n"))
            .collect();
        folder.version = fingerprint(all.as_bytes())[..16].into();
        Ok(folder)
    }

    /// Two computers can give the same ID to two links, and a second version of
    /// a memory repeats the links of the first.
    fn tell_links_apart(&mut self) {
        let mut taken: BTreeSet<String> = self.files.keys().cloned().collect();
        let copies = &self.copies;
        let mut order: Vec<_> = self.files.iter_mut().collect();
        order.sort_by_key(|(id, _)| copies.contains_key(*id));
        for (id, file) in order {
            for link in &mut file.links {
                while !taken.insert(link.id.clone()) {
                    link.id = format!("{id}:{}", link.id);
                }
            }
        }
    }

    /// Whether the place of a memory is not held by the file of another one.
    pub fn free(&self, id: &str) -> Result<(), Error> {
        let name = encode(id);
        match self.names.iter().any(|(by, at)| by != id && *at == name) {
            true => Err(Error::ReusedId),
            false => Ok(()),
        }
    }

    /// Put a file there, whole or not at all.
    fn put(&self, name: &str, file: &File) -> Result<(), Error> {
        let mut temporary = tempfile::Builder::new()
            .prefix(".")
            .suffix(".tmp")
            .tempfile_in(&self.path)?;
        temporary.write_all(&file.bytes()?)?;
        temporary.as_file().sync_all()?;
        temporary
            .persist(self.file(name))
            .map_err(|_| Error::Storage)?;
        Ok(())
    }

    /// Give a memory the file that is named like it.
    pub fn write(&mut self, file: File) -> Result<(), Error> {
        self.free(&file.id)?;
        let name = encode(&file.id);
        self.put(&name, &file)?;
        let before = self
            .names
            .remove(&file.id)
            .or_else(|| self.unreadable.remove(&file.id));
        if let Some(before) = before.filter(|before| *before != name) {
            fs::remove_file(self.file(&before))?;
        }
        self.copies.remove(&file.id);
        self.files.insert(file.id.clone(), file);
        Ok(())
    }

    /// Carry out an erasure on what other computers wrote before they knew.
    pub fn finish_erasures(&mut self) -> Result<(), Error> {
        for (name, file) in std::mem::take(&mut self.unlinked) {
            self.put(&name, &file)?;
        }
        for (name, id) in std::mem::take(&mut self.leftovers) {
            let mark = self.files[&id].clone();
            if encode(&id) == name {
                self.write(mark)?;
                continue;
            }
            // The file in its place can be one that cannot be read.
            self.write(mark)?;
            fs::remove_file(self.file(&name))?;
        }
        self.refresh()
    }

    pub fn refresh(&mut self) -> Result<(), Error> {
        *self = Self::read(&self.path)?;
        Ok(())
    }

    fn file(&self, name: &str) -> PathBuf {
        self.path.join(format!("{name}.json"))
    }
}
