use crate::{Result, storage_error};
use akasha_cortex_store::Store;
use std::{env, fs, path::PathBuf};

/// Open the store together with what other computers shared since last time.
pub fn open() -> Result<Store> {
    let mut store = Store::open(&database()?).map_err(storage_error)?;
    store.exchange().map_err(storage_error)?;
    finish_erasures(&mut store);
    Ok(store)
}

/// Clean up after an erasure that arrived from another computer. When another
/// command is using the files, the next one cleans them.
pub fn finish_erasures(store: &mut Store) {
    let _ = scrub(store);
}

pub fn scrub(store: &mut Store) -> Result<()> {
    store
        .scrub(&database()?.with_file_name("embeddings.sqlite3"))
        .map_err(storage_error)
}

pub fn database() -> Result<PathBuf> {
    let root = match env::var_os("AKASHA_DATA") {
        Some(path) => PathBuf::from(path),
        None => env::home_dir()
            .ok_or("invalid_configuration")?
            .join(".local/share/akasha"),
    };
    if !root.is_absolute() || root.is_symlink() {
        return Err("invalid_configuration");
    }
    let dir = root.join("cortex");
    if dir.is_symlink() {
        return Err("invalid_configuration");
    }
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&dir).map_err(|_| "storage_error")?;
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
