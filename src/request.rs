//! What every command accepts. The check of a request, what its error says and
//! the help are all read from the tables here, so that they cannot disagree.
use crate::error::Failure;
use serde::Serialize;
use serde_json::{Map, Value, json};

pub enum Kind {
    Text,
    /// Text that is not blank.
    Filled,
    Flag,
    Count,
    Number,
    Texts,
    /// A list of at least one text.
    FilledTexts,
    One(&'static [&'static str]),
    Several(&'static [&'static str]),
    Changes,
}

pub struct Key {
    pub name: &'static str,
    pub kind: Kind,
    pub required: bool,
    pub note: &'static str,
}

pub enum Input {
    /// JSON on stdin with these keys.
    Json(&'static [Key]),
    /// Arguments, with what each means.
    Arguments(&'static [(&'static str, &'static str)]),
}

pub struct Operation {
    pub name: &'static str,
    pub purpose: &'static str,
    pub input: Input,
    /// Each succeeds as it stands, also in an empty store.
    pub examples: &'static [&'static str],
}

const fn key(name: &'static str, kind: Kind, note: &'static str) -> Key {
    Key {
        name,
        kind,
        required: false,
        note,
    }
}
const fn required(name: &'static str, kind: Kind, note: &'static str) -> Key {
    Key {
        required: true,
        ..key(name, kind, note)
    }
}

const VERSION: Key = key(
    "version",
    Kind::Text,
    "fail unless the graph is at this version",
);

pub const RECALL: &[Key] = &[
    key("query", Kind::Text, "words to search for"),
    key("from", Kind::Text, "ID to go on from, instead of query"),
    key("limit", Kind::Count, "1 through 1000, default 20"),
    key("exclude", Kind::Texts, "IDs to leave out"),
    VERSION,
    key("ids_only", Kind::Flag, "answer IDs without the memories"),
    key("baseline", Kind::Texts, "earlier IDs to compare with"),
];

pub const FIELDS: &[&str] = &[
    "bytes", "copy_of", "created", "from", "id", "kind", "outgoing", "pinned", "record", "source",
    "sources", "text", "to", "type", "updated", "weight",
];
const HISTORY_KEY: Key = key("history", Kind::Text, "ID whose past to tell, on its own");

pub const INSPECT: &[Key] = &[
    key("id", Kind::Text, "one entry"),
    key("ids", Kind::Texts, "these entries"),
    key("incident", Kind::Text, "links to or from this ID"),
    key("contains", Kind::Text, "memories with this literal text"),
    key("type", Kind::One(&["memory", "link"]), "only this type"),
    key("pinned", Kind::Flag, "only pinned memories, or only others"),
    key("sources", Kind::Texts, "only from these sources"),
    key("fields", Kind::Several(FIELDS), "only these fields"),
    key("limit", Kind::Count, "1 through 1000, default 20"),
    key("after", Kind::Text, "the next of a page, with version"),
    VERSION,
    key("stream", Kind::Flag, "all pages, one per line"),
    key(
        "aggregate",
        Kind::One(&["count", "structure", "usage"]),
        "numbers instead of entries",
    ),
    key("group_by", Kind::One(&["type"]), "split the count"),
    HISTORY_KEY,
];
pub const HISTORY: &[Key] = &[HISTORY_KEY];
pub const STRUCTURE: &[Key] = &[
    key("aggregate", Kind::One(&["structure"]), ""),
    key("sources", Kind::Texts, ""),
    VERSION,
];

/// What an agent sends to a hook. It sends more, which is left alone.
pub const HOOK: &[Key] = &[
    required(
        "hook_event_name",
        Kind::Text,
        "SessionStart or UserPromptSubmit",
    ),
    key("session_id", Kind::Text, "conversation it belongs to"),
    key("source", Kind::Text, "how the session started"),
    key("prompt", Kind::Text, "what the person wrote"),
];

pub const USAGE: &[Key] = &[key("aggregate", Kind::One(&["usage"]), "")];

pub const ERASE: &[Key] = &[
    key("ids", Kind::FilledTexts, "IDs to erase, which is final"),
    key(
        "find",
        Kind::Filled,
        "name the entries that hold or held this text",
    ),
    key("usage", Kind::Flag, "erase what was recorded about recalls"),
];

pub const MUTATE: &[Key] = &[
    required("changes", Kind::Changes, "what to do, in order"),
    key(
        "base",
        Kind::Text,
        "version the changes are based on; only add and link do without",
    ),
    key("key", Kind::Filled, "makes it safe to send additions again"),
];

const OP: Key = required("op", Kind::Text, "");
const ID: Key = required("id", Kind::Text, "");
const TEXT: Key = required("text", Kind::Text, "");
const SOURCE: Key = key("source", Kind::Text, "");
const PINNED: Key = key("pinned", Kind::Flag, "");

pub const CHANGES: &[(&str, &[Key])] = &[
    ("add", &[OP, ID, TEXT, SOURCE, PINNED]),
    (
        "link",
        &[
            OP,
            ID,
            required("from", Kind::Text, ""),
            required("to", Kind::Text, ""),
            key("kind", Kind::Text, ""),
            key("weight", Kind::Number, ""),
            SOURCE,
        ],
    ),
    ("weight", &[OP, ID, required("weight", Kind::Number, "")]),
    ("pin", &[OP, ID, required("pinned", Kind::Flag, "")]),
    ("replace", &[OP, ID, TEXT, SOURCE, PINNED]),
    ("reword", &[OP, ID, TEXT]),
    ("merge", &[OP, ID, required("into", Kind::Text, "")]),
    ("remove", &[OP, ID]),
];

pub const OPERATIONS: &[Operation] = &[
    Operation {
        name: "recall",
        purpose: "Find relevant memories, or follow one",
        input: Input::Json(RECALL),
        examples: &[r#"{"query":"Frost","limit":8}"#],
    },
    Operation {
        name: "mutate",
        purpose: "Record, link and correct memories",
        input: Input::Json(MUTATE),
        examples: &[
            r#"{"changes":[{"op":"add","id":"frost-stock","text":"Frost uses reed stock."}]}"#,
        ],
    },
    Operation {
        name: "inspect",
        purpose: "Read memories, links, history or counts",
        input: Input::Json(INSPECT),
        examples: &[
            "{}",
            r#"{"pinned":true,"fields":["id","text"],"limit":1000}"#,
        ],
    },
    Operation {
        name: "explore",
        purpose: "Sample a neighborhood for review",
        input: Input::Arguments(&[
            ("--batch", "ten starts at once"),
            ("--from ID", "start here instead of anywhere"),
            ("--limit N", "memories for each start, default 6"),
            ("--seed N", "draw the same starts again"),
            ("--offset N", "skip starts, with --batch and --seed"),
            ("--source KEY", "only from this source; can be repeated"),
            (
                "--sources-from FILE",
                "only from the sources in a JSON array",
            ),
            (
                "--version VERSION",
                "fail unless the graph is at this version",
            ),
        ]),
        examples: &["--batch"],
    },
    Operation {
        name: "erase",
        purpose: "Remove a memory and its history for good",
        input: Input::Json(ERASE),
        examples: &[r#"{"find":"Frost"}"#],
    },
    Operation {
        name: "hook",
        purpose: "Remind an agent, called by the hooks of the plugin",
        input: Input::Json(HOOK),
        examples: &[r#"{"hook_event_name":"SessionStart"}"#],
    },
    Operation {
        name: "install",
        purpose: "Install the agent skills or the optional model",
        input: Input::Arguments(&[
            ("skills DIR", "write the skills below this directory"),
            ("model", "download the model for semantic search"),
        ]),
        examples: &["skills .agents/skills", "model"],
    },
];

/// The arguments of a command that reads no JSON.
pub fn arguments(command: &str) -> Vec<&'static str> {
    let operation = OPERATIONS.iter().find(|known| known.name == command);
    match operation.map(|known| &known.input) {
        Some(Input::Arguments(known)) => known.iter().map(|(name, _)| *name).collect(),
        _ => vec![],
    }
}

impl Kind {
    fn holds(&self, value: &Value) -> bool {
        let texts = |value: &Value| {
            value
                .as_array()
                .is_some_and(|list| list.iter().all(Value::is_string))
        };
        match self {
            Kind::Text => value.is_string(),
            Kind::Filled => value.as_str().is_some_and(|text| !text.trim().is_empty()),
            Kind::Flag => value.is_boolean(),
            Kind::Count => value.is_u64(),
            Kind::Number => value.is_number(),
            Kind::Texts => texts(value),
            Kind::FilledTexts => texts(value) && value != &json!([]),
            Kind::One(choices) => value.as_str().is_some_and(|text| choices.contains(&text)),
            Kind::Several(choices) => value.as_array().is_some_and(|list| {
                !list.is_empty()
                    && list
                        .iter()
                        .all(|one| one.as_str().is_some_and(|text| choices.contains(&text)))
            }),
            Kind::Changes => value.is_array(),
        }
    }
    pub fn describe(&self) -> String {
        match self {
            Kind::Text => "text".into(),
            Kind::Filled => "text that is not blank".into(),
            Kind::Flag => "true or false".into(),
            Kind::Count => "a whole number".into(),
            Kind::Number => "a number".into(),
            Kind::Texts => "a list of texts".into(),
            Kind::FilledTexts => "a list of at least one text".into(),
            Kind::One(choices) => choices.join(" or "),
            Kind::Several(choices) => format!("a list of {}", choices.join(", ")),
            Kind::Changes => "a list of changes".into(),
        }
    }
    fn expected(&self) -> Value {
        match self {
            Kind::One(choices) => json!(choices),
            _ => json!(self.describe()),
        }
    }
}

fn names(keys: &[Key]) -> Vec<&str> {
    keys.iter().map(|key| key.name).collect()
}

/// A name a caller made up is repeated only when it looks like the name of a
/// key. Text that ended up in the place of a key could be private.
pub fn plain(name: &str) -> bool {
    (1..=32).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
}

pub fn malformed(message: &'static str, keys: &[Key]) -> Failure {
    Failure::malformed(message).with("accepts", names(keys))
}
pub fn conflicting(keys: &[Key], both: impl Serialize) -> Failure {
    malformed("the request has keys that exclude each other", keys).with("conflicting", both)
}
pub fn missing(keys: &[Key], name: &str) -> Failure {
    malformed("the request lacks a key", keys).with("missing", [name])
}
/// None of these keys is there, and one of them would do.
pub fn neither(keys: &[Key], either: impl Serialize) -> Failure {
    malformed("the request lacks a key", keys).with("one_of", either)
}

pub fn check(keys: &[Key], request: &Map<String, Value>) -> Result<(), Failure> {
    let known = |name: &str| keys.iter().find(|key| key.name == name);
    let unknown: Vec<_> = request
        .keys()
        .filter(|name| known(name).is_none())
        .collect();
    let mut expected = Map::new();
    for (name, value) in request {
        if let Some(key) = known(name)
            && (key.required || !value.is_null())
            && !key.kind.holds(value)
        {
            expected.insert(name.clone(), key.kind.expected());
        }
    }
    let missing: Vec<_> = keys
        .iter()
        .filter(|key| key.required && !request.contains_key(key.name))
        .map(|key| key.name)
        .collect();
    let message = if !unknown.is_empty() {
        "the request has a key that is not accepted here"
    } else if !missing.is_empty() {
        "the request lacks a key"
    } else if !expected.is_empty() {
        "the value of a key is not of the expected form"
    } else {
        return Ok(());
    };
    let mut failure = malformed(message, keys);
    if !unknown.is_empty() {
        let shown: Vec<_> = unknown.iter().filter(|name| plain(name)).take(8).collect();
        failure = failure.with("unknown", shown);
    }
    if !missing.is_empty() {
        failure = failure.with("missing", missing);
    }
    if !expected.is_empty() {
        failure = failure.with("expected", expected);
    }
    Err(failure)
}

pub fn check_batch(request: &Map<String, Value>) -> Result<(), Failure> {
    check(MUTATE, request)?;
    let changes = request["changes"].as_array().into_iter().flatten();
    for (i, change) in changes.enumerate() {
        check_change(change).map_err(|failure| failure.with("in", format!("changes[{i}]")))?;
    }
    Ok(())
}

fn check_change(change: &Value) -> Result<(), Failure> {
    let Some(change) = change.as_object() else {
        return Err(Failure::malformed("a change is not a JSON object"));
    };
    let op = change.get("op").and_then(Value::as_str);
    let Some((_, keys)) = CHANGES.iter().find(|(name, _)| Some(*name) == op) else {
        let operations: Vec<_> = CHANGES.iter().map(|(name, _)| name).collect();
        return Err(
            Failure::malformed("a change does not name a known operation")
                .with("expected", json!({"op":operations})),
        );
    };
    check(keys, change)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(kind: &Kind) -> Value {
        match kind {
            Kind::Text | Kind::Filled => json!("a"),
            Kind::Flag => json!(true),
            Kind::Count => json!(1),
            Kind::Number => json!(0.5),
            Kind::Texts | Kind::FilledTexts => json!(["a"]),
            Kind::One(choices) => json!(choices[0]),
            Kind::Several(choices) => json!(choices),
            Kind::Changes => json!([]),
        }
    }
    fn all(keys: &[Key]) -> Value {
        let named = |key: &Key| (key.name.to_owned(), sample(&key.kind));
        Value::Object(keys.iter().map(named).collect())
    }

    #[test]
    fn every_key_the_tables_name_is_one_the_command_reads() {
        fn read<T: serde::de::DeserializeOwned>(request: Value) {
            check_reads::<T>(&request);
        }
        fn check_reads<T: serde::de::DeserializeOwned>(request: &Value) {
            if let Err(error) = T::deserialize(request) {
                panic!("{request}: {error}");
            }
        }
        read::<crate::search::Recall>(all(RECALL));
        read::<crate::erase::Request>(all(ERASE));
        let mut inspect = all(INSPECT);
        inspect.as_object_mut().unwrap().remove("history");
        read::<crate::inspect::Query>(inspect);
        read::<crate::inspect::History>(all(HISTORY));
        read::<crate::inspect::Structure>(all(STRUCTURE));
        for (op, keys) in CHANGES {
            let mut change = all(keys);
            change["op"] = json!(op);
            let batch = json!({"base":"a","key":"a","changes":[change]});
            check_batch(batch.as_object().unwrap()).unwrap();
            read::<akasha_cortex_mutate::Batch>(batch);
        }
    }
}
