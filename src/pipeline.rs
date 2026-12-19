use crate::{Result, connect::Method, error::Failure, records, root, storage_error};
use akasha_cortex_graph::Graph;
use akasha_cortex_store::Store;
use serde_json::{Value, json};
use std::{
    ffi::OsString,
    fs,
    io::{self, BufRead, Read, Write},
    path::Path,
};

fn emit(bytes: &[u8]) -> Result<()> {
    let mut out = io::stdout().lock();
    out.write_all(bytes)
        .and_then(|_| out.write_all(b"\n"))
        .and_then(|_| out.flush())
        .map_err(|_| "output_error")
}

fn document(reader: impl Read) -> Result<String> {
    let mut text = String::new();
    reader
        .take(akasha_cortex_fragment::MAX_BATCH as u64 + 1)
        .read_to_string(&mut text)
        .map_err(|_| "input_error")?;
    if text.len() > akasha_cortex_fragment::MAX_BATCH {
        return Err("input_too_large");
    }
    Ok(text)
}

pub fn fragments(args: Vec<OsString>) -> std::result::Result<(), Failure> {
    if args.is_empty() || args.iter().filter(|a| *a == "-").count() > 1 {
        return Err("invalid_inputs".into());
    }
    for (index, arg) in args.into_iter().enumerate() {
        fragment_one(arg).map_err(|code| Failure::at_input(code, index + 1))?;
    }
    Ok(())
}

fn fragment_one(arg: OsString) -> Result<()> {
    let (source, text) = if arg == "-" {
        let text = document(io::stdin().lock())?;
        (
            format!(
                "stdin:{}",
                akasha_cortex_fragment::fingerprint(text.as_bytes())
            ),
            text,
        )
    } else {
        let path = Path::new(&arg).canonicalize().map_err(|_| "input_error")?;
        if !path.is_file() {
            return Err("input_error");
        }
        let file = fs::File::open(&path).map_err(|_| "input_error")?;
        (
            format!("file:{}", path.to_str().ok_or("invalid_path")?),
            document(file)?,
        )
    };
    let batch = akasha_cortex_fragment::fragment(&source, &text)?;
    let bytes = serde_json::to_vec(&batch).map_err(|_| "output_error")?;
    if bytes.len() > akasha_cortex_fragment::MAX_BATCH {
        return Err("batch_too_large");
    }
    emit(&bytes)
}

fn apply(
    store: &mut Store,
    mut batch: akasha_cortex_mutate::Batch,
    initialize: bool,
) -> Result<Value> {
    if let Some(key) = batch.key.take() {
        let expected = batch.base.take();
        if key.trim().is_empty() || (expected.is_some() && !key.starts_with("md:")) {
            return Err("malformed_request");
        }
        // Keyed documents are self-contained. No read of the live graph is needed.
        let additions = akasha_cortex_mutate::prepare(Graph::default(), batch)?;
        let digest = akasha_cortex_fragment::fingerprint(
            &serde_json::to_vec(&additions.entries).map_err(|_| "malformed_request")?,
        );
        let (version, applied) = if key.starts_with("md:") {
            store.reconcile(&key, &digest, &additions, expected)
        } else {
            store.append_with_initialization(&key, &digest, &additions, initialize)
        }
        .map_err(storage_error)?;
        Ok(json!({"version":version,"applied":applied,"key":key}))
    } else {
        let graph = store.load().map_err(storage_error)?;
        let merges = batch.merges();
        let proposed = akasha_cortex_mutate::prepare(graph, batch)?;
        store
            .commit_with_initialization(&proposed, initialize, &merges)
            .map_err(storage_error)?;
        Ok(json!({"version":proposed.version+1}))
    }
}

fn connect(store: Option<Store>, method: Option<Method>, imported: bool) -> Result<()> {
    if method.is_none() && !imported {
        return match store {
            Some(mut store) => store.publish().map_err(storage_error),
            None => Ok(()),
        };
    }
    let mut db = match store {
        Some(s) => s,
        None => root::open()?.0,
    };
    let result = crate::connect::run(&mut db, method.unwrap_or(Method::Lexical))?;
    db.publish().map_err(storage_error)?;
    if method.is_some() || result["created"] != 0 {
        emit(result.to_string().as_bytes())?;
    }
    Ok(())
}

/// An agent that copies an item of another record into a change copies its
/// `record` too. Tell it why that fails rather than that the form is wrong.
fn refuse_marked(line: &[u8]) -> Result<()> {
    let request: Value = serde_json::from_slice(line).unwrap_or_default();
    for change in request["changes"].as_array().into_iter().flatten() {
        records::refuse_foreign(change["record"].as_str(), [])?;
    }
    Ok(())
}

pub fn mutations(args: Vec<OsString>) -> std::result::Result<(), Failure> {
    let method = match args.as_slice() {
        [] => None,
        [flag, value] if flag == "--connect" => {
            Some(Method::parse(value.to_str().ok_or("malformed_request")?)?)
        }
        _ => return Err("invalid_command".into()),
    };
    let mut imported = false;
    let mut input = io::stdin().lock();
    let mut store = None;
    let mut line = Vec::new();
    loop {
        line.clear();
        let cap = akasha_cortex_fragment::MAX_BATCH as u64;
        if input
            .by_ref()
            .take(cap + 2)
            .read_until(b'\n', &mut line)
            .map_err(|_| "input_error")?
            == 0
        {
            if store.is_none() && method.is_none() {
                return Err("malformed_request".into());
            }
            return Ok(connect(store, method, imported)?);
        }
        let payload = line.strip_suffix(b"\n").unwrap_or(&line);
        if payload.strip_suffix(b"\r").unwrap_or(payload).len() > akasha_cortex_fragment::MAX_BATCH
        {
            return Err("input_too_large".into());
        }
        if line.trim_ascii().is_empty() {
            continue;
        }
        if !line.trim_ascii_start().starts_with(b"{") {
            return Err("malformed_request".into());
        }
        let batch = match serde_json::from_slice::<akasha_cortex_mutate::Batch>(&line) {
            Ok(batch) => batch,
            // Preserve a single multi-line JSON request. JSONL uses complete lines.
            Err(e) if e.is_eof() && store.is_none() => {
                input
                    .by_ref()
                    .take((cap + 2).saturating_sub(line.len() as u64))
                    .read_to_end(&mut line)
                    .map_err(|_| "input_error")?;
                if line.len() > akasha_cortex_fragment::MAX_BATCH + 1 {
                    return Err("input_too_large".into());
                }
                serde_json::from_slice(&line).map_err(|_| "malformed_request")?
            }
            _ => {
                let Some(failure) = Failure::from_answer(&line) else {
                    refuse_marked(&line)?;
                    return Err("malformed_request".into());
                };
                // The stream ends here as it would at end of input, so what was
                // committed before it is still connected. An error here does not
                // replace the failure: pending origins can be resumed, while the
                // position of the failed document would be lost.
                let _ = connect(store, method, imported);
                return Err(failure);
            }
        };
        records::refuse_foreign(batch.record.as_deref(), batch.ids())?;
        if store.is_none() {
            store = Some(root::open()?.0);
        }
        imported |= batch.key.as_deref().is_some_and(|k| k.starts_with("md:"));
        let receipt = apply(store.as_mut().unwrap(), batch, method.is_some())?;
        emit(receipt.to_string().as_bytes())?;
    }
}
