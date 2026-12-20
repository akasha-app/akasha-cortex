//! Stable graph vocabulary shared by independent policies.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Graph {
    /// What the own files say, as one opaque word.
    pub version: String,
    pub entries: BTreeMap<String, Entry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// When a memory was first written and when it last said something else.
    /// Only the store fills these in.
    #[serde(skip)]
    pub created: String,
    #[serde(skip)]
    pub updated: String,
    /// The memory this one is a second version of, made by two computers that
    /// changed it apart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_of: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    #[serde(flatten)]
    pub data: Data,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Data {
    Memory {
        text: String,
    },
    Link {
        from: String,
        to: String,
        kind: String,
        weight: f64,
    },
}

impl Entry {
    pub fn new(data: Data) -> Self {
        Self {
            created: String::new(),
            updated: String::new(),
            copy_of: None,
            source: None,
            sources: vec![],
            pinned: false,
            data,
        }
    }

    /// Whether one of these is a source of it.
    pub fn from(&self, sources: &BTreeSet<String>) -> bool {
        let mut own = self.source.iter().chain(&self.sources);
        own.any(|source| sources.contains(source))
    }
}

/// The reference an ID comes from, if any, and its ID there. Own IDs sort
/// before those of every reference.
pub fn place(id: &str) -> (&str, &str) {
    id.split_once('/').unwrap_or(("", id))
}

pub fn fingerprint(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

impl Graph {
    pub fn restrict(&mut self, scope: &BTreeSet<String>) {
        self.entries.retain(|_, e| e.from(scope));
    }
    pub fn incident(&self, id: &str) -> impl Iterator<Item = (&str, &Entry)> {
        self.entries
            .iter()
            .filter_map(move |(key, entry)| match &entry.data {
                Data::Link { from, to, .. } if from == id || to == id => {
                    Some((key.as_str(), entry))
                }
                _ => None,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn incident_links_include_both_directions_once() {
        let mut g = Graph::default();
        for (id, from, to) in [
            ("a", "x", "y"),
            ("b", "y", "x"),
            ("c", "x", "x"),
            ("d", "y", "z"),
        ] {
            g.entries.insert(
                id.into(),
                Entry::new(Data::Link {
                    from: from.into(),
                    to: to.into(),
                    kind: "related".into(),
                    weight: 1.,
                }),
            );
        }
        assert_eq!(
            g.incident("x").map(|(id, _)| id).collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
    }
}
