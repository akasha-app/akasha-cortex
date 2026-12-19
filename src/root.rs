use crate::{
    Result,
    records::{Records, Settings, meets_copies},
    storage_error,
};
use akasha_cortex_store::Store;
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

/// Open the store together with what other computers shared since last time,
/// and the records of other secretaries.
pub fn open() -> Result<(Store, Records)> {
    let mut store = Store::open(&database()?).map_err(storage_error)?;
    let settings = Settings::read()?;
    // The exchange writes to the own shared folder, so look at it before.
    let shared = store.shared_directory().map_err(storage_error)?;
    if let Some(shared) = &shared
        && (meets_copies(Path::new(shared))? || settings.as_ref().is_some_and(|s| s.holds(shared)))
    {
        return Err("invalid_configuration");
    }
    store.exchange().map_err(storage_error)?;
    finish_erasures(&mut store, &directory()?);
    Ok((store, Records::take_in(settings)?))
}

/// Clean up after an erasure that arrived from another computer. When another
/// command is using the files, the next one cleans them.
pub fn finish_erasures(store: &mut Store, directory: &Path) {
    let _ = scrub(store, directory);
}

pub fn scrub(store: &mut Store, directory: &Path) -> Result<()> {
    store
        .scrub(&directory.join("embeddings.sqlite3"))
        .map_err(storage_error)
}

pub fn create_private(dir: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)
}

pub fn data_root() -> Result<PathBuf> {
    let root = match env::var_os("AKASHA_DATA") {
        Some(path) => PathBuf::from(path),
        None => env::home_dir()
            .ok_or("invalid_configuration")?
            .join(".local/share/akasha"),
    };
    if !root.is_absolute() || root.is_symlink() {
        return Err("invalid_configuration");
    }
    Ok(root)
}

/// Where Cortex keeps everything of its own.
pub fn directory() -> Result<PathBuf> {
    Ok(data_root()?.join("cortex"))
}

pub fn database() -> Result<PathBuf> {
    let dir = directory()?;
    if dir.is_symlink() {
        return Err("invalid_configuration");
    }
    create_private(&dir).map_err(|_| "storage_error")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if dir
            .metadata()
            .map_err(|_| "storage_error")?
            .permissions()
            .mode()
            & 0o077
            != 0
        {
            return Err("insecure_directory");
        }
    }
    let db = dir.join("graph.sqlite3");
    if db.is_symlink() || (db.exists() && !db.is_file()) {
        return Err("invalid_configuration");
    }
    Ok(db)
}
