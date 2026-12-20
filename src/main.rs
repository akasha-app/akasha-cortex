mod erase;
mod error;
mod explore;
mod inspect;
mod install;
mod mutate;
mod root;
mod search;
mod structure;

use akasha_cortex_graph::{Graph, place};
use akasha_cortex_store::{Access, Store};
use search::Recall;
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    process::ExitCode,
};
type Result<T> = std::result::Result<T, &'static str>;

/// The largest batch of changes, and how much of it is read at once.
pub const MAX_BATCH: usize = 16 * 1024 * 1024;

fn limit(value: Option<usize>) -> Result<usize> {
    match value.unwrap_or(20) {
        n @ 1..=1000 => Ok(n),
        _ => Err("invalid_limit"),
    }
}
fn check_version(g: &Graph, expected: Option<&str>) -> Result<()> {
    if expected.is_some_and(|v| v != g.version) {
        Err("stale_version")
    } else {
        Ok(())
    }
}
fn storage_error(error: akasha_cortex_store::Error) -> &'static str {
    use akasha_cortex_store::Error;
    match error {
        Error::InvalidId => "invalid_id",
        Error::KeyReused => "key_reused",
        Error::Missing => "missing_entry",
        Error::ReusedId => "retired_id",
        Error::Storage => "storage_error",
        Error::Unreadable => "unreadable_memory",
    }
}
/// Say where an item comes from, for who wants to know.
fn mark(id: &str, item: &mut Value) {
    let (reference, _) = place(id);
    if !reference.is_empty() {
        item["record"] = json!(reference);
    }
}
/// Name what the answer may lack.
fn report(store: &Store, answer: &mut Value) {
    let unreadable = store.unreadable();
    if !unreadable.is_empty() {
        answer["unreadable"] = json!(unreadable);
    }
}

fn query(cmd: &str) -> Result<Value> {
    const MAX: u64 = 1 << 20;
    let mut bytes = Vec::new();
    io::stdin()
        .lock()
        .take(MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "input_error")?;
    if bytes.len() as u64 > MAX {
        return Err("input_too_large");
    }
    // Serde also accepts positional arrays for structs. Require named inputs.
    if !bytes.trim_ascii_start().starts_with(b"{") {
        return Err("malformed_request");
    }
    if cmd == "inspect" {
        let q = serde_json::from_slice(&bytes).map_err(|_| "malformed_request")?;
        return inspect::run(&root::open(Access::Read)?, &q, &mut io::stdout().lock());
    }
    if cmd == "erase" {
        return erase::run(serde_json::from_slice(&bytes).map_err(|_| "malformed_request")?);
    }
    let mut queries = vec![];
    let mut stream = serde_json::Deserializer::from_slice(&bytes).into_iter::<Recall>();
    loop {
        let rest = bytes[stream.byte_offset()..].trim_ascii_start();
        if rest.is_empty() {
            break;
        }
        if !rest.starts_with(b"{") {
            return Err("malformed_request");
        }
        queries.push(
            stream
                .next()
                .ok_or("malformed_request")?
                .map_err(|_| "malformed_request")?,
        );
    }
    let store = root::open(Access::Read)?;
    let graph = store.all();
    let mut search = search::Search::new(&store, &graph);
    let mut iter = queries.iter().peekable();
    while let Some(q) = iter.next() {
        let v = search.run(q)?;
        if iter.peek().is_none() {
            return Ok(v);
        }
        writeln!(io::stdout().lock(), "{v}").map_err(|_| "output_error")?;
    }
    Err("malformed_request")
}
fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let cmd = args.next();
    let result: Result<Option<Value>> = match cmd.as_deref().and_then(|s| s.to_str()) {
        Some("install") => install::run(&args.collect::<Vec<_>>()).map(Some),
        Some("explore") => explore::read(args).map(Some),
        Some(_) if args.next().is_some() => Err("invalid_command"),
        Some("mutate") => mutate::run().map(|_| None),
        Some("--version") => {
            println!("akasha-cortex {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some(cmd @ ("recall" | "inspect" | "erase")) => query(cmd).map(Some),
        _ => Err("invalid_command"),
    };
    let (code, response) = match result {
        Ok(None) => return ExitCode::SUCCESS,
        Ok(Some(value)) => (ExitCode::SUCCESS, value),
        Err(code) => (ExitCode::FAILURE, error::response(code)),
    };
    if writeln!(io::stdout().lock(), "{response}").is_err() {
        return ExitCode::FAILURE;
    }
    code
}
