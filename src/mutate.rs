//! `akasha-cortex mutate`: one batch, or a stream of them, each on its own.
use crate::{MAX_BATCH, Result, root, storage_error};
use akasha_cortex_graph::fingerprint;
use akasha_cortex_mutate::{Batch, prepare};
use akasha_cortex_store::{Access, Store};
use serde_json::{Value, json};
use std::io::{self, BufRead, Read, Write};

fn parse(line: &[u8]) -> serde_json::Result<(Batch, String)> {
    let batch = serde_json::from_slice(line)?;
    let request: Value = serde_json::from_slice(line)?;
    let digest = fingerprint(request["changes"].to_string().as_bytes());
    Ok((batch, digest))
}

fn apply(store: &mut Store, mut batch: Batch, digest: &str) -> Result<Value> {
    let Some(key) = batch.key.take() else {
        let next = prepare(store.all(), batch)?;
        store.commit(&next, None).map_err(storage_error)?;
        return Ok(json!({"version":store.version()}));
    };
    // Only what describes itself whole can be told from what it changed since.
    if key.trim().is_empty() || batch.base.is_some() || !batch.stands_alone() {
        return Err("malformed_request");
    }
    let begun = store.begun(&key, digest).map_err(storage_error)?;
    if begun {
        batch.keep_unknown(|id| store.knows(id));
    }
    let applied = !batch.changes.is_empty();
    if applied {
        let next = prepare(store.all(), batch)?;
        store
            .commit(&next, Some((&key, digest)))
            .map_err(storage_error)?;
    }
    Ok(json!({"version":store.version(),"applied":applied,"key":key}))
}

pub fn run() -> Result<()> {
    let mut input = io::stdin().lock();
    let mut store = None;
    let mut line = Vec::new();
    loop {
        line.clear();
        let cap = MAX_BATCH as u64;
        if input
            .by_ref()
            .take(cap + 2)
            .read_until(b'\n', &mut line)
            .map_err(|_| "input_error")?
            == 0
        {
            return store.map(|_| ()).ok_or("malformed_request");
        }
        let payload = line.strip_suffix(b"\n").unwrap_or(&line);
        if payload.strip_suffix(b"\r").unwrap_or(payload).len() > MAX_BATCH {
            return Err("input_too_large");
        }
        if line.trim_ascii().is_empty() {
            continue;
        }
        if !line.trim_ascii_start().starts_with(b"{") {
            return Err("malformed_request");
        }
        let (batch, digest) = match parse(&line) {
            Ok(parsed) => parsed,
            // Preserve a single multi-line JSON request. JSONL uses complete lines.
            Err(e) if e.is_eof() && store.is_none() => {
                input
                    .by_ref()
                    .take((cap + 2).saturating_sub(line.len() as u64))
                    .read_to_end(&mut line)
                    .map_err(|_| "input_error")?;
                if line.len() > MAX_BATCH + 1 {
                    return Err("input_too_large");
                }
                parse(&line).map_err(|_| "malformed_request")?
            }
            Err(_) => return Err("malformed_request"),
        };
        if store.is_none() {
            store = Some(root::open(Access::Write)?);
        }
        let receipt = apply(store.as_mut().unwrap(), batch, &digest)?;
        let mut out = io::stdout().lock();
        writeln!(out, "{receipt}")
            .and_then(|_| out.flush())
            .map_err(|_| "output_error")?;
    }
}
