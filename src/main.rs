mod erase;
mod error;
mod explore;
mod help;
mod hook;
mod inspect;
mod install;
mod mutate;
mod request;
mod root;
mod search;
mod structure;
mod usage;

use akasha_cortex_graph::{Graph, place};
use akasha_cortex_store::{Access, Store};
use error::Failure;
use search::Recall;
use serde::de::{DeserializeOwned, IgnoredAny};
use serde_json::{Map, Value, json};
use std::{
    ffi::OsStr,
    io::{self, Read, Write},
    process::ExitCode,
};
type Result<T> = std::result::Result<T, &'static str>;
/// What a command answers to the outside, where a failure can carry details.
type Answer<T> = std::result::Result<T, Failure>;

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

const NO_OBJECT: &str = "the input is not a JSON object";

/// Read a request once it is known to hold only what the command accepts.
fn read<T: DeserializeOwned>(keys: &[request::Key], bytes: &[u8]) -> Answer<T> {
    let object: Map<String, Value> =
        serde_json::from_slice(bytes).map_err(|_| request::malformed(NO_OBJECT, keys))?;
    request::check(keys, &object)?;
    serde_json::from_slice(bytes)
        .map_err(|_| request::malformed("the request does not have the expected form", keys))
}

fn query(cmd: &str) -> Answer<Value> {
    const MAX: u64 = 1 << 20;
    let mut bytes = Vec::new();
    io::stdin()
        .lock()
        .take(MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "input_error")?;
    if bytes.len() as u64 > MAX {
        return Err("input_too_large".into());
    }
    if cmd == "inspect" {
        let q: Map<_, _> = serde_json::from_slice(&bytes)
            .map_err(|_| request::malformed(NO_OBJECT, request::INSPECT))?;
        let q = Value::Object(q);
        return inspect::run(&root::open(Access::Read)?, &q, &mut io::stdout().lock());
    }
    if cmd == "hook" {
        return hook::run(&bytes);
    }
    if cmd == "erase" {
        return erase::run(read(request::ERASE, &bytes)?);
    }
    let mut queries: Vec<Recall> = vec![];
    let mut stream = serde_json::Deserializer::from_slice(&bytes).into_iter::<IgnoredAny>();
    loop {
        let start = stream.byte_offset();
        match stream.next() {
            None => break,
            Some(Err(_)) => return Err(request::malformed(NO_OBJECT, request::RECALL)),
            Some(Ok(_)) => {}
        }
        queries.push(read(request::RECALL, &bytes[start..stream.byte_offset()])?);
    }
    let store = root::open(Access::Read)?;
    let graph = store.all();
    let log = usage::Log::open()?;
    let mut search = search::Search::new(&store, &graph);
    let mut iter = queries.iter().peekable();
    while let Some(q) = iter.next() {
        let v = search.run(q, &log)?;
        if iter.peek().is_none() {
            return Ok(v);
        }
        writeln!(io::stdout().lock(), "{v}").map_err(|_| "output_error")?;
    }
    Err(request::malformed(NO_OBJECT, request::RECALL))
}
fn asks_for_help(arg: &OsStr) -> bool {
    arg == "--help" || arg == "-h"
}
fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let help = match args.as_slice() {
        [flag] if asks_for_help(flag) => Some(help::overview()),
        [cmd, flag] if asks_for_help(flag) => cmd.to_str().and_then(help::page),
        _ => None,
    };
    if let Some(help) = help {
        return match write!(io::stdout().lock(), "{help}") {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }
    let mut args = args.into_iter();
    let cmd = args.next();
    let result: Answer<Option<Value>> = match cmd.as_deref().and_then(|s| s.to_str()) {
        Some("install") => install::run(&args.collect::<Vec<_>>()).map(Some),
        Some("explore") => explore::read(args).map(Some),
        Some(_) if args.next().is_some() => Err("invalid_command".into()),
        Some("mutate") => mutate::run().map(|_| None),
        Some("--version") => {
            println!("akasha-cortex {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some(cmd @ ("recall" | "inspect" | "erase" | "hook")) => query(cmd).map(Some),
        _ => Err("invalid_command".into()),
    };
    let (code, response) = match result {
        Ok(None) => return ExitCode::SUCCESS,
        Ok(Some(value)) => (ExitCode::SUCCESS, value),
        Err(failure) => (ExitCode::FAILURE, failure.response()),
    };
    if writeln!(io::stdout().lock(), "{response}").is_err() {
        return ExitCode::FAILURE;
    }
    code
}
