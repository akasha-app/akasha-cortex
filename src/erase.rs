use crate::{Answer, request, root, storage_error};
use akasha_cortex_store::Access;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    ids: Option<BTreeSet<String>>,
    find: Option<String>,
}

pub fn run(request: Request) -> Answer<Value> {
    match request {
        Request {
            ids: Some(ids),
            find: None,
        } => {
            if ids.iter().any(|id| id.contains('/')) {
                return Err("foreign_record".into());
            }
            let mut store = root::open(Access::Write)?;
            // First, since the texts are needed to find their vectors, also when
            // this fails and is tried again.
            let _texts = store.texts(&ids).map_err(storage_error)?;
            #[cfg(feature = "local-search")]
            akasha_cortex_language::forget(&root::cache()?, &_texts)
                .map_err(|_| "storage_error")?;
            store.erase(&ids).map_err(storage_error)?;
            Ok(json!({"version":store.version()}))
        }
        Request {
            ids: None,
            find: Some(text),
        } => {
            let store = root::open(Access::Read)?;
            let items: Vec<Value> = store
                .find(&text)
                .into_iter()
                .map(|(id, current)| json!({"id":id,"current":current}))
                .collect();
            let mut answer = json!({"version":store.version(),"items":items});
            crate::report(&store, &mut answer);
            Ok(answer)
        }
        Request {
            ids: None,
            find: None,
        } => Err(request::neither(request::ERASE, ["ids", "find"])),
        _ => Err(request::conflicting(request::ERASE, ["ids", "find"])),
    }
}
