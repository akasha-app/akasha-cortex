//! Where Cortex keeps what it holds, and what the person says about it in
//! `config.toml`.
use crate::{Result, storage_error};
use akasha_cortex_store::{Access, Store};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    env, fs, io,
    path::{Component, Path, PathBuf},
};

const INVALID: &str = "invalid_configuration";

pub fn open(access: Access) -> Result<Store> {
    let dir = directory()?;
    let cache = cache()?;
    let own = dir.join("data");
    let places = read(
        &dir.join("config.toml"),
        &akasha()?,
        &own,
        home().as_deref(),
    )?;
    // One that is not used may be closed to this process.
    if real(&places.data)? == real(&own)? {
        private(&dir, "data")?;
    }
    Store::open(&places.data, &cache, &places.references, access).map_err(storage_error)
}

/// What can be made again, such as the vectors of a local model.
pub fn cache() -> Result<PathBuf> {
    private(&directory()?, "cache")
}

/// What was recalled on this computer.
pub fn usage() -> Result<PathBuf> {
    Ok(directory()?.join("usage.jsonl"))
}

/// Whether the person lets Cortex record it.
pub fn records_usage() -> Result<bool> {
    let config = config(&directory()?.join("config.toml"))?;
    Ok(config.usage.unwrap_or(true))
}

/// `AKASHA_DIR`, the one directory of everything.
fn akasha() -> Result<PathBuf> {
    let root = match env::var_os("AKASHA_DIR") {
        Some(path) => PathBuf::from(path),
        None => env::home_dir().ok_or(INVALID)?.join(".local/share/akasha"),
    };
    root.is_absolute().then_some(root).ok_or(INVALID)
}

/// An agent can run with an empty home directory. The program that started it
/// then says where that of the person is.
fn home() -> Option<PathBuf> {
    match env::var_os("AKASHA_HOME") {
        Some(home) => Some(PathBuf::from(home)).filter(|home| home.is_absolute()),
        None => env::home_dir(),
    }
}

fn directory() -> Result<PathBuf> {
    let dir = private(&akasha()?, "cortex")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut mode = dir.metadata().map_err(|_| "storage_error")?.permissions();
        if mode.mode() & 0o077 != 0 {
            // The person makes the folder themselves to put settings into it.
            mode.set_mode(0o700);
            fs::set_permissions(&dir, mode).map_err(|_| "insecure_directory")?;
        }
    }
    Ok(dir)
}

fn private(parent: &Path, name: &str) -> Result<PathBuf> {
    let dir = parent.join(name);
    if dir.is_symlink() {
        return Err(INVALID);
    }
    create_private(&dir).map_err(|_| "storage_error")?;
    Ok(dir)
}

fn create_private(dir: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)
}

#[derive(Debug, PartialEq)]
struct Places {
    data: PathBuf,
    references: BTreeMap<String, PathBuf>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Config {
    data: Option<String>,
    usage: Option<bool>,
    references: BTreeMap<String, String>,
}

fn config(file: &Path) -> Result<Config> {
    match fs::read_to_string(file) {
        Ok(text) => toml::from_str(&text).map_err(|_| INVALID),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Config::default()),
        Err(_) => Err(INVALID),
    }
}

/// A mistake never falls back to something else, which would look as if the
/// memories were gone. What is wrong is not quoted: it is the person's text.
fn read(file: &Path, akasha: &Path, own: &Path, home: Option<&Path>) -> Result<Places> {
    let config = config(file)?;
    let expand = |path: &str| match path.strip_prefix("~/") {
        Some(rest) => Ok(home.ok_or(INVALID)?.join(rest)),
        None => Some(PathBuf::from(path))
            .filter(|path| path.is_absolute())
            .ok_or(INVALID),
    };
    let named = config.data.as_deref().map(expand).transpose()?;
    let mut references = BTreeMap::new();
    for (name, path) in &config.references {
        let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
        if name.is_empty() || name == "data" || !name.bytes().all(plain) {
            return Err(INVALID);
        }
        references.insert(name.clone(), expand(path)?);
    }
    let own_data = real(own)?;
    let mut apart = vec![real(akasha)?];
    let elsewhere = named
        .as_ref()
        .filter(|data| real(data) != Ok(own_data.clone()));
    if elsewhere.is_some_and(|data| !data.is_dir()) {
        return Err(INVALID);
    }
    for path in elsewhere.into_iter().chain(references.values()) {
        let path = real(path)?;
        if apart
            .iter()
            .any(|other| path.starts_with(other) || other.starts_with(&path))
        {
            return Err(INVALID);
        }
        apart.push(path);
    }
    Ok(Places {
        data: named.unwrap_or_else(|| own.into()),
        references,
    })
}

/// The path with every link followed, also when its end does not exist.
fn real(path: &Path) -> Result<PathBuf> {
    let mut rest = vec![];
    for ancestor in path.ancestors() {
        if let Ok(mut found) = ancestor.canonicalize() {
            found.extend(rest.iter().rev());
            return Ok(found);
        }
        match ancestor.components().next_back() {
            Some(Component::Normal(name)) => rest.push(name.to_owned()),
            _ => return Err(INVALID),
        }
    }
    Err(INVALID)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same file is in the specification of Akasha.
    #[cfg(unix)]
    #[test]
    fn settings_are_read_as_the_specification_shows() {
        #[derive(Deserialize)]
        struct Examples {
            right: Vec<Example>,
            wrong: Vec<Example>,
        }
        #[derive(Deserialize)]
        struct Example {
            why: String,
            file: String,
            data: Option<String>,
            #[serde(default)]
            references: BTreeMap<String, PathBuf>,
        }
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path().canonicalize().unwrap();
        let akasha = dir.join("akasha");
        let own = akasha.join("cortex/data");
        for path in ["akasha/cortex/data", "me/notes", "shared/one", "shared/two"] {
            fs::create_dir_all(dir.join(path)).unwrap();
        }
        std::os::unix::fs::symlink(dir.join("shared"), dir.join("link")).unwrap();
        let text = include_str!("../tests/config-examples.toml")
            .replace("DIR", dir.to_str().unwrap())
            .replace("COMPONENT", "cortex")
            .replace(&format!("AKASHA_{}", dir.to_str().unwrap()), "AKASHA_DIR");
        let examples: Examples = toml::from_str(&text).unwrap();
        let file = akasha.join("cortex/config.toml");
        let settle = |example: &Example| {
            fs::write(&file, &example.file).unwrap();
            read(&file, &akasha, &own, Some(&dir.join("me")))
        };
        assert!(!examples.right.is_empty() && !examples.wrong.is_empty());
        for example in examples.right {
            let expected = Places {
                data: example.data.clone().unwrap().into(),
                references: example.references.clone(),
            };
            assert_eq!(settle(&example), Ok(expected), "{}", example.why);
        }
        for example in examples.wrong {
            assert_eq!(settle(&example), Err(INVALID), "{}", example.why);
        }
    }
}
