use crate::{Result, root, storage_error};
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

pub fn fragments(args: Vec<OsString>) -> std::result::Result<(), Value> {
    if args.is_empty() || args.iter().filter(|a| *a == "-").count() > 1 {
        return Err(json!({"error":"invalid_inputs"}));
    }
    for (index, arg) in args.into_iter().enumerate() {
        fragment_one(arg).map_err(|error| json!({"error":error,"input":index+1}))?;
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
            return Err("invalid_request");
        }
        // Keyed documents are self-contained. No read of the live graph is needed.
        let additions = akasha_cortex_mutate::prepare(Graph::default(), batch)?;
        let digest = akasha_cortex_fragment::fingerprint(
            &serde_json::to_vec(&additions.entries).map_err(|_| "invalid_request")?,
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
        let proposed = akasha_cortex_mutate::prepare(graph, batch)?;
        store
            .commit_with_initialization(&proposed, initialize)
            .map_err(storage_error)?;
        Ok(json!({"version":proposed.version+1}))
    }
}

pub fn mutations(args: Vec<OsString>) -> Result<()> {
    let method = match args.as_slice() {
        [] => None,
        [flag, value] if flag == "--connect" => Some(crate::connect::Method::parse(
            value.to_str().ok_or("invalid_request")?,
        )?),
        _ => return Err("invalid_command"),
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
            if method.is_some() || imported {
                let mut db = match store {
                    Some(s) => s,
                    None => Store::open(&root::database()?).map_err(storage_error)?,
                };
                let result = crate::connect::run(
                    &mut db,
                    method.unwrap_or(crate::connect::Method::Lexical),
                )?;
                if method.is_some() || result["created"] != 0 {
                    emit(result.to_string().as_bytes())?;
                }
                return Ok(());
            }
            return if store.is_some() {
                Ok(())
            } else {
                Err("invalid_request")
            };
        }
        let payload = line.strip_suffix(b"\n").unwrap_or(&line);
        if payload.strip_suffix(b"\r").unwrap_or(payload).len() > akasha_cortex_fragment::MAX_BATCH
        {
            return Err("input_too_large");
        }
        if line.trim_ascii().is_empty() {
            continue;
        }
        if !line.trim_ascii_start().starts_with(b"{") {
            return Err("invalid_request");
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
                    return Err("input_too_large");
                }
                serde_json::from_slice(&line).map_err(|_| "invalid_request")?
            }
            _ => return Err("invalid_request"),
        };
        if store.is_none() {
            store = Some(Store::open(&root::database()?).map_err(storage_error)?);
        }
        imported |= batch.key.as_deref().is_some_and(|k| k.starts_with("md:"));
        let receipt = apply(store.as_mut().unwrap(), batch, method.is_some())?;
        emit(receipt.to_string().as_bytes())?;
    }
}
