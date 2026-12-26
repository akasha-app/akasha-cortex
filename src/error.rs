use serde::Serialize;
use serde_json::{Map, Value, json};

/// Messages are fixed sentences: one built from the request or the store could
/// carry the person's text into a log.
const MESSAGES: &[(&str, &str)] = &[
    (
        "base_required",
        "this change needs the graph version it is based on",
    ),
    (
        "conflicting_changes",
        "two changes in the batch affect the same entry",
    ),
    (
        "dictionary_error",
        "the configured Japanese dictionary cannot be used",
    ),
    ("download_error", "the model cannot be downloaded"),
    (
        "duplicate_id",
        "an added entry uses an ID that is already taken",
    ),
    (
        "embedding_error",
        "the local model could not embed the text",
    ),
    ("empty_batch", "the batch holds no changes"),
    ("empty_cue", "the query is blank"),
    ("empty_text", "the text of a memory is blank"),
    (
        "foreign_record",
        "this comes from a reference, which is only read; add a memory of your own and link it to this one with the kind \"corrects\"",
    ),
    (
        "input_error",
        "the input cannot be opened or is not UTF-8 text",
    ),
    ("input_too_large", "the input is over the size limit"),
    (
        "insecure_directory",
        "the cortex directory is open to other users",
    ),
    (
        "install_error",
        "the files to install cannot be read or written",
    ),
    (
        "invalid_command",
        "the command or its arguments are not known; see akasha-cortex --help",
    ),
    (
        "invalid_configuration",
        "AKASHA_DIR or the config.toml of Cortex is not as documented, or the folder it names for data is not there",
    ),
    (
        "invalid_id",
        "an ID is blank, too long, has a slash or is used twice in the batch",
    ),
    ("invalid_limit", "the limit must be from 1 through 1000"),
    (
        "invalid_model",
        "a model file is missing or differs from the expected one",
    ),
    ("invalid_weight", "a weight must be from 0 through 1"),
    (
        "key_reused",
        "the key was already used with different content",
    ),
    (
        "local_search_disabled",
        "this build does not include local search",
    ),
    (
        "malformed_request",
        "the request does not have the expected form",
    ),
    (
        "missing_endpoint",
        "a link names a memory that does not exist",
    ),
    ("missing_entry", "the entry to remove does not exist"),
    ("missing_link", "the link to change does not exist"),
    ("missing_memory", "the memory does not exist"),
    ("model_error", "the local model cannot be opened"),
    ("output_error", "the answer cannot be written"),
    (
        "retired_id",
        "an added entry uses the ID of a memory that was retired or erased",
    ),
    (
        "seed_too_large",
        "the starting memory does not fit in the answer",
    ),
    (
        "skill_conflict",
        "an installed skill differs from the one in this build",
    ),
    (
        "stale_version",
        "the graph is no longer at the requested version",
    ),
    (
        "unreadable_memory",
        "the file of this memory cannot be read, so it is not overwritten",
    ),
    ("storage_error", "the store cannot be read or written"),
];

/// Why a command failed. What the message leaves out for being one of the
/// request's own words can stand in the details, where `request::plain` allows.
#[derive(Debug)]
pub struct Failure {
    code: &'static str,
    message: Option<&'static str>,
    details: Box<Map<String, Value>>,
}

impl From<&'static str> for Failure {
    fn from(code: &'static str) -> Self {
        Self {
            code,
            message: None,
            details: Box::default(),
        }
    }
}

impl Failure {
    pub fn malformed(message: &'static str) -> Self {
        Self {
            message: Some(message),
            ..Self::from("malformed_request")
        }
    }
    pub fn with(mut self, name: &str, detail: impl Serialize) -> Self {
        self.details.insert(name.to_owned(), json!(detail));
        self
    }
    pub fn response(self) -> Value {
        let mut answer = response(self.code);
        let error = answer["error"].as_object_mut().unwrap();
        if let Some(message) = self.message {
            error.insert("message".into(), json!(message));
        }
        error.extend(*self.details);
        answer
    }
}

fn response(code: &str) -> Value {
    let message = MESSAGES.iter().find(|(known, _)| *known == code);
    debug_assert!(message.is_some(), "{code} has no message");
    let message = message.map_or("the command failed", |(_, message)| message);
    json!({"error":{"code":code,"message":message}})
}
