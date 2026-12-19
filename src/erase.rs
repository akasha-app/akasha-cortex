use crate::{Result, records, root, storage_error};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    ids: Option<BTreeSet<String>>,
    find: Option<String>,
    record: Option<String>,
}

pub fn run(request: Request) -> Result<Value> {
    records::refuse_foreign(
        request.record.as_deref(),
        request.ids.iter().flatten().map(String::as_str),
    )?;
    match request {
        Request {
            ids: Some(ids),
            find: None,
            ..
        } if !ids.is_empty() => {
            let (mut store, _) = root::open()?;
            store.erase(&ids).map_err(storage_error)?;
            root::scrub(&mut store, &root::directory()?)?;
            store.publish().map_err(storage_error)?;
            Ok(json!({
                "version": store.version().map_err(storage_error)?,
                "shared_files_left": store.shared_files_left(&ids).map_err(storage_error)?,
            }))
        }
        Request {
            ids: None,
            find: Some(text),
            ..
        } if !text.trim().is_empty() => {
            let (store, _) = root::open()?;
            let items: Vec<Value> = store
                .find(&text)
                .map_err(storage_error)?
                .into_iter()
                .map(|(id, current)| json!({"id":id,"current":current}))
                .collect();
            Ok(json!({
                "version": store.version().map_err(storage_error)?,
                "items": items,
            }))
        }
        _ => Err("malformed_request"),
    }
}
