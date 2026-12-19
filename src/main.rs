mod connect;
mod erase;
mod error;
mod explore;
mod inspect;
mod install;
mod pipeline;
mod records;
mod root;
mod search;
mod share;
mod structure;

use akasha_cortex_graph::Graph;
use error::Failure;
use search::Recall;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    process::ExitCode,
};
type Result<T> = std::result::Result<T, &'static str>;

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
fn storage_error(error: akasha_cortex_store::Error) -> &'static str {
    match error {
        akasha_cortex_store::Error::Storage => "storage_error",
        akasha_cortex_store::Error::Stale => "stale_version",
        akasha_cortex_store::Error::ReusedId => "retired_id",
        akasha_cortex_store::Error::KeyReused => "key_reused",
        akasha_cortex_store::Error::Missing => "missing_entry",
        akasha_cortex_store::Error::Sharing => "sharing_error",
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
        let (store, records) = root::open()?;
        return inspect::inspect(&store, &records, q, &mut io::stdout().lock());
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
    let (store, records) = root::open()?;
    let mut views = BTreeMap::new();
    for q in &queries {
        views
            .entry(q.scope())
            .or_insert_with(|| records.view(&store, q.scope()));
    }
    let mut search = search::Search::new(&records, &views);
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
    let result: std::result::Result<Option<Value>, Failure> = match cmd
        .as_deref()
        .and_then(|s| s.to_str())
    {
        Some("install") => install::run(&args.collect::<Vec<_>>())
            .map(Some)
            .map_err(Failure::from),
        Some("share") => share::run(&args.collect::<Vec<_>>())
            .map(Some)
            .map_err(Failure::from),
        Some("explore") => explore::read(args).map(Some).map_err(Failure::from),
        Some("fragment") => pipeline::fragments(args.collect()).map(|_| None),
        Some("mutate") => pipeline::mutations(args.collect()).map(|_| None),
        Some(_) if args.next().is_some() => Err("invalid_command".into()),
        Some("--version") => {
            println!("akasha-cortex {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some(cmd @ ("recall" | "inspect" | "erase")) => query(cmd).map(Some).map_err(Failure::from),
        _ => Err("invalid_command".into()),
    };
    let (code, response) = match result {
        Ok(None) => return ExitCode::SUCCESS,
        Ok(Some(value)) => (ExitCode::SUCCESS, value),
        Err(failure) => (ExitCode::FAILURE, failure.to_response()),
    };
    if writeln!(io::stdout().lock(), "{response}").is_err() {
        return ExitCode::FAILURE;
    }
    code
}
