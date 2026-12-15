mod focus;
mod inspect;
mod pipeline;
mod root;
mod search;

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
    profile: Option<String>,
    #[serde(default)]
    ids_only: bool,
    baseline: Option<Vec<String>>,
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
        return Err("invalid_request");
    }
    if cmd == "inspect" {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum ReadRequest {
            Focus(focus::Query),
            Inspect(Box<inspect::Query>),
        }
        let q = serde_json::from_slice(&bytes).map_err(|_| "invalid_request")?;
        let db = Store::open(&root::database()?).map_err(storage_error)?;
        return match q {
            ReadRequest::Focus(f) => focus::read(&db, f),
            ReadRequest::Inspect(i) => inspect::inspect(&db, *i),
        };
    }
    let mut queries = vec![];
    let mut stream = serde_json::Deserializer::from_slice(&bytes).into_iter::<Recall>();
    loop {
        let rest = bytes[stream.byte_offset()..].trim_ascii_start();
        if rest.is_empty() {
            break;
        }
        if !rest.starts_with(b"{") {
            return Err("invalid_request");
        }
        queries.push(
            stream
                .next()
                .ok_or("invalid_request")?
                .map_err(|_| "invalid_request")?,
        );
    }
    let graph = Store::open(&root::database()?)
        .map_err(storage_error)?
        .load()
        .map_err(storage_error)?;
    let mut search = search::Search::default();
    let mut iter = queries.into_iter().peekable();
    while let Some(q) = iter.next() {
        let v = search.run(&graph, q)?;
        if iter.peek().is_none() {
            return Ok(v);
        }
        writeln!(io::stdout().lock(), "{v}").map_err(|_| "output_error")?;
    }
    Err("invalid_request")
}
fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let cmd = args.next();
    let result = match cmd.as_deref().and_then(|s| s.to_str()) {
        Some("fragment") => match pipeline::fragments(args.collect()) {
            Ok(()) => return ExitCode::SUCCESS,
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                return ExitCode::FAILURE;
            }
        },
        Some(_) if args.next().is_some() => Err("invalid_command"),
        Some("mutate") => pipeline::mutations().map(|_| None),
        Some(cmd @ ("recall" | "inspect")) => query(cmd).map(Some),
        _ => Err("invalid_command"),
    };
    let (code, response) = match result {
        Ok(None) => return ExitCode::SUCCESS,
        Ok(Some(value)) => (ExitCode::SUCCESS, value),
        Err(error) => (ExitCode::FAILURE, json!({"error":error})),
    };
    if writeln!(io::stdout().lock(), "{response}").is_err() {
        return ExitCode::FAILURE;
    }
    code
}
