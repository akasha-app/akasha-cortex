mod inspect;
mod root;

use graph::Graph;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    process::ExitCode,
};
use store::Store;
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recall {
    cue: Option<String>,
    from: Option<String>,
    version: Option<i64>,
    #[serde(default)]
    exclude: Vec<String>,
    limit: Option<usize>,
}

fn limit(value: Option<usize>) -> Result<usize> {
    match value.unwrap_or(20) {
        n @ 1..=1000 => Ok(n),
        _ => Err("invalid_limit"),
    }
}
fn check_version(g: &Graph, expected: Option<i64>) -> Result<()> {
    if expected.is_some_and(|v| v != g.version) {
        Err("stale_version")
    } else {
        Ok(())
    }
}
fn storage_error(error: store::Error) -> &'static str {
    match error {
        store::Error::Storage => "storage_error",
        store::Error::Stale => "stale_version",
        store::Error::ReusedId => "retired_id",
        store::Error::SourceChanged => "source_changed",
    }
}

enum Request {
    Recall(Recall),
    Inspect(inspect::Query),
    Mutate(mutate::Batch),
}
fn request() -> Result<Request> {
    let mut args = std::env::args_os().skip(1);
    let cmd = args.next().ok_or("invalid_command")?;
    if args.next().is_some() {
        return Err("invalid_command");
    }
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
        return Err("invalid_request");
    }
    match cmd.to_str() {
        Some("recall") => serde_json::from_slice(&bytes).map(Request::Recall),
        Some("inspect") => serde_json::from_slice(&bytes).map(Request::Inspect),
        Some("mutate") => serde_json::from_slice(&bytes).map(Request::Mutate),
        _ => return Err("invalid_command"),
    }
    .map_err(|_| "invalid_request")
}
fn run() -> Result<Value> {
    let request = request()?;
    let mut store = Store::open(&root::database()?).map_err(storage_error)?;
    let graph = store.load().map_err(storage_error)?;
    match request {
        Request::Inspect(q) => inspect::inspect(&store, &graph, q),
        Request::Mutate(batch) => {
            let proposed = mutate::prepare(&graph, batch)?;
            store.commit(&proposed).map_err(storage_error)?;
            Ok(json!({"version":graph.version+1}))
        }
        Request::Recall(q) => {
            check_version(&graph, q.version)?;
            let seed = match (q.cue.as_deref(), q.from.as_deref()) {
                (Some(cue), None) => recall::Seed::Cue(cue),
                (None, Some(id)) => recall::Seed::From(id),
                _ => return Err("invalid_request"),
            };
            let mut result = json!(recall::recall(&graph, seed, &q.exclude, limit(q.limit)?)?);
            result["version"] = json!(graph.version);
            Ok(result)
        }
    }
}
fn main() -> ExitCode {
    let (code, response) = match run() {
        Ok(value) => (ExitCode::SUCCESS, value),
        Err(error) => (ExitCode::FAILURE, json!({"error":error})),
    };
    if writeln!(io::stdout().lock(), "{response}").is_err() {
        return ExitCode::FAILURE;
    }
    code
}
