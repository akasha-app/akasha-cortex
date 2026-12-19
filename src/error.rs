use serde::Deserialize;
use serde_json::{Value, json};

/// Messages are fixed sentences: one built from the request or the store could
/// carry the person's text into a log.
const MESSAGES: &[(&str, &str)] = &[
    (
        "base_required",
        "this change needs the graph version it is based on",
    ),
    (
        "batch_too_large",
        "the batch made from the document is over the size limit",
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
    ("empty_cue", "the cue is blank"),
    (
        "empty_document",
        "the document holds no text to make a memory from",
    ),
    ("empty_text", "the text of a memory is blank"),
    (
        "foreign_record",
        "a memory of another record can only be changed by its own secretary",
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
        "the command or its arguments are not known",
    ),
    (
        "invalid_configuration",
        "the data root or the list of other records cannot be used",
    ),
    ("invalid_id", "an ID is blank or used twice in the batch"),
    (
        "invalid_inputs",
        "fragment needs at least one file and takes stdin only once",
    ),
    ("invalid_limit", "the limit must be from 1 through 1000"),
    (
        "invalid_model",
        "a model file is missing or differs from the expected one",
    ),
    ("invalid_path", "the file path is not valid UTF-8"),
    (
        "invalid_shared_directory",
        "the shared folder must be an absolute path and not meet the folder for other records",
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
    ("retired_id", "an added entry uses a retired ID"),
    (
        "seed_too_large",
        "the starting memory does not fit in the answer",
    ),
    (
        "sharing_error",
        "the shared folder cannot be read or written; what was stored here is kept",
    ),
    (
        "skill_conflict",
        "an installed skill differs from the one in this build",
    ),
    (
        "stale_version",
        "the graph is no longer at the requested version",
    ),
    ("storage_error", "the store cannot be read or written"),
    (
        "unknown_record",
        "no memories are read from a record of this name",
    ),
    (
        "unreadable_record",
        "the folder of the other record cannot be read",
    ),
    ("version_exhausted", "the graph cannot take another version"),
];

#[derive(Debug)]
pub struct Failure {
    code: &'static str,
    input: Option<usize>,
}

impl From<&'static str> for Failure {
    fn from(code: &'static str) -> Self {
        Self { code, input: None }
    }
}

impl Failure {
    pub fn at_input(code: &'static str, position: usize) -> Self {
        Self {
            code,
            input: Some(position),
        }
    }

    /// Reads a failure that the command feeding this one answered. Only the
    /// code and the position survive, so a line cannot smuggle text through.
    pub fn from_answer(line: &[u8]) -> Option<Self> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Answer {
            error: Members,
        }
        #[derive(Deserialize)]
        struct Members {
            code: String,
            input: Option<usize>,
        }
        let Answer { error } = serde_json::from_slice(line).ok()?;
        let &(code, _) = MESSAGES.iter().find(|(code, _)| *code == error.code)?;
        Some(Self {
            code,
            input: error.input,
        })
    }

    pub fn to_response(&self) -> Value {
        let message = MESSAGES
            .iter()
            .find(|(code, _)| *code == self.code)
            .map(|(_, message)| *message);
        debug_assert!(message.is_some(), "{} has no message", self.code);
        let mut error = json!({
            "code": self.code,
            "message": message.unwrap_or("the command failed"),
        });
        if let Some(position) = self.input {
            error["input"] = json!(position);
        }
        json!({ "error": error })
    }
}
