use crate::{Answer, request, root, storage_error, usage};
use akasha_cortex_store::Access;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    ids: Option<BTreeSet<String>>,
    find: Option<String>,
    #[serde(default)]
    usage: bool,
}

pub fn run(request: Request) -> Answer<Value> {
    match request {
        Request {
            ids: Some(ids),
            find: None,
            usage: false,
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
            // All of it: a query can hold a part of the text or say it in other
            // words, and nothing leads from there to the memory.
            usage::erase()?;
            store.erase(&ids).map_err(storage_error)?;
            Ok(json!({"version":store.version()}))
        }
        Request {
            ids: None,
            find: Some(text),
            usage: false,
        } => {
            let store = root::open(Access::Read)?;
            let items: Vec<Value> = store
                .find(&text)
                .into_iter()
                .map(|(id, current)| json!({"id":id,"current":current}))
                .collect();
            let used = usage::find(&text)?;
            let mut answer = json!({"version":store.version(),"items":items,"usage":used});
            crate::report(&store, &mut answer);
            Ok(answer)
        }
        Request {
            ids: None,
            find: None,
            usage: true,
        } => {
            let store = root::open(Access::Write)?;
            usage::erase()?;
            Ok(json!({"version":store.version()}))
        }
        Request {
            ids: None,
            find: None,
            usage: false,
        } => Err(request::neither(request::ERASE, ["ids", "find", "usage"])),
        Request { ids, find, usage } => {
            let given = [
                ("ids", ids.is_some()),
                ("find", find.is_some()),
                ("usage", usage),
            ];
            let given = given.iter().filter(|(_, given)| *given);
            let names: Vec<_> = given.map(|(name, _)| name).collect();
            Err(request::conflicting(request::ERASE, names))
        }
    }
}
