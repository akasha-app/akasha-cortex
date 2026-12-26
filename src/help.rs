//! `--help`, for a caller that knows nothing but the name of the program.
use crate::request::{CHANGES, Input, OPERATIONS, Operation};
use std::fmt::Write;

fn example(operation: &Operation, example: &str) -> String {
    let name = operation.name;
    match operation.input {
        Input::Json(_) => format!("  echo '{example}' | akasha-cortex {name}\n"),
        Input::Arguments(_) => format!("  akasha-cortex {name} {example}\n"),
    }
}

pub fn overview() -> String {
    let mut out = String::from(
        "Akasha Cortex, a local memory graph for agents\n\n\
         Usage: akasha-cortex COMMAND\n\nCommands:\n",
    );
    for operation in OPERATIONS {
        let _ = writeln!(out, "  {:<8} {}", operation.name, operation.purpose);
    }
    out.push_str("\nExamples:\n");
    for operation in OPERATIONS {
        out.push_str(&example(operation, operation.examples[0]));
    }
    out.push_str(
        "\nA command that takes JSON reads it from stdin. Every command answers JSON on stdout.\n\
         See akasha-cortex COMMAND --help for what a command accepts, and --version.\n",
    );
    out
}

pub fn page(name: &str) -> Option<String> {
    let operation = OPERATIONS.iter().find(|known| known.name == name)?;
    let usage = match operation.input {
        Input::Json(_) => "< request.json",
        Input::Arguments(_) => "ARGUMENTS",
    };
    let mut out = format!(
        "{}\n\nUsage: akasha-cortex {name} {usage}\n\nExamples:\n",
        operation.purpose
    );
    for one in operation.examples {
        out.push_str(&example(operation, one));
    }
    match operation.input {
        Input::Json(keys) => {
            out.push_str("\nKeys:\n");
            for key in keys {
                let need = if key.required { ", required" } else { "" };
                let kind = key.kind.describe();
                let _ = writeln!(out, "  {:<9} {} ({kind}{need})", key.name, key.note);
            }
        }
        Input::Arguments(arguments) => {
            out.push_str("\nArguments:\n");
            for (argument, note) in arguments {
                let _ = writeln!(out, "  {argument:<19} {note}");
            }
        }
    }
    if name == "mutate" {
        out.push_str("\nChanges, by op, with optional keys in brackets:\n");
        for (op, keys) in CHANGES {
            let _ = write!(out, "  {op:<8}");
            for key in keys.iter().filter(|key| key.name != "op") {
                let _ = match key.required {
                    true => write!(out, " {}", key.name),
                    false => write!(out, " [{}]", key.name),
                };
            }
            out.push('\n');
        }
    }
    Some(out)
}
