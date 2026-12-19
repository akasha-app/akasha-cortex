use crate::{
    Result,
    records::{Settings, meets_copies},
    root, storage_error,
};
use akasha_cortex_store::Store;
use serde_json::{Value, json};
use std::{ffi::OsString, path::Path};

/// The folder is kept in the store and not in the environment, so a trial
/// with a data root of its own never writes to the folder of the real one.
pub fn run(args: &[OsString]) -> Result<Value> {
    let mut store = Store::open(&root::database()?).map_err(storage_error)?;
    match args {
        [] => {}
        [flag] if flag == "--stop" => store.set_shared_directory(None).map_err(storage_error)?,
        [dir] => {
            let dir = dir.to_str().ok_or("invalid_shared_directory")?;
            if !Path::new(dir).is_absolute() || meets_copies(Path::new(dir))? {
                return Err("invalid_shared_directory");
            }
            if Settings::read()?.is_some_and(|settings| settings.holds(dir)) {
                return Err("foreign_record");
            }
            store
                .set_shared_directory(Some(dir))
                .map_err(storage_error)?;
            store.exchange().map_err(storage_error)?;
        }
        _ => return Err("invalid_command"),
    }
    root::finish_erasures(&mut store, &root::directory()?);
    let directory = store.shared_directory().map_err(storage_error)?;
    let version = store.version().map_err(storage_error)?;
    Ok(json!({"directory":directory,"version":version}))
}
